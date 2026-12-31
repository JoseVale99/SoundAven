use serde::{Deserialize, Serialize};
pub const HZ: [u16; 10] = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Gains {
    Ten([i16; 10]),
    Fifteen([i16; 15]),
    Third([i16; 31]),
}
impl std::ops::Deref for Gains {
    type Target = [i16];
    fn deref(&self) -> &Self::Target {
        match self {
            Self::Ten(x) => x,
            Self::Fifteen(x) => x,
            Self::Third(x) => x,
        }
    }
}
impl std::ops::DerefMut for Gains {
    fn deref_mut(&mut self) -> &mut Self::Target {
        match self {
            Self::Ten(x) => x,
            Self::Fifteen(x) => x,
            Self::Third(x) => x,
        }
    }
}
impl Gains {
    pub fn hz(&self) -> &'static [u16] {
        match self {
            Self::Ten(_) => &HZ,
            Self::Fifteen(_) => &[
                25, 40, 63, 100, 160, 250, 400, 630, 1000, 1600, 2500, 4000, 6300, 10000, 16000,
            ],
            Self::Third(_) => &[
                20, 25, 31, 40, 50, 63, 80, 100, 125, 160, 200, 250, 315, 400, 500, 630, 800, 1000,
                1250, 1600, 2000, 2500, 3150, 4000, 5000, 6300, 8000, 10000, 12500, 16000, 20000,
            ],
        }
    }
    pub fn resized(self, n: usize) -> Self {
        let mut out = match n {
            10 => Self::Ten([0; 10]),
            15 => Self::Fifteen([0; 15]),
            31 => Self::Third([0; 31]),
            _ => return self,
        };
        let src = self.hz();
        let target = out.hz();
        for (v, &f) in out.iter_mut().zip(target) {
            let j = src.partition_point(|&x| x < f);
            *v = if j == 0 {
                self[0]
            } else if j == src.len() {
                self[j - 1]
            } else {
                let a = src[j - 1] as f32;
                let t = (f as f32 / a).ln() / (src[j] as f32 / a).ln();
                (self[j - 1] as f32 + t * (self[j] - self[j - 1]) as f32).round() as i16
            };
        }
        out
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Settings {
    pub gain: Gains,
    pub fx: [u8; 5],
    pub pre: i16,
    pub freq: u16,
    pub q: u16,
    pub peak: i16,
    pub bypass: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            gain: Gains::Ten([0; 10]),
            fx: [0; 5],
            pre: 0,
            freq: 1000,
            q: 10,
            peak: 0,
            bypass: false,
        }
    }
}
impl Settings {
    pub fn valid(&self) -> bool {
        self.gain
            .iter()
            .chain([&self.pre, &self.peak])
            .all(|x| (-12..=12).contains(x))
            && self.fx.iter().all(|x| *x <= 100)
            && (20..=20000).contains(&self.freq)
            && (2..=100).contains(&self.q)
    }
}
// The 32-frame coefficient cadence and the sample-rate gain ramps have
// the same nominal 9 ms time constant. No audio is buffered by these ramps.
const FILTER_SLEW: f64 = 0.0714;
const CLARITY_Q: f64 = 0.48;
const CLARITY_DB_PER_PERCENT: f64 = 0.085;

/// Small-signal gain of the parametric bell at the requested frequency.
/// Uses the same 48 kHz peaking response as the audio engine, with no
/// limiter, preamp, other bands, or effects included.
pub fn parametric_response_db(freq: f64, center: u16, q: u16, db: i16) -> f64 {
    if db == 0 {
        return 0.;
    }
    let w = std::f64::consts::TAU * freq.clamp(20., 20000.) / 48000.;
    let w0 = std::f64::consts::TAU * f64::from(center) / 48000.;
    let (sin, cos) = w.sin_cos();
    let (sin0, cos0) = w0.sin_cos();
    let u = (cos - cos0).powi(2);
    let v = (sin * sin0 / (2. * f64::from(q) / 10.)).powi(2);
    let a2 = 10f64.powf(f64::from(db) / 20.);
    10. * ((u + v * a2) / (u + v / a2)).log10()
}
const SAMPLE_SLEW: f64 = 0.002313;

fn approach(current: f64, target: f64, rate: f64, epsilon: f64) -> f64 {
    let delta = target - current;
    if delta.abs() < epsilon {
        target
    } else {
        current + delta * rate
    }
}

