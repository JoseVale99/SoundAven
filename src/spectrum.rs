use std::sync::atomic::{
    AtomicU32, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};
const N: usize = 2048;
pub const BANDS: usize = 24;
pub struct Meter {
    pub peak: AtomicU32,
    cursor: AtomicUsize,
    samples: [AtomicU32; N],
}
impl Default for Meter {
    fn default() -> Self {
        Self {
            peak: AtomicU32::new(0),
            cursor: AtomicUsize::new(0),
            samples: [const { AtomicU32::new(0) }; N],
        }
    }
}
impl Meter {
    pub fn record(&self, frames: &[[f32; 2]]) {
        let start = self.cursor.load(Relaxed);
        let mut peak = 0f32;
        for (i, [l, r]) in frames.iter().copied().enumerate() {
            peak = peak.max(l.abs()).max(r.abs());
            self.samples[start.wrapping_add(i) % N].store(((l + r) * 0.5).to_bits(), Relaxed);
        }
        self.peak.fetch_max(peak.to_bits(), Relaxed);
        self.cursor.store(start.wrapping_add(frames.len()), Release);
    }
    // A lossy snapshot for display only. Analysis runs on the UI thread.
    pub fn read(&self, previous: &mut usize) -> ([f32; BANDS], f32) {
        let end = self.cursor.load(Acquire);
        if end == *previous {
            return ([0.; BANDS], 0.);
        }
        *previous = end;
        let mut buf = [[0f32; 2]; N];
        let mut power = 0.;
        for i in 0..N {
            let sample = f32::from_bits(self.samples[end.wrapping_add(i) % N].load(Relaxed));
            power += sample * sample;
            let hann = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos();
            buf[i.reverse_bits() >> (usize::BITS - N.trailing_zeros())][0] = sample * hann;
        }
        let mut size = 2;
        while size <= N {
            let half = size / 2;
            for j in 0..half {
                let (s, c) = (-std::f32::consts::TAU * j as f32 / size as f32).sin_cos();
                for block in buf.chunks_exact_mut(size) {
                    let [x, y] = block[j + half];
                    let (u, v) = (x * c - y * s, x * s + y * c);
                    let [a, b] = block[j];
                    block[j] = [a + u, b + v];
                    block[j + half] = [a - u, b - v];
                }
            }
            size *= 2;
        }
        let mut bands = [0f32; BANDS];
        for (i, [a, b]) in buf[1..N / 2].iter().enumerate() {
            let hz = (i + 1) as f32 * 48000. / N as f32;
            let band = ((hz / 23.).ln() / 1000f32.ln() * BANDS as f32) as usize;
            if band < BANDS {
                bands[band] = bands[band].max(a.hypot(*b) * 4. / N as f32)
            }
        }
        (bands, (power / N as f32).sqrt())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spectrum_and_rms() {
        let meter = Meter::default();
        let signal: [_; N] =
            std::array::from_fn(|i| [(std::f32::consts::TAU * i as f32 / 32.).sin() * 0.5; 2]);
        meter.record(&signal);
        let mut cursor = 0;
        let (bands, rms) = meter.read(&mut cursor);
        assert!((rms - 0.35355).abs() < 0.001);
        assert!((bands[14] - 0.5).abs() < 0.001);
        assert_eq!(meter.read(&mut cursor).1, 0.);
    }
}
