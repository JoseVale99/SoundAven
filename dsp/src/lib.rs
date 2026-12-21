use serde::{Deserialize, Serialize};
pub const HZ: [u16; 10] = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Settings {
    pub gain: [i16; 10],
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
            gain: [0; 10],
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
        let [b, c, d, e, f] = self.c;
        let z = &mut self.z[i];
        let y = b * x + z[0];
        *z = [c * x - e * y + z[1], d * x - f * y];
        y
    }
}
const FADE: usize = 480;
pub struct Engine {
    previous: [Bell; 13],
    remaining: usize,
    pending: Option<Settings>,
    smooth: [f64; 4],
    filters: [Bell; 13],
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
            previous: [Bell::default(); 13],
            remaining: 0,
            pending: None,
            smooth: [1., 0., 0., 0.],
            filters: [Bell::default(); 13],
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
        self.previous = self.filters;
        self.remaining = FADE;
        self.apply(s);
    }
    fn apply(&mut self, s: Settings) {
        for (i, h) in HZ.into_iter().enumerate() {
            self.filters[i].set(h, 1.41, s.gain[i] as f64)
        }
        self.filters[10].set(s.freq, s.q as f64 / 10., s.peak as f64);
        self.filters[11].set(3600, 0.8, s.fx[0] as f64 * 0.05);
        self.filters[12].set(85, 0.7, s.fx[4] as f64 * 0.07);
        self.level = 10f64.powf(s.pre as f64 / 20.);
        self.s = s;
    }
    pub fn process(&mut self, frames: &mut [[f32; 2]]) {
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
                for b in &mut self.filters {
                    *x = b.run(i, *x)
                }
                if self.remaining > 0 {
                    let mut old = dry[i] * level;
                    for b in &mut self.previous {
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
            let [l, r] = self.delay[self.pos];
            self.delay[self.pos] = [y[0] + r * 0.41, y[1] + l * 0.41];
            self.pos = (self.pos + 1) % self.delay.len();
            let side = (y[0] - y[1]) * width * 0.25;
            y[0] += side + r * room * 0.23;
            y[1] += -side + l * room * 0.23;
            let peak = y[0].abs().max(y[1].abs());
            self.env += (peak - self.env) * if peak > self.env { 0.01 } else { 0.00015 };
            let gain = (1. + boost * 0.65) / (1. + boost * (self.env - 0.18).max(0.) * 1.8);
            self.mix += ((!self.s.bypass as u8) as f64 - self.mix) * 0.005;
            for i in 0..2 {
                y[i] = dry[i] + self.mix * (y[i] * gain - dry[i]);
            }
            let scale = 1. / y[0].abs().max(y[1].abs()).max(1.);
            *frame = y.map(|x| (x * scale) as f32)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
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
            gain: [12; 10],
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