// Topology-preserving state-variable bell for a continuously movable center
// frequency and Q. Its steady-state response equals the RBJ peaking EQ,
// but its integrator state remains meaningful as the frequency changes.
#[derive(Copy, Clone)]
struct Parametric {
    current: [f64; 3],
    target: [f64; 3],
    coefficients: [f64; 4],
    state: [[f64; 2]; 2],
}
impl Parametric {
    fn new(hz: u16, q: f64, db: f64) -> Self {
        let target = [(hz as f64).ln(), q.ln(), db];
        let mut out = Self {
            current: target,
            target,
            coefficients: [0.; 4],
            state: [[0.; 2]; 2],
        };
        out.recalculate();
        out
    }
    fn recalculate(&mut self) {
        let [hz, q, db] = self.current;
        let g = (std::f64::consts::PI * hz.exp() / 48000.).tan();
        let a = 10f64.powf(db / 40.);
        let k = 1. / (q.exp() * a);
        let a1 = 1. / (1. + g * (g + k));
        let a2 = g * a1;
        self.coefficients = [a1, a2, g * a2, k * (a * a - 1.)];
    }
    fn retarget(&mut self, hz: u16, q: f64, db: f64) {
        self.target = [(hz as f64).ln(), q.ln(), db];
    }
    fn slew(&mut self) {
        if self.current == self.target {
            return;
        }
        for (i, (current, target)) in self.current.iter_mut().zip(self.target).enumerate() {
            *current = approach(
                *current,
                target,
                FILTER_SLEW,
                if i == 2 { 0.0005 } else { 0.00001 },
            );
        }
        self.recalculate();
    }
    fn run(&mut self, channel: usize, x: f64) -> f64 {
        let [a1, a2, a3, mix] = self.coefficients;
        let [s1, s2] = self.state[channel];
        let v3 = x - s2;
        let v1 = a1 * s1 + a2 * v3;
        let v2 = s2 + a2 * s1 + a3 * v3;
        self.state[channel] =
            [2. * v1 - s1, 2. * v2 - s2].map(|v| if v.abs() < 1e-30 { 0. } else { v });
        x + mix * v1
    }
}

// Keep sample history independent of changing coefficients. Smooth dB targets
// during ordinary edits; topology changes retain the existing crossfade.
#[derive(Default, Copy, Clone)]
struct Bell {
    c: [f64; 5],
    history: [[f64; 4]; 2],
    hz: u16,
    q: f64,
    db: f64,
    target: f64,
    variable: Option<Parametric>,
}
impl Bell {
    fn coefficients(hz: u16, q: f64, db: f64) -> [f64; 5] {
        let a = 10f64.powf(db / 40.);
        let (s, c) = (std::f64::consts::TAU * hz as f64 / 48000.).sin_cos();
        let alpha = s / (2. * q);
        let d = 1. + alpha / a;
        [
            (1. + alpha * a) / d,
            -2. * c / d,
            (1. - alpha * a) / d,
            -2. * c / d,
            (1. - alpha / a) / d,
        ]
    }
    fn set(&mut self, hz: u16, q: f64, db: f64) {
        if self.variable.take().is_some() || self.hz != hz || self.q != q || self.db != db {
            self.history = [[0.; 4]; 2];
        }
        self.hz = hz;
        self.q = q;
        self.db = db;
        self.target = db;
        self.c = Self::coefficients(hz, q, db);
    }
    fn set_variable(&mut self, hz: u16, q: f64, db: f64) {
        self.variable = Some(Parametric::new(hz, q, db));
    }
    fn retarget_variable(&mut self, hz: u16, q: f64, db: f64) {
        if let Some(variable) = &mut self.variable {
            variable.retarget(hz, q, db);
        }
    }
    fn retarget(&mut self, db: f64) {
        self.target = db;
    }
    fn slew(&mut self) {
        if let Some(variable) = &mut self.variable {
            variable.slew();
            return;
        }
        let delta = self.target - self.db;
        if delta == 0. {
            return;
        }
        // Approximately 9 ms time constant at 48 kHz, recalculated every
        // 32 frames; repeated drag events just replace the target.
        self.db = if delta.abs() < 0.0005 {
            self.target
        } else {
            self.db + delta * FILTER_SLEW
        };
        self.c = Self::coefficients(self.hz, self.q, self.db);
    }
    fn run(&mut self, i: usize, x: f64) -> f64 {
        if let Some(variable) = &mut self.variable {
            return variable.run(i, x);
        }
        let [x1, x2, y1, y2] = self.history[i];
        let [b0, b1, b2, a1, a2] = self.c;
        let y = if self.db == 0. {
            x
        } else {
            b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2
        };
        let y = if y.abs() < 1e-30 { 0. } else { y };
        self.history[i] = [x, x1, y, y1];
        y
    }
}
const FADE: usize = 480;

