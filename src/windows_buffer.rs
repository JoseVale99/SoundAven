//! A small elastic clock bridge for independent 48 kHz capture/render clocks.
use std::collections::VecDeque;

pub const PREFILL: usize = 960; // 20 ms before beginning or recovering
pub const MAX_QUEUED: usize = 2880; // never queue more than 60 ms
const RESERVE: f64 = 480.0; // aim for 10 ms remaining after a render block
const MAX_CORRECTION: f64 = 0.0015;

pub struct ClockBridge {
    phase: f64,
    ratio: f64,
    previous: Option<[f32; 2]>,
}
impl Default for ClockBridge {
    fn default() -> Self {
        Self {
            phase: 0.,
            ratio: 1.,
            previous: None,
        }
    }
}
impl ClockBridge {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn prepare(&mut self, queued: usize, requested: usize) {
        // Correct only slow clock mismatch, rather than dropping whole packets.
        let reserve = queued.saturating_sub(requested) as f64;
        let error = (reserve - RESERVE) / 960.;
        let target = 1.0 + (error * MAX_CORRECTION).clamp(-MAX_CORRECTION, MAX_CORRECTION);
        self.ratio += (target - self.ratio) * 0.08;
    }
    pub fn sample(&mut self, queue: &mut VecDeque<[f32; 2]>) -> Option<[f32; 2]> {
        let b = *queue.front()?;
        let a = self.previous.unwrap_or(b);
        let c = queue.get(1).copied().unwrap_or(b);
        let d = queue.get(2).copied().unwrap_or(c);
        let t = self.phase as f32;
        let mut frame = b;
        if t > f32::EPSILON {
            // Four-point interpolation preserves more high-frequency content
            // than two-point linear interpolation. Rate changes are tiny.
            for i in 0..2 {
                let p0 = a[i];
                let p1 = b[i];
                let p2 = c[i];
                let p3 = d[i];
                frame[i] = (p1
                    + 0.5
                        * t
                        * (p2 - p0
                            + t * (2. * p0 - 5. * p1 + 4. * p2 - p3
                                + t * (3. * (p1 - p2) + p3 - p0))))
                    .clamp(-1., 1.);
            }
        }
        self.phase += self.ratio;
        let consumed = self.phase.floor() as usize;
        self.phase -= consumed as f64;
        for _ in 0..consumed {
            if let Some(frame) = queue.pop_front() {
                self.previous = Some(frame);
            } else {
                self.phase = 0.0;
                break;
            }
        }
        Some(frame)
    }
}

#[test]
fn compensates_drift_in_either_direction_without_starving() {
    for ppm in [-250., 250.] {
        let mut bridge = ClockBridge::default();
        let mut q = VecDeque::from(vec![[0.25, -0.25]; PREFILL]);
        let mut capture_phase = 0f64;
        for _ in 0..6000 {
            capture_phase += 480. * (1. + ppm / 1_000_000.);
            let n = capture_phase.floor() as usize;
            capture_phase -= n as f64;
            q.extend(std::iter::repeat_n([0.25, -0.25], n));
            bridge.prepare(q.len(), 480);
            for _ in 0..480 {
                assert_eq!(bridge.sample(&mut q), Some([0.25, -0.25]));
            }
            assert!(!q.is_empty());
            assert!(q.len() < MAX_QUEUED);
        }
    }
}
