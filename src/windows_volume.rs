//! Read-only Windows Core Audio endpoint master-volume access.
use windows::{
    Win32::{
        Media::Audio::{Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator},
        System::Com::{CLSCTX_ALL, CoCreateInstance},
    },
    core::HSTRING,
};
pub fn endpoint(id: &str) -> windows::core::Result<IAudioEndpointVolume> {
    // Caller keeps COM initialized for the lifetime of this interface.
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let wide = HSTRING::from(id);
        let device = en.GetDevice(&wide)?;
        device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
    }
}
pub fn level(v: &IAudioEndpointVolume) -> windows::core::Result<(f32, f32, bool)> {
    unsafe {
        Ok((
            v.GetMasterVolumeLevelScalar()?,
            v.GetMasterVolumeLevel()?,
            v.GetMute()?.as_bool(),
        ))
    }
}

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering::*},
        mpsc,
    },
    thread,
    time::Duration,
};

/// Endpoint's scalar is audio-tapered, not a linear sample multiplier.
/// Use the native decibel level; never add gain above unity.
pub fn endpoint_gain(scalar: f32, db: f32, muted: bool) -> f32 {
    if muted || !scalar.is_finite() || scalar <= 0.0 || !db.is_finite() {
        0.0
    } else {
        10.0f32.powf(db.min(0.0) / 20.0).clamp(0.0, 1.0)
    }
}
fn read_gain(v: &IAudioEndpointVolume) -> windows::core::Result<f32> {
    let (scalar, db, mute) = level(v)?;
    Ok(endpoint_gain(scalar, db, mute))
}

struct ComGuard;
impl Drop for ComGuard {
    fn drop(&mut self) {
        unsafe { wasapi::deinitialize() };
    }
}

/// Poll on a dedicated control thread. The real-time render loop only
/// reads an atomic; this never writes a Windows master or session volume.
pub struct VolumeFollower {
    gain: Arc<AtomicU32>,
    running: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl VolumeFollower {
    pub fn start(id: String) -> Result<Self, String> {
        let gain = Arc::new(AtomicU32::new(0));
        let running = Arc::new(AtomicBool::new(true));
        let (ready, wait) = mpsc::sync_channel(1);
        let g = gain.clone();
        let r = running.clone();
        let worker = thread::spawn(move || {
            let result = (|| -> Result<(), String> {
                wasapi::initialize_mta().ok().map_err(|e| e.to_string())?;
                let _com = ComGuard;
                let volume = endpoint(&id).map_err(|e| e.to_string())?;
                let initial = read_gain(&volume).map_err(|e| e.to_string())?;
                g.store(initial.to_bits(), Release);
                let _ = ready.send(Ok(()));
                while r.load(Acquire) {
                    thread::sleep(Duration::from_millis(40));
                    // A failed volume read fails silent, not at full amplitude.
                    let next = read_gain(&volume).unwrap_or(0.0);
                    g.store(next.to_bits(), Release);
                }
                Ok(())
            })();
            if let Err(e) = result {
                g.store(0, Release);
                let _ = ready.try_send(Err(e));
            }
        });
        let follower = Self {
            gain,
            running,
            worker: Some(worker),
        };
        wait.recv_timeout(Duration::from_secs(2))
            .map_err(|_| "Windows volume unavailable".to_owned())??;
        Ok(follower)
    }
    pub fn gain(&self) -> f32 {
        f32::from_bits(self.gain.load(Acquire))
    }
}
impl Drop for VolumeFollower {
    fn drop(&mut self) {
        self.running.store(false, Release);
        if let Some(worker) = self.worker.take() {
            // Do not hang the audio thread during a device/COM failure.
            if worker.is_finished() {
                let _ = worker.join();
            }
        }
    }
}
#[derive(Debug)]
pub struct SmoothedGain(f32);
impl SmoothedGain {
    pub fn new(initial: f32) -> Self {
        Self(initial)
    }
    pub fn apply(&mut self, frame: [f32; 2], target: f32) -> [f32; 2] {
        if target == 0.0 {
            self.0 = 0.0;
        } else {
            self.0 += (target - self.0) * 0.005;
        }
        frame.map(|sample| sample * self.0)
    }
}
#[test]
fn windows_volume_respects_decibels_and_mute() {
    let gain = endpoint_gain(0.5, -12.0, false);
    assert!((gain - 0.25118864).abs() < 0.00001);
    assert_eq!(endpoint_gain(0.0, -96.0, false), 0.);
    assert_eq!(endpoint_gain(1.0, 0., true), 0.);
    assert_eq!(endpoint_gain(1.0, 6., false), 1.);
    let mut smooth = SmoothedGain::new(1.);
    assert_eq!(smooth.apply([0.5, -0.5], 0.), [0., 0.]);
    let f = smooth.apply([0.5, -0.5], 1.);
    assert!(f[0] > 0. && f[0] < 0.01);
    assert_eq!(f[0], -f[1]);
    for _ in 0..3000 {
        smooth.apply([0., 0.], gain);
    }
    let f = smooth.apply([0.5, -0.5], gain);
    assert!((f[0] - 0.5 * gain).abs() < 0.00001);
}
