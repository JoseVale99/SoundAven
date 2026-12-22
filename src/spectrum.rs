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

/// UI-only level ballistics. A missing audio packet is not a zero-valued
/// packet; avoid flashing the label while the stream is between callbacks.
#[derive(Default)]
pub struct DisplayLevels {
    pub peak: f32,
    pub rms: f32,
    pub signal_seen: Option<std::time::Instant>,
    pending_peak: f32,
    pending_rms: Option<f32>,
    last_update: Option<std::time::Instant>,
}
impl DisplayLevels {
    const FLOOR: f32 = 0.0001; // -80 dBFS, below typical audible signal
    const HOLD: std::time::Duration = std::time::Duration::from_millis(750);
    const UPDATE: std::time::Duration = std::time::Duration::from_millis(125);
    pub fn observe(&mut self, now: std::time::Instant, peak: f32, rms: Option<f32>) {
        let peak = if peak.is_finite() { peak.abs() } else { 0. };
        let rms = rms.filter(|r| r.is_finite()).map(f32::abs);
        if peak >= Self::FLOOR || rms.is_some_and(|r| r >= Self::FLOOR) {
            self.signal_seen = Some(now);
        } else if self
            .signal_seen
            .is_some_and(|seen| now.saturating_duration_since(seen) >= Self::HOLD)
        {
            *self = Self::default();
        }
        if self.signal_seen.is_none() {
            self.peak = 0.;
            self.rms = 0.;
            return;
        }
        self.pending_peak = self.pending_peak.max(peak);
        if let Some(rms) = rms {
            self.pending_rms = Some(rms);
        }
        if self
            .last_update
            .is_none_or(|last| now.saturating_duration_since(last) >= Self::UPDATE)
        {
            // Peak follows attacks quickly, with a slower visual release.
            self.peak = self.pending_peak.max(self.peak * 0.72);
            self.pending_peak = 0.;
            if let Some(rms) = self.pending_rms.take() {
                self.rms = if self.last_update.is_none() {
                    rms
                } else {
                    self.rms + (rms - self.rms) * 0.45
                };
            }
            self.last_update = Some(now);
        }
    }
    pub fn db(value: f32) -> f32 {
        20. * value.max(Self::FLOOR).log10()
    }
}
#[test]
fn levels_ignore_missing_packets_hold_silence_and_reject_noise() {
    use std::time::{Duration, Instant};
    let now = Instant::now();
    let mut l = DisplayLevels::default();
    l.observe(now, 0.00001, Some(0.000005));
    assert!(l.signal_seen.is_none());
    l.observe(now, 0.5, Some(0.25));
    assert_eq!(l.rms, 0.25);
    assert_eq!(l.peak, 0.5);
    l.observe(now + Duration::from_millis(33), 0., None);
    assert_eq!(l.rms, 0.25);
    assert_eq!(l.peak, 0.5);
    l.observe(now + Duration::from_millis(125), 0., None);
    assert!(l.signal_seen.is_some());
    assert!(l.peak > 0.);
    assert_eq!(l.rms, 0.25);
    l.observe(now + Duration::from_millis(751), 0., Some(0.));
    assert!(l.signal_seen.is_none());
    assert_eq!((l.peak, l.rms), (0., 0.));
    l.observe(now + Duration::from_millis(900), 0.00001, Some(0.000001));
    assert!(l.signal_seen.is_none());
}
