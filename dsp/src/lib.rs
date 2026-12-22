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
#[derive(Default, Copy, Clone)]
struct Bell {
    c: [f64; 5],
    z: [[f64; 2]; 2],
}
impl Bell {
    fn set(&mut self, hz: u16, q: f64, db: f64) {
        let a = 10f64.powf(db / 40.);
        let (s, c) = (std::f64::consts::TAU * hz as f64 / 48000.).sin_cos();
        let alpha = s / (2. * q);
        let d = 1. + alpha / a;
        let next = [
            (1. + alpha * a) / d,
            -2. * c / d,
            (1. - alpha * a) / d,
            -2. * c / d,
            (1. - alpha / a) / d,
        ];
        if next != self.c {
            self.z = [[0.; 2]; 2];
            self.c = next;
        }
    }
    fn run(&mut self, i: usize, x: f64) -> f64 {
        if self.c[0] == 1. {
            return x;
        }
        let [b, c, d, e, f] = self.c;
        let z = &mut self.z[i];
        let y = b * x + z[0];
        *z = [c * x - e * y + z[1], d * x - f * y];
        y
    }
}
const FADE: usize = 480;
pub struct Engine {
    previous_len: usize,
    previous: [Bell; 34],
    remaining: usize,
    pending: Option<Settings>,
    smooth: [f64; 4],
    filters: [Bell; 34],
    delay: Vec<[f64; 2]>,
    pos: usize,
    env: f64,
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
            pending: None,
            smooth: [1., 0., 0., 0.],
            filters: [Bell::default(); 34],
            delay: vec![[0.; 2]; 1777],
            pos: 0,
            env: 0.,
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
        self.filters[n].set(s.freq, s.q as f64 / 10., s.peak as f64);
        self.filters[n + 1].set(3600, 0.6, s.fx[0] as f64 * 0.08);
        self.filters[n + 2].set(85, 0.6, s.fx[4] as f64 * 0.09);
        self.level = 10f64.powf(s.pre as f64 / 20.);
        self.s = s;
    }
    /// Returns true if the final stereo peak limiter reduced any frame.
    pub fn process(&mut self, frames: &mut [[f32; 2]]) -> bool {
        let mut limited = false;
        for frame in frames {
            let dry = frame.map(|x| {
                if x.is_finite() {
                    x.clamp(-8., 8.) as f64
                } else {
                    0.
                }
            });
            let [_, room, width, boost, _] = self.s.fx.map(|v| v as f64 / 100.);
            for (current, target) in self.smooth.iter_mut().zip([self.level, room, width, boost]) {
                *current += (target - *current) * 0.005;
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
            // Stagger early reflections by ear and diffuse the late return.
            let early_l = self.delay[(self.pos + 966) % self.delay.len()][1];
            let early_r = self.delay[(self.pos + 674) % self.delay.len()][0];
            let [l, r] = self.delay[self.pos];
            self.delay[self.pos] = [
                y[0] + r * 0.43 + early_l * 0.16,
                y[1] + l * 0.43 + early_r * 0.16,
            ];
            self.pos = (self.pos + 1) % self.delay.len();
            let side = (y[0] - y[1]) * width * 0.25;
            y[0] += side + (early_l * 0.20 + r * 0.25) * room;
            y[1] += -side + (early_r * 0.20 + l * 0.25) * room;
            let peak = y[0].abs().max(y[1].abs());
            self.env += (peak - self.env) * if peak > self.env { 0.01 } else { 0.00015 };
            let gain = (1. + boost * 0.65) / (1. + boost * (self.env - 0.18).max(0.) * 1.8);
            self.mix += ((!self.s.bypass as u8) as f64 - self.mix) * 0.005;
            for i in 0..2 {
                y[i] = dry[i] + self.mix * (y[i] * gain - dry[i]);
            }
            let scale = 1. / y[0].abs().max(y[1].abs()).max(1.);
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
        assert_eq!(frames, [[-1., 0.25], [0.2, -0.6]]);
        assert!(!engine.process(&mut frames));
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