// Four decorrelated delays form a damped feedback delay network. The
// orthogonal feedback mix and per-line gains below unity keep the tail stable.
// All storage is allocated when the engine starts, never on the audio thread.
struct Room {
    lines: [Vec<f64>; 4],
    position: [usize; 4],
    damped: [f64; 4],
    low: [f64; 2],
}
impl Default for Room {
    fn default() -> Self {
        Self {
            lines: [1423, 1783, 2069, 2557].map(|n| vec![0.; n]),
            position: [0; 4],
            damped: [0.; 4],
            low: [0.; 2],
        }
    }
}
impl Room {
    fn process(&mut self, input: [f64; 2]) -> [f64; 2] {
        let mut high = input;
        for (i, sample) in high.iter_mut().enumerate() {
            self.low[i] += (*sample - self.low[i]) * 0.018;
            *sample -= self.low[i];
        }
        let taps: [f64; 4] = std::array::from_fn(|i| self.lines[i][self.position[i]]);
        for (d, tap) in self.damped.iter_mut().zip(taps) {
            *d += (tap - *d) * 0.38;
            if d.abs() < 1e-12 {
                *d = 0.;
            }
        }
        let [l, r] = high;
        let injection = [l, r, (l + r) * 0.5, (l - r) * 0.5];
        let sum = self.damped.iter().sum::<f64>() * 0.5;
        // Roughly 1.8 s low-frequency T60; higher frequencies decay faster.
        for (i, feedback) in [0.891, 0.866, 0.848, 0.815].into_iter().enumerate() {
            self.lines[i][self.position[i]] =
                (sum - self.damped[i]) * feedback + injection[i] * 0.5;
            self.position[i] += 1;
            if self.position[i] == self.lines[i].len() {
                self.position[i] = 0;
            }
        }
        [
            (taps[0] + taps[2] - taps[3]) * 0.50,
            (taps[1] + taps[2] + taps[3]) * 0.50,
        ]
    }
}

// Stereo-linked peak hold at 48 kHz. The absolute peaks of a 20 Hz tone are
// 25 ms apart. Releasing between them would reshape every cycle into a clipped wave.
struct PeakLimiter {
    gain: f64,
    hold: usize,
}
impl Default for PeakLimiter {
    fn default() -> Self {
        Self { gain: 1., hold: 0 }
    }
}
impl PeakLimiter {
    fn update(&mut self, peak: f64) -> f64 {
        const HOLD: usize = 1440; // 30 ms
        const RELEASE: f64 = 1.00012; // about 1 dB per 20 ms
        if self.hold > 0 {
            self.hold -= 1;
        } else if self.gain < 1. {
            self.gain = (self.gain * RELEASE).min(1.);
        }
        if peak * self.gain > 1. {
            self.gain = 1. / peak;
            self.hold = HOLD;
        } else if self.gain < 1. && peak * self.gain >= 0.9999 {
            // Allow for slightly different sample alignment at consecutive peaks.
            self.hold = HOLD;
        }
        self.gain
    }
}

