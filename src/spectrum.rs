use std::sync::atomic::{
    AtomicBool, AtomicU32, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};
const N: usize = 2048;
pub const BANDS: usize = 24;
pub struct Meter {
    pub peak: AtomicU32,
    limited: AtomicBool,
    cursor: AtomicUsize,
    samples: [[AtomicU32; 2]; N],
}
impl Default for Meter {
    fn default() -> Self {
        Self {
            peak: AtomicU32::new(0),
            limited: AtomicBool::new(false),
            cursor: AtomicUsize::new(0),
            samples: [const { [AtomicU32::new(0), AtomicU32::new(0)] }; N],
        }
    }
}
impl Meter {
    pub fn report_limit(&self) {
        self.limited.store(true, Relaxed);
    }

    pub fn take_limit(&self) -> bool {
        self.limited.swap(false, Relaxed)
    }

    pub fn record(&self, frames: &[[f32; 2]]) {
        let start = self.cursor.load(Relaxed);
        let mut peak = 0f32;
        for (i, [l, r]) in frames.iter().copied().enumerate() {
            peak = peak.max(l.abs()).max(r.abs());
            let slot = &self.samples[start.wrapping_add(i) % N];
            slot[0].store(l.to_bits(), Relaxed);
            slot[1].store(r.to_bits(), Relaxed);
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
        // One complex FFT for two real channels. The sum of mirrored bin
        // powers retains stereo energy even when left and right cancel.
        use std::f32::consts::TAU;
        use std::sync::LazyLock;
        static WINDOW: LazyLock<[f32; N]> = LazyLock::new(|| {
            std::array::from_fn(|i| 0.5 - 0.5 * (TAU * i as f32 / N as f32).cos())
        });
        static ROOTS: LazyLock<[(f32, f32); N / 2]> =
            LazyLock::new(|| std::array::from_fn(|i| (-TAU * i as f32 / N as f32).sin_cos()));
        static BINS: LazyLock<[usize; N / 2]> = LazyLock::new(|| {
            std::array::from_fn(|i| {
                ((i as f32 * 48000. / N as f32 / 23.).ln() / 1000f32.ln() * BANDS as f32) as usize
            })
        });
        let mut buf = [[0f32; 2]; N];
        let mut power = 0.;
        for i in 0..N {
            let slot = &self.samples[end.wrapping_add(i) % N];
            let index = i.reverse_bits() >> (usize::BITS - N.trailing_zeros());
            for (v, sample) in buf[index].iter_mut().zip(slot) {
                let x = f32::from_bits(sample.load(Relaxed));
                power += x * x;
                *v = x * WINDOW[i];
            }
        }
        let mut size = 2;
        while size <= N {
            let half = size / 2;
            for j in 0..half {
                let (s, c) = ROOTS[j * N / size];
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
        for i in 1..N / 2 {
            let band = BINS[i];
            if band < BANDS {
                let [a, b] = buf[i];
                let [c, d] = buf[N - i];
                bands[band] = bands[band].max(a * a + b * b + c * c + d * d);
            }
        }
        (
            bands.map(|v| v.sqrt() * 2. / N as f32),
            (power / (2 * N) as f32).sqrt(),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limit_event_survives_clean_audio_blocks_until_sampled() {
        let meter = Meter::default();
        assert!(!meter.take_limit());
        meter.report_limit();
        meter.record(&[[0.1, 0.2]; 4]);
        assert!(meter.take_limit());
        assert!(!meter.take_limit());
    }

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
        meter.record(&signal.map(|[l, r]| [l, -r]));
        let (opposite, rms) = meter.read(&mut cursor);
        assert!((opposite[14] - 0.5).abs() < 0.001 && (rms - 0.35355).abs() < 0.001);
    }
}