pub struct Engine {
    previous_len: usize,
    previous: [Bell; 34],
    remaining: usize,
    filter_tick: usize,
    pending: Option<Settings>,
    smooth: [f64; 4],
    filters: [Bell; 34],
    delay: Vec<[f64; 2]>,
    pos: usize,
    env: f64,
    dynamic_gain: f64,
    limiter: PeakLimiter,
    room: Room,
    level: f64,
    mix: f64,
    s: Settings,
}
impl Default for Engine {
    fn default() -> Self {
        let mut e = Self {
            previous_len: 13,
            previous: [Bell::default(); 34],
            remaining: 0,
            filter_tick: 0,
            pending: None,
            smooth: [1., 0., 0., 0.],
            filters: [Bell::default(); 34],
            delay: vec![[0.; 2]; 1777],
            pos: 0,
            env: 0.,
            dynamic_gain: 1.,
            limiter: PeakLimiter::default(),
            room: Room::default(),
            level: 1.,
            mix: 0.,
            s: Settings::default(),
        };
        e.apply(Settings::default());
        e
    }
}
impl Engine {
    pub fn configure(&mut self, s: Settings) {
        if !s.valid() {
            return;
        }
        if self.remaining > 0 {
            self.pending = Some(s);
            return;
        }
        if s == self.s {
            return;
        }
        if s.gain.len() == self.s.gain.len() {
            let n = s.gain.len();
            for (filter, &gain) in self.filters[..n].iter_mut().zip(s.gain.iter()) {
                filter.retarget(gain as f64);
            }
            self.filters[n].retarget_variable(s.freq, s.q as f64 / 10., s.peak as f64);
            self.filters[n + 1].retarget_variable(
                3600,
                CLARITY_Q,
                s.fx[0] as f64 * CLARITY_DB_PER_PERCENT,
            );
            self.filters[n + 2].retarget_variable(85, 0.6, s.fx[4] as f64 * 0.09);
            self.level = 10f64.powf(s.pre as f64 / 20.);
            self.s = s;
            return;
        }
        self.previous_len = self.s.gain.len() + 3;
        self.previous = self.filters;
        self.remaining = FADE;
        self.apply(s);
    }
    fn apply(&mut self, s: Settings) {
        let n = s.gain.len();
        let q = match n {
            10 => 1.41,
            15 => 2.14,
            _ => 4.32,
        };
        for (i, &h) in s.gain.hz().iter().enumerate() {
            self.filters[i].set(h, q, s.gain[i] as f64)
        }
        self.filters[n].set_variable(s.freq, s.q as f64 / 10., s.peak as f64);
        self.filters[n + 1].set_variable(3600, CLARITY_Q, s.fx[0] as f64 * CLARITY_DB_PER_PERCENT);
        self.filters[n + 2].set_variable(85, 0.6, s.fx[4] as f64 * 0.09);
        self.level = 10f64.powf(s.pre as f64 / 20.);
        self.s = s;
    }
    /// Returns true if the final stereo peak limiter reduced any frame.
    pub fn process(&mut self, frames: &mut [[f32; 2]]) -> bool {
        let mut limited = false;
        for frame in frames {
            if self.filter_tick == 0 {
                for filter in &mut self.filters[..self.s.gain.len() + 3] {
                    filter.slew();
                }
            }
            self.filter_tick = (self.filter_tick + 1) & 31;
            let dry = frame.map(|x| {
                if x.is_finite() {
                    x.clamp(-8., 8.) as f64
                } else {
                    0.
                }
            });
            let [_, room, width, boost, _] = self.s.fx.map(|v| v as f64 / 100.);
            for (current, target) in self.smooth.iter_mut().zip([self.level, room, width, boost]) {
                *current = approach(*current, target, SAMPLE_SLEW, 1e-8);
            }
            let [level, room, width, boost] = self.smooth;
            let mut y = dry;
            for (i, x) in y.iter_mut().enumerate() {
                *x *= level;
                for b in &mut self.filters[..self.s.gain.len() + 3] {
                    *x = b.run(i, *x)
                }
                if self.remaining > 0 {
                    let mut old = dry[i] * level;
                    for b in &mut self.previous[..self.previous_len] {
                        old = b.run(i, old)
                    }
                    *x += (old - *x) * self.remaining as f64 / FADE as f64;
                }
            }
            if self.remaining > 0 {
                self.remaining -= 1;
                if self.remaining == 0
                    && let Some(next) = self.pending.take()
                {
                    self.configure(next)
                }
            }
            // Dynamics applies a linked gain to both channels before the wet
            // return. Quiet passages get more lift than already-loud ones.
            // Detect the signal independently of the user's manual preamp.
            // Otherwise the compressor counteracts a preamp adjustment.
            // The actual audio still receives the preamp before the EQ and
            // the final limiter remains responsible for headroom.
            let peak = y[0].abs().max(y[1].abs()) / level;
            self.env += (peak - self.env) * if peak > self.env { 0.01 } else { 0.00015 };
            let target_gain = 1. + boost * (2.6 / (1. + self.env * 4.) - 0.78);
            let speed = if target_gain < self.dynamic_gain {
                0.015
            } else {
                0.002
            };
            self.dynamic_gain += (target_gain - self.dynamic_gain) * speed;
            y[0] *= self.dynamic_gain;
            y[1] *= self.dynamic_gain;

            // Stagger early reflections, then add the longer diffuse tail.
            // Only wet audio is delayed; the original signal is immediate.
            let early_l = self.delay[(self.pos + 966) % self.delay.len()][1];
            let early_r = self.delay[(self.pos + 674) % self.delay.len()][0];
            let [l, r] = self.delay[self.pos];
            self.delay[self.pos] = y;
            self.pos = (self.pos + 1) % self.delay.len();
            let late = self.room.process(y);
            let side = (y[0] - y[1]) * width * 0.50;
            y[0] += side + (early_l * 0.26 + r * 0.28 + late[0]) * room;
            y[1] += -side + (early_r * 0.26 + l * 0.28 + late[1]) * room;
            self.mix = approach(self.mix, (!self.s.bypass as u8) as f64, SAMPLE_SLEW, 1e-8);
            for i in 0..2 {
                y[i] = dry[i] + self.mix * (y[i] - dry[i]);
            }
            let scale = self.limiter.update(y[0].abs().max(y[1].abs()));
            limited |= scale < 1.;
            *frame = y.map(|x| (x * scale) as f32)
        }
        limited
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reports_gain_reduction_without_altering_stereo_balance() {
        let mut engine = Engine::default();
        assert!(!engine.process(&mut []));
        assert!(!engine.process(&mut [[1., -0.5], [-0.7, 1.]]));
        let mut frames = [[-2., 0.5], [0.2, -0.6]];
        assert!(engine.process(&mut frames));
        assert_eq!(frames, [[-1., 0.25], [0.1, -0.3]]);
        let mut quiet = vec![[0.5, -0.25]; 12000];
        assert!(engine.process(&mut quiet));
        assert_eq!(quiet[0], [0.25, -0.125]);
        assert!(
            quiet
                .windows(2)
                .all(|pair| (0.0..0.0001).contains(&(pair[1][0] - pair[0][0])))
        );
        assert_eq!(quiet.last(), Some(&[0.5, -0.25]));
        assert!(!engine.process(&mut quiet));
    }
    #[test]
    fn boosted_bass_preserves_the_waveform_across_buffers() {
        // Measure the residual after removing the fundamental over whole cycles.
        for hz in [20., 31., 62., 85., 125.] {
            let mut engine = Engine::default();
            let mut settings = Settings::default();
            settings.gain[..3].fill(9);
            settings.fx[4] = 100;
            engine.configure(settings);
            let phase = std::f64::consts::TAU * hz / 48000.;
            let mut frames: Vec<_> = (0..96000)
                .map(|i| {
                    let x = (0.7 * (phase * i as f64).sin()) as f32;
                    [x, -0.5 * x]
                })
                .collect();
            for block in frames.chunks_mut(127) {
                engine.process(block);
            }
            let mut energy = 0.;
            let mut sine = 0.;
            let mut cosine = 0.;
            for (i, &[left, right]) in frames[48000..].iter().enumerate() {
                assert!(left.abs() <= 1. && right == -0.5 * left);
                let x = f64::from(left);
                let (s, c) = (phase * i as f64).sin_cos();
                energy += x * x;
                sine += x * s;
                cosine += x * c;
            }
            let fundamental = (sine * sine + cosine * cosine) / 24000.;
            let residual = (energy / fundamental - 1.).max(0.).sqrt();
            eprintln!("{hz} Hz: {:.5}% residual", residual * 100.);
            assert!(fundamental > 12000.);
            assert!(residual < 0.001);
        }
    }
    #[test]
    fn unity() {
        let mut a = [[0.5, -0.2]; 4096];
        Engine::default().process(&mut a);
        assert!(a.iter().all(|x| *x == [0.5, -0.2]))
    }
    #[test]
    fn protection() {
        let mut a = [[f32::NAN, 5.]; 8192];
        let mut e = Engine::default();
        e.configure(Settings {
            gain: Gains::Ten([12; 10]),
            fx: [100; 5],
            ..Default::default()
        });
        e.process(&mut a);
        assert!(a.iter().flatten().all(|x| x.abs() <= 1.))
    }
    #[test]
    fn response() {
        let mut a = vec![[0.; 2]; 48000];
        for (i, x) in a.iter_mut().enumerate() {
            x[0] = 0.1 * (std::f32::consts::TAU * i as f32 / 48.).sin()
        }
        let mut e = Engine::default();
        e.configure(Settings {
            peak: 6,
            ..Default::default()
        });
        e.process(&mut a);
        assert!((a[47988][0] + 0.1995).abs() < 0.001);
        assert!(a.iter().all(|x| x[1] == 0.))
    }

    #[test]
    fn automation() {
        let mut e = Engine::default();
        for i in 0..2000 {
            let a = i % 2 == 0;
            e.configure(Settings {
                freq: if a { 20 } else { 20000 },
                peak: if a { 12 } else { -12 },
                q: 100,
                fx: [if a { 100 } else { 0 }; 5],
                ..Default::default()
            });
            let mut data = [[0.2, -0.2]; 64];
            e.process(&mut data);
            assert!(
                data.iter()
                    .flatten()
                    .all(|x| x.is_finite() && x.abs() <= 1.)
            );
        }
        e.configure(Settings::default());
        e.process(&mut [[0.; 2]; 1000]);
        assert_eq!(e.s, Settings::default());
    }
    #[test]
    fn preamp_is_slewed() {
        let mut e = Engine::default();
        e.process(&mut [[0.1; 2]; 4000]);
        e.configure(Settings {
            pre: 12,
            ..Default::default()
        });
        let mut buf = [[0.1; 2]; 3000];
        e.process(&mut buf);
        assert!((buf[0][0] - 0.1).abs() < 0.002);
        assert!((buf[2999][0] - 0.3981).abs() < 0.001);
    }
    #[test]
    fn reject_bad_profile() {
        let mut e = Engine::default();
        e.configure(Settings {
            q: 0,
            ..Default::default()
        });
        assert_eq!(e.s, Settings::default());
    }
}

#[test]
fn last_band_response_and_switching() {
    let mut e = Engine::default();
    for n in [10, 31, 15, 10] {
        let mut s = Settings::default();
        s.gain = s.gain.resized(n);
        s.gain[n - 1] = 6;
        let hz = s.gain.hz()[n - 1] as f64;
        e.configure(s);
        let mut signal: Vec<_> = (0..9600)
            .map(|i| [(0.1 * (std::f64::consts::TAU * i as f64 * hz / 48000.).sin()) as f32; 2])
            .collect();
        e.process(&mut signal);
        assert!(signal.iter().flatten().all(|v| v.is_finite()));
        let energy = signal[4800..].iter().map(|s| s[0] * s[0]).sum::<f32>() / 4800.;
        assert!((energy - 0.019905).abs() < 0.0001, "{n} bands: {energy}");
    }
}

#[test]
fn audible_effects_and_extremes() {
    fn rms(s: Settings, hz: f32) -> f32 {
        let mut e = Engine::default();
        e.configure(s);
        let mut a = vec![[0.; 2]; 24000];
        for (i, f) in a.iter_mut().enumerate() {
            *f = [0.05 * (std::f32::consts::TAU * hz * i as f32 / 48000.).sin(); 2]
        }
        e.process(&mut a);
        (a[12000..].iter().map(|f| f[0] * f[0]).sum::<f32>() / 12000.).sqrt()
    }
    for (band, hz) in [(0, 31.), (9, 16000.)] {
        let mut s = Settings::default();
        s.gain[band] = 9;
        let high = rms(s, hz);
        s.gain[band] = -9;
        assert!(high > 7. * rms(s, hz));
    }
    for (index, hz) in [(0, 3600.), (4, 85.)] {
        let mut s = Settings::default();
        s.fx[index] = 100;
        assert!(rms(s, hz) > 2.3 * rms(Settings::default(), hz));
    }
    let mut e = Engine::default();
    e.configure(Settings {
        fx: [0, 100, 0, 0, 0],
        ..Default::default()
    });
    let mut a = vec![[0.; 2]; 10000];
    a[4000] = [0.2; 2];
    e.process(&mut a);
    assert!(a[4811][0] > 0.03 && a[5103][1] > 0.03 && a[5777][0] > 0.04);
}

#[test]
fn room_has_a_diffuse_stereo_tail_without_delaying_the_direct_signal() {
    fn response(amount: u8) -> Vec<[f32; 2]> {
        let mut e = Engine::default();
        e.configure(Settings {
            fx: [0, amount, 0, 0, 0],
            ..Default::default()
        });
        let mut a = vec![[0.; 2]; 144000];
        a[4000] = [0.2, 0.1];
        e.process(&mut a);
        a
    }
    let dry = response(0);
    let mid = response(50);
    let wet = response(100);
    assert_eq!(dry[4000], [0.2, 0.1]);
    assert!((wet[4000][0] - 0.2).abs() < 1e-5);
    let energy = |a: &[[f32; 2]], range: std::ops::Range<usize>| {
        a[range]
            .iter()
            .flat_map(|frame| frame.iter())
            .map(|x| x * x)
            .sum::<f32>()
    };
    let late = 16000..40000;
    assert_eq!(energy(&dry, late.clone()), 0.);
    assert!(energy(&mid, late.clone()) > 1e-7);
    assert!(energy(&wet, late.clone()) > 3.8 * energy(&mid, late));
    assert!(wet[5000..40000].iter().any(|x| (x[0] - x[1]).abs() > 0.001));
    assert!(energy(&wet, 120000..144000) < energy(&wet, 16000..40000) * 0.001);
    assert!(wet.iter().flatten().all(|x| x.is_finite() && x.abs() <= 1.));
}

#[test]
fn dynamics_lifts_quiet_passages_more_than_loud_ones_and_width_preserves_mono() {
    fn level(amount: u8, amp: f32) -> f32 {
        let mut e = Engine::default();
        e.configure(Settings {
            fx: [0, 0, 0, amount, 0],
            ..Default::default()
        });
        let mut a = vec![[amp, amp]; 48000];
        e.process(&mut a);
        a[47999][0]
    }
    let quiet = level(100, 0.04) / 0.04;
    let loud = level(100, 0.8) / 0.8;
    assert!(quiet > 1.9 && quiet > loud * 2.);
    assert!(level(50, 0.04) > level(0, 0.04));
    let mut e = Engine::default();
    e.configure(Settings {
        fx: [0, 0, 100, 0, 0],
        ..Default::default()
    });
    let mut mono = [[0.25, 0.25]; 4096];
    e.process(&mut mono);
    assert!((mono[4095][0] - 0.25).abs() < 1e-5);
    let mut stereo = [[0.2, -0.1]; 4096];
    e.process(&mut stereo);
    assert!(stereo[4095][0] - stereo[4095][1] > 0.50);
    assert!((stereo[4095][0] + stereo[4095][1] - 0.1).abs() < 1e-5);
}

#[test]
fn live_band_edits_retarget_without_resetting_history() {
    let mut engine = Engine::default();
    let mut s = Settings::default();
    for i in 0..64 {
        s.gain[0] = if i % 2 == 0 { 9 } else { -9 };
        engine.configure(s);
        let mut frames = [[0.025, -0.025]; 32];
        assert!(!engine.process(&mut frames));
        assert!(frames.iter().flatten().all(|x| x.is_finite()));
        assert_eq!(engine.remaining, 0);
    }
    s.gain[0] = 6;
    engine.configure(s);
    let mut samples = vec![[0.; 2]; 9600];
    for (i, frame) in samples.iter_mut().enumerate() {
        let x = 0.025 * (std::f32::consts::TAU * 31. * i as f32 / 48000.).sin();
        *frame = [x, -x];
    }
    engine.process(&mut samples);
    assert!((engine.filters[0].db - 6.).abs() < 0.001);
    assert!(samples.iter().all(|f| f[0] == -f[1]));
}

#[test]
fn modulated_bells_match_original_static_response() {
    // Verify the full parameter range, including high-Q extremes and
    // clarity/bass centers, without changing any saved profile's EQ curve.
    for hz in [20, 85, 1000, 3600, 20000] {
        for q in [0.2, 0.6, 1., 5.1, 10.] {
            for db in [-12., 0., 8., 12.] {
                let mut old = Bell::default();
                old.set(hz, q, db);
                let mut new = Parametric::new(hz, q, db);
                let mut max_error: f64 = 0.;
                for i in 0..4800 {
                    let x = if i == 0 {
                        0.15
                    } else {
                        0.025 * (std::f64::consts::TAU * f64::from(hz) * i as f64 / 48000.).sin()
                    };
                    max_error = max_error.max((old.run(0, x) - new.run(0, x)).abs());
                }
                assert!(max_error < 1e-8, "{hz} Hz Q {q} {db} dB: {max_error}");
            }
        }
    }
}

#[test]
fn all_controls_follow_latest_target_without_restarting_the_filter_bank() {
    let mut e = Engine::default();
    let mut s = Settings::default();
    let mut rng = 123456789_u32;
    for block in 0..1200 {
        rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
        s.freq = 20 + (rng % 19981) as u16;
        s.q = 2 + ((rng >> 16) % 99) as u16;
        s.peak = (rng % 25) as i16 - 12;
        s.pre = -6 + ((rng >> 12) % 13) as i16;
        s.fx = std::array::from_fn(|i| ((rng >> (i * 5)) % 101) as u8);
        s.bypass = block % 17 == 0;
        e.configure(s);
        let mut frames: [[f32; 2]; 37] = std::array::from_fn(|i| {
            let t = (block * 37 + i) as f64 / 48000.;
            let x = (0.025 * (std::f64::consts::TAU * 85. * t).sin()
                + 0.015 * (std::f64::consts::TAU * 3100. * t).sin()) as f32;
            [x, -0.6 * x]
        });
        e.process(&mut frames);
        assert_eq!(e.remaining, 0);
        assert!(e.pending.is_none());
        assert!(
            frames
                .iter()
                .flatten()
                .all(|x| x.is_finite() && x.abs() < 0.99)
        );
    }
    let target = Settings {
        freq: 3034,
        q: 51,
        peak: -4,
        pre: -3,
        fx: [17, 63, 20, 5, 16],
        ..Settings::default()
    };
    e.configure(target);
    e.process(&mut [[0.; 2]; 9600]);
    let n = target.gain.len();
    for filter in &e.filters[n..n + 3] {
        let p = filter.variable.unwrap();
        assert_eq!(p.current, p.target);
    }
    assert!((e.smooth[0] - 10f64.powf(-3. / 20.)).abs() < 1e-7);
    assert_eq!(e.s, target);
    e.configure(Settings::default());
    e.process(&mut [[0.; 2]; 9600]);
    assert_eq!(e.s, Settings::default());
    assert_eq!(e.smooth, [1., 0., 0., 0.]);
}

#[test]
fn moving_frequency_and_q_keeps_the_bass_filter_history() {
    let mut e = Engine::default();
    let mut s = Settings {
        fx: [20, 0, 0, 0, 70],
        peak: 4,
        ..Settings::default()
    };
    e.configure(s);
    e.process(&mut [[0.05, -0.05]; 4096]);
    let n = s.gain.len();
    let history = e.filters[n + 2].variable.unwrap().state;
    s.freq = 3000;
    s.q = 51;
    e.configure(s);
    assert_eq!(e.filters[n + 2].variable.unwrap().state, history);
    assert_eq!(e.remaining, 0);
}

#[test]
fn parametric_frequency_q_and_gain_are_independently_audible() {
    fn measured(s: Settings, hz: f64) -> f64 {
        let mut e = Engine::default();
        e.configure(s);
        let mut signal: Vec<_> = (0..48000)
            .map(|i| [(0.025 * (std::f64::consts::TAU * hz * i as f64 / 48000.).sin()) as f32; 2])
            .collect();
        assert!(!e.process(&mut signal));
        let energy: f64 = signal[24000..]
            .iter()
            .map(|f| f64::from(f[0]).powi(2))
            .sum::<f64>()
            / 24000.;
        20. * (energy.sqrt() / (0.025 / 2f64.sqrt())).log10()
    }
    let mut s = Settings {
        freq: 3000,
        q: 51,
        peak: -4,
        ..Settings::default()
    };
    assert!((measured(s, 3000.) + 4.).abs() < 0.02);
    let narrow = measured(s, 2000.);
    s.q = 10;
    let wide = measured(s, 2000.);
    assert!(wide < narrow - 1.0);
    assert!((measured(s, 2000.) - parametric_response_db(2000., s.freq, s.q, s.peak)).abs() < 0.02);
    s.freq = 2000;
    assert!((measured(s, 2000.) + 4.).abs() < 0.02);
    s.peak = 12;
    assert!((measured(s, 2000.) - 12.).abs() < 0.02);
    s.peak = 0;
    assert!(measured(s, 2000.).abs() < 0.02);
}

#[test]
fn preamp_remains_true_to_its_db_even_with_dynamics() {
    fn output(pre: i16) -> f64 {
        let mut e = Engine::default();
        let s = Settings {
            pre,
            fx: [0, 0, 0, 70, 0],
            ..Settings::default()
        };
        e.configure(s);
        let mut frames = [[0.04, -0.02]; 9600];
        assert!(!e.process(&mut frames));
        f64::from(frames[9599][0])
    }
    for pre in [-12, -6, 0, 6, 12] {
        let measured = 20. * (output(pre) / output(0)).log10();
        assert!(
            (measured - f64::from(pre)).abs() < 0.02,
            "{pre}: {measured}"
        );
    }
}
