//! Windows backend for the signed VB-CABLE virtual render endpoint or the
//! native lab driver; never capture physical outputs or microphones.
//! Routes audio without changing the Windows default device.
use super::{OutputDevice, Pending};
#[path = "windows_buffer.rs"]
mod windows_buffer;
#[path = "windows_devices.rs"]
mod windows_devices;
#[path = "windows_volume.rs"]
mod windows_volume;
use crate::{routing::Event, spectrum::Meter};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc,
};
#[cfg(test)]
use std::time::Instant;
use std::{
    collections::VecDeque,
    sync::{Arc, mpsc::Sender},
    thread,
    time::Duration,
};
use timbryx_dsp::Engine;
use wasapi::{
    AudioClient, AudioRenderClient, Device, DeviceEnumerator, Direction, SampleType, StreamMode,
    WaveFormat,
};
use windows::Win32::{
    Foundation::HANDLE,
    System::Threading::{
        AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, WaitForMultipleObjects,
    },
};
use windows_buffer::{ClockBridge, MAX_QUEUED, PREFILL};

const RATE: usize = 48_000;
const FRAME_BYTES: usize = 8;

#[cfg(test)]
static RENDER_PEAK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[cfg(test)]
static DSP_PEAK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[cfg(test)]
static RENDER_TOTAL: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
#[cfg(test)]
static RENDER_MISSING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
#[cfg(test)]
static CAPTURE_DISCONTINUITIES: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);
#[cfg(test)]
static QUEUE_DROPS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
struct Com;
impl Com {
    fn open() -> Result<Self, String> {
        wasapi::initialize_mta().ok().map_err(err)?;
        Ok(Self)
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        // Clients are created after the guard and dropped before it.
        unsafe { wasapi::deinitialize() };
    }
}
fn virtual_endpoint(label: &str) -> bool {
    let label = label.to_ascii_lowercase();
    label.contains("fxsound")
        || label.contains("soundaven")
        || label.contains("vb-audio")
        || label.contains("virtual cable")
        || label.contains("(boom audio)")
        || label.contains("cable input")
        || label.contains("voicemeeter")
}
#[derive(Clone, PartialEq, Eq)]
struct Endpoint {
    id: String,
    label: String,
    key: String,
    form: Option<u32>,
    own: bool,
    vbcable: bool,
}
fn endpoints(enumerator: &DeviceEnumerator) -> Result<Vec<Endpoint>, String> {
    let collection = enumerator
        .get_device_collection(Direction::Render)
        .map_err(err)?;
    let mut list = Vec::new();
    let metadata = windows_devices::Metadata::open().ok();
    for item in &collection {
        let device = item.map_err(err)?;
        let id = device.get_id().map_err(err)?;
        let label = device.get_friendlyname().map_err(err)?;
        let key = label.clone();
        let form = metadata.as_ref().and_then(|m| m.form_factor(&id).ok());
        let own = windows_devices::is_soundaven_endpoint(&id);
        let vbcable = windows_devices::is_vbcable_endpoint(&id);
        list.push(Endpoint {
            id,
            label,
            key,
            form,
            own,
            vbcable,
        });
    }
    // Windows usually includes the driver in the name. Disambiguate duplicates.
    let keys: Vec<_> = list.iter().map(|d| d.key.clone()).collect();
    for endpoint in &mut list {
        if keys.iter().filter(|name| *name == &endpoint.key).count() > 1 {
            endpoint.key = format!("{} [{}]", endpoint.label, endpoint.id);
        }
    }
    Ok(list)
}
fn preference_path() -> std::path::PathBuf {
    crate::path().with_file_name("windows-output-v1.json")
}
fn sort_outputs(
    list: &mut [Endpoint],
    console: Option<&str>,
    multimedia: Option<&str>,
    last: Option<&str>,
    communications: Option<&str>,
) {
    list.sort_by(|a, b| {
        let key = |e: &Endpoint| {
            let preferred = if Some(e.id.as_str()) == console {
                0
            } else if Some(e.id.as_str()) == multimedia {
                1
            } else if Some(e.id.as_str()) == last {
                2
            } else {
                3
            };
            (
                preferred,
                windows_devices::rank(e.form, &e.label),
                Some(e.id.as_str()) != communications,
            )
        };
        key(a)
            .cmp(&key(b))
            .then_with(|| a.label.cmp(&b.label))
            .then_with(|| a.id.cmp(&b.id))
    });
}
fn outputs(enumerator: &DeviceEnumerator) -> Result<Vec<Endpoint>, String> {
    use wasapi::Role;
    let default = |role| {
        enumerator
            .get_default_device_for_role(Direction::Render, role)
            .ok()
            .and_then(|d| d.get_id().ok())
    };
    let console = default(Role::Console);
    let multimedia = default(Role::Multimedia);
    let communications = default(Role::Communications);
    let last = windows_devices::remembered(&preference_path());
    let mut list = endpoints(enumerator)?;
    list.retain(|d| !d.own && !d.vbcable && !virtual_endpoint(&d.label));
    sort_outputs(
        &mut list,
        console.as_deref(),
        multimedia.as_deref(),
        last.as_deref(),
        communications.as_deref(),
    );
    Ok(list)
}
#[test]
fn selects_earphones_over_digital_when_virtual_is_default() {
    let e = |id: &str, label: &str, form| Endpoint {
        id: id.into(),
        label: label.into(),
        key: label.into(),
        form: Some(form),
        own: false,
        vbcable: false,
    };
    let mut list = vec![
        e("hdmi", "NVIDIA Digital Output", 9),
        e("speakers", "Altavoces", 1),
        e("headphones", "Auriculares", 3),
    ];
    sort_outputs(&mut list, Some("virtual"), Some("virtual"), None, None);
    assert_eq!(list[0].id, "headphones");
    sort_outputs(
        &mut list,
        Some("virtual"),
        Some("virtual"),
        Some("speakers"),
        None,
    );
    assert_eq!(list[0].id, "speakers");
    sort_outputs(
        &mut list,
        Some("hdmi"),
        Some("virtual"),
        Some("speakers"),
        None,
    );
    assert_eq!(list[0].id, "hdmi");
    list.retain(|d| d.id != "headphones");
    sort_outputs(&mut list, Some("virtual"), None, Some("headphones"), None);
    assert_eq!(list[0].id, "speakers");
}

fn select_source(list: Vec<Endpoint>, explicit: Option<&str>) -> Result<Endpoint, String> {
    if let Some(id) = explicit {
        return list
            .into_iter()
            .find(|e| e.id == id && (e.own || e.vbcable || virtual_endpoint(&e.label)))
            .ok_or_else(|| "Windows preview: virtual audio endpoint unavailable".into());
    }
    // Pack46 exposes a standard stereo input plus a separate 16-channel pin.
    // The label breaks a tie only AFTER verifying the signed-driver PnP identity;
    // a renamed physical endpoint or another virtual cable cannot be selected.
    let mut cables: Vec<_> = list
        .iter()
        .filter(|e| e.vbcable && !e.label.to_ascii_lowercase().contains("16ch"))
        .collect();
    if cables.len() > 1 {
        cables.retain(|e| {
            e.label.eq_ignore_ascii_case("CABLE Input")
                || e.label.to_ascii_lowercase().starts_with("cable input (")
        });
        if cables.len() != 1 {
            return Err("Multiple VB-CABLE inputs detected; select the standard CABLE Input or configure its exact endpoint".into());
        }
    }
    if let Some(cable) = cables.first() {
        return Ok((*cable).clone());
    }
    let mut own = list.into_iter().filter(|e| e.own);
    let source = own.next().ok_or(
        "VB-CABLE not detected; install the official signed VB-CABLE driver and select CABLE Input in Windows Sound settings",
    )?;
    if own.next().is_some() {
        return Err(
            "Multiple SoundAven playback endpoints detected; configure a specific endpoint".into(),
        );
    }
    Ok(source)
}
#[test]
fn automatic_source_requires_device_identity_and_is_unambiguous() {
    let e = |id: &str, label: &str, own| Endpoint {
        id: id.into(),
        label: label.into(),
        key: label.into(),
        form: Some(1),
        own,
        vbcable: false,
    };
    let mock = vec![
        e("physical", "Speakers", false),
        e("pretender", "SoundAven Speakers", false),
        e("boom", "Speakers (Boom Audio)", false),
        e("own", "User renamed this device", true),
    ];
    assert_eq!(select_source(mock.clone(), None).unwrap().id, "own");
    assert_eq!(
        select_source(mock.clone(), Some("boom")).unwrap().id,
        "boom"
    );
    assert!(select_source(mock.clone(), Some("physical")).is_err());
    assert!(select_source(mock[..3].to_vec(), None).is_err());
    let mut cable = e("cable", "Renamed VB-CABLE", false);
    cable.vbcable = true;
    let mut cable_only = mock[..3].to_vec();
    cable_only.push(cable.clone());
    assert_eq!(select_source(cable_only.clone(), None).unwrap().id, "cable");
    cable.id = "second-cable".into();
    cable_only.push(cable);
    assert!(select_source(cable_only.clone(), None).is_err());
    cable_only[3].label = "CABLE Input (VB-Audio Virtual Cable)".into();
    cable_only[4].label = "CABLE In 16ch (VB-Audio Virtual Cable)".into();
    assert_eq!(select_source(cable_only.clone(), None).unwrap().id, "cable");
    let only_multichannel = vec![cable_only[4].clone()];
    assert!(select_source(only_multichannel, None).is_err());
    cable_only.push(e("fake", "CABLE Input (VB-Audio Virtual Cable)", false));
    assert_eq!(select_source(cable_only.clone(), None).unwrap().id, "cable");
    cable_only[4].label = "CABLE Input (VB-Audio Virtual Cable)".into();
    assert!(select_source(cable_only, None).is_err());
    let mut duplicate = mock;
    duplicate.push(e("own-two", "SoundAven Audio Enhancer", true));
    assert!(select_source(duplicate, None).is_err());
}

pub fn endpoint_report() -> Result<Vec<String>, String> {
    let _com = Com::open()?;
    let en = DeviceEnumerator::new().map_err(err)?;
    let default = en
        .get_default_device(Direction::Render)
        .ok()
        .and_then(|d| d.get_id().ok());
    let list = endpoints(&en)?;
    Ok(list
        .into_iter()
        .map(|e| {
            format!(
                "{}{} | {} | {}",
                if default.as_ref() == Some(&e.id) {
                    "DEFAULT "
                } else {
                    ""
                },
                if e.own {
                    "SOUNDAVEN"
                } else if e.vbcable {
                    "VB-CABLE"
                } else if virtual_endpoint(&e.label) {
                    "VIRTUAL"
                } else {
                    "OUTPUT"
                },
                e.label,
                e.id
            )
        })
        .collect())
}
pub fn devices() -> Result<Vec<String>, String> {
    // The Iced executor can be an STA; enumerate on a dedicated MTA thread.
    thread::spawn(|| {
        let _com = Com::open()?;
        let en = DeviceEnumerator::new().map_err(err)?;
        Ok(outputs(&en)?.into_iter().map(|d| d.key).collect())
    })
    .join()
    .map_err(|_| "Device enumeration failed".to_string())?
}
struct DeviceWatcher {
    running: Arc<AtomicBool>,
    worker: thread::JoinHandle<()>,
    rx: mpsc::Receiver<Vec<Endpoint>>,
    preference_tx: mpsc::Sender<String>,
}
impl DeviceWatcher {
    fn start(initial: Option<String>) -> Self {
        let running = Arc::new(AtomicBool::new(true));
        let open = running.clone();
        let (tx, rx) = mpsc::sync_channel(1);
        let (preference_tx, preference_rx) = mpsc::channel::<String>();
        let worker = thread::spawn(move || {
            let Ok(_com) = Com::open() else {
                return;
            };
            let Ok(en) = DeviceEnumerator::new() else {
                return;
            };
            let path = preference_path();
            if let Some(id) = initial {
                let _ = windows_devices::remember(&path, &id);
            }
            while open.load(Ordering::Acquire) {
                if let Some(id) = preference_rx.try_iter().last() {
                    let _ = windows_devices::remember(&path, &id);
                }
                if let Ok(devices) = outputs(&en) {
                    let _ = tx.try_send(devices);
                }
                thread::park_timeout(Duration::from_millis(500));
            }
        });
        Self {
            running,
            worker,
            rx,
            preference_tx,
        }
    }
}
impl Drop for DeviceWatcher {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        self.worker.thread().unpark();
    }
}
struct AudioPriority(Option<HANDLE>);
impl AudioPriority {
    fn enter() -> Self {
        let mut index = 0;
        Self(unsafe { AvSetMmThreadCharacteristicsW(windows::core::w!("Audio"), &mut index) }.ok())
    }
}
impl Drop for AudioPriority {
    fn drop(&mut self) {
        if let Some(handle) = self.0 {
            let _ = unsafe { AvRevertMmThreadCharacteristics(handle) };
        }
    }
}
fn format() -> WaveFormat {
    WaveFormat::new(32, 32, SampleType::Float, RATE, 2, None)
}
fn client(device: &Device, direction: Direction) -> Result<AudioClient, String> {
    let mut c = device.get_iaudioclient().map_err(err)?;
    c.initialize_client(
        &format(),
        direction,
        StreamMode::EventsShared {
            autoconvert: true,
            buffer_duration_hns: 200_000,
        },
        None,
    )
    .map_err(err)?;
    Ok(c)
}
struct Playback {
    audio: AudioClient,
    render: AudioRenderClient,
    event: wasapi::Handle,
    bytes: Vec<u8>,
    meter_frames: Vec<[f32; 2]>,
}
impl Playback {
    fn open(en: &DeviceEnumerator, id: &str) -> Result<Self, String> {
        let audio = client(&en.get_device(id).map_err(err)?, Direction::Render)?;
        let event = audio.set_get_eventhandle().map_err(err)?;
        let render = audio.get_audiorenderclient().map_err(err)?;
        let bytes = vec![0; audio.get_buffer_size().map_err(err)? as usize * FRAME_BYTES];
        let meter_frames = vec![[0.; 2]; bytes.len() / FRAME_BYTES];
        render.write_to_device(&bytes, None).map_err(err)?;
        audio.start_stream().map_err(err)?;
        Ok(Self {
            audio,
            render,
            event,
            bytes,
            meter_frames,
        })
    }
}
impl Drop for Playback {
    fn drop(&mut self) {
        let _ = self.audio.stop_stream();
    }
}
pub fn run(
    device: &str,
    mut rx: Pending,
    meter: Arc<Meter>,
    notify: Option<(Sender<Event>, bool)>,
) -> Result<(), String> {
    // At sign-in the physical output may appear before the virtual driver.
    // Retry startup only; never restart an already connected audio engine.
    let mailbox = rx.0.clone();
    retry_startup(
        20,
        Duration::from_millis(500),
        || mailbox.open.load(Ordering::SeqCst),
        |connected| run_once(device, &mut rx, meter.clone(), &notify, connected),
    )
}

fn retry_startup(
    attempts: usize,
    delay: Duration,
    open: impl Fn() -> bool,
    mut attempt: impl FnMut(&mut bool) -> Result<(), String>,
) -> Result<(), String> {
    for index in 0..attempts.max(1) {
        if !open() {
            return Ok(());
        }
        let mut connected = false;
        match attempt(&mut connected) {
            Err(_) if !connected && index + 1 < attempts => {
                let deadline = std::time::Instant::now() + delay;
                while open() && std::time::Instant::now() < deadline {
                    thread::sleep(
                        Duration::from_millis(50)
                            .min(deadline.saturating_duration_since(std::time::Instant::now())),
                    );
                }
            }
            result => return result,
        }
    }
    unreachable!()
}

#[test]
fn startup_retries_until_ready_but_never_restarts_a_running_engine() {
    let mut count = 0;
    let result = retry_startup(
        4,
        Duration::ZERO,
        || true,
        |connected| {
            count += 1;
            if count < 3 {
                return Err("driver loading".into());
            }
            *connected = true;
            Err("active stream error".into())
        },
    );
    assert_eq!(count, 3);
    assert_eq!(result.unwrap_err(), "active stream error");
    assert!(retry_startup(4, Duration::ZERO, || false, |_| panic!("cancelled")).is_ok());
    assert!(retry_startup(2, Duration::ZERO, || true, |_| Err("missing driver".into())).is_err());
}

fn run_once(
    device: &str,
    rx: &mut Pending,
    meter: Arc<Meter>,
    notify: &Option<(Sender<Event>, bool)>,
    connected: &mut bool,
) -> Result<(), String> {
    let _com = Com::open()?;
    let en = DeviceEnumerator::new().map_err(err)?;
    let explicit = std::env::var("SOUNDAVEN_WINDOWS_SOURCE").ok();
    let source = select_source(endpoints(&en)?, explicit.as_deref())?;
    let mut available = outputs(&en)?;
    let mut manual = if notify.as_ref().is_some_and(|(_, automatic)| *automatic) {
        None
    } else {
        Some(device.to_owned())
    };
    let chosen = available
        .iter()
        .find(|d| d.key == device)
        .or_else(|| available.first())
        .ok_or("No physical playback device")?;
    if chosen.id == source.id {
        return Err("Input and output must be different".into());
    }
    let mut output_key = chosen.key.clone();
    let mut output_id = chosen.id.clone();

    // Start loopback only on the explicitly chosen virtual endpoint.
    let capture = client(&en.get_device(&source.id).map_err(err)?, Direction::Capture)?;
    let capture_event = capture.set_get_eventhandle().map_err(err)?;
    let capturer = capture.get_audiocaptureclient().map_err(err)?;
    let cap_frames = capture.get_buffer_size().map_err(err)? as usize;
    let mut raw = vec![0u8; cap_frames * FRAME_BYTES];
    let mut frames = vec![[0.0f32; 2]; cap_frames];
    let mut queue = VecDeque::with_capacity(MAX_QUEUED);
    // On a dedicated render-loopback endpoint the master control may be
    // downstream of capture (observed with Boom). Apply it to our rendered
    // signal without changing the physical endpoint or any other session.
    let volume = windows_volume::VolumeFollower::start(source.id.clone())?;
    let mut master = windows_volume::SmoothedGain::new(volume.gain());
    let mut playback = Playback::open(&en, &output_id)?;
    let mut engine = Engine::default();
    let mut bridge = ClockBridge::default();
    let mut prefilling = true;
    let watcher = DeviceWatcher::start(notify.as_ref().map(|_| output_id.clone()));
    let _priority = AudioPriority::enter();
    capture.start_stream().map_err(err)?;
    *connected = true;
    if let Some((tx, _)) = notify {
        let _ = tx.send(Event::Devices(to_ui(&available)));
        let _ = tx.send(Event::Output(Some(output_key.clone())));
        let _ = tx.send(Event::WindowsSource(source.label.clone()));
    }
    #[cfg(test)]
    let started = Instant::now();
    let result = (|| -> Result<(), String> {
        loop {
            match rx.take() {
                None => return Ok(()),
                Some(Some(s)) => engine.configure(s),
                Some(None) => {}
            }
            let changed = rx.0.output.try_lock().ok().and_then(|mut v| v.take());
            if let Some(next) = &changed {
                manual.clone_from(next);
            }
            let snapshot = watcher.rx.try_recv().ok().filter(|next| next != &available);
            let route_changed = changed.is_some() || snapshot.is_some();
            if let Some(next) = snapshot {
                if let Some((tx, _)) = notify {
                    let _ = tx.send(Event::Devices(to_ui(&next)));
                }
                available = next;
            }
            if route_changed {
                let chosen = manual
                    .as_ref()
                    .and_then(|key| available.iter().find(|d| &d.key == key))
                    .or_else(|| available.first())
                    .ok_or("Physical output disconnected")?;
                if chosen.id != output_id {
                    playback = Playback::open(&en, &chosen.id)?;
                    output_id.clone_from(&chosen.id);
                    output_key.clone_from(&chosen.key);
                    if notify.is_some() {
                        let _ = watcher.preference_tx.send(output_id.clone());
                        watcher.worker.thread().unpark();
                    }
                    queue.clear();
                    bridge.reset();
                    prefilling = true;
                    if let Some((tx, _)) = notify {
                        let _ = tx.send(Event::Output(Some(output_key.clone())));
                    }
                }
            }
            // Drain capture packets on the audio thread. The DSP receives the
            // same stereo 48 kHz format as Linux, with no shared DSP mutex.
            while capturer.get_next_packet_size().map_err(err)?.unwrap_or(0) > 0 {
                let (n, _info) = capturer.read_from_device(&mut raw).map_err(err)?;
                #[cfg(test)]
                if started.elapsed() > Duration::from_millis(500) && _info.flags.data_discontinuity
                {
                    CAPTURE_DISCONTINUITIES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
                let n = n as usize;
                if n == 0 {
                    break;
                }
                for (frame, bytes) in frames[..n].iter_mut().zip(raw[..n * 8].as_chunks::<8>().0) {
                    *frame = [
                        f32::from_le_bytes(bytes[..4].try_into().unwrap()),
                        f32::from_le_bytes(bytes[4..].try_into().unwrap()),
                    ]
                    .map(|x| if x.is_finite() { x } else { 0.0 });
                }
                if queue.len() + n > MAX_QUEUED {
                    let drop_count = (queue.len() + n - MAX_QUEUED).min(queue.len());
                    #[cfg(test)]
                    if started.elapsed() > Duration::from_millis(500) {
                        QUEUE_DROPS.fetch_add(drop_count, std::sync::atomic::Ordering::Relaxed);
                    }
                    queue.drain(..drop_count);
                    bridge.reset();
                }
                if engine.process(&mut frames[..n]) {
                    meter.report_limit();
                }
                #[cfg(test)]
                for frame in &frames[..n] {
                    DSP_PEAK.fetch_max(
                        frame[0].abs().max(frame[1].abs()).to_bits(),
                        std::sync::atomic::Ordering::Relaxed,
                    );
                }
                queue.extend(
                    frames[..n]
                        .iter()
                        .copied()
                        .skip(n.saturating_sub(MAX_QUEUED)),
                );
            }
            let space = playback
                .audio
                .get_available_space_in_frames()
                .map_err(err)? as usize;
            if space > 0 {
                if prefilling && queue.len() >= PREFILL {
                    prefilling = false;
                }
                if !prefilling {
                    bridge.prepare(queue.len(), space);
                }
                let mut missing = 0usize;
                let target_gain = volume.gain();
                for (bytes, sampled) in playback.bytes[..space * 8]
                    .as_chunks_mut::<8>()
                    .0
                    .iter_mut()
                    .zip(&mut playback.meter_frames[..space])
                {
                    let frame = if prefilling {
                        None
                    } else {
                        bridge.sample(&mut queue)
                    };
                    let frame = match frame {
                        Some(frame) => frame,
                        None => {
                            missing += 1;
                            [0.; 2]
                        }
                    };
                    let frame = master.apply(frame, target_gain);
                    *sampled = frame;
                    #[cfg(test)]
                    RENDER_PEAK.fetch_max(
                        frame[0].abs().max(frame[1].abs()).to_bits(),
                        std::sync::atomic::Ordering::Relaxed,
                    );
                    bytes[..4].copy_from_slice(&frame[0].to_le_bytes());
                    bytes[4..].copy_from_slice(&frame[1].to_le_bytes());
                }
                #[cfg(test)]
                if started.elapsed() > Duration::from_millis(500) {
                    use std::sync::atomic::Ordering::Relaxed;
                    RENDER_TOTAL.fetch_add(space, Relaxed);
                    RENDER_MISSING.fetch_add(missing, Relaxed);
                }
                if missing > 0 {
                    prefilling = true;
                    bridge.reset();
                }
                playback
                    .render
                    .write_to_device(&playback.bytes[..space * 8], None)
                    .map_err(err)?;
                // Display the actual rendered signal after the master gain and
                // mute, not a pre-volume DSP snapshot.
                meter.record(&playback.meter_frames[..space]);
            }
            // Timeout also permits stop and reconnection when playback is idle.
            // Capture and playback wake independently. Waiting only for the
            // render event can postpone new capture packets by a full period.
            unsafe {
                WaitForMultipleObjects(
                    &[capture_event.as_handle(), playback.event.as_handle()],
                    false,
                    20,
                );
            }
        }
    })();
    let _ = capture.stop_stream();
    result
}
fn to_ui(devices: &[Endpoint]) -> Vec<OutputDevice> {
    devices
        .iter()
        .map(|e| OutputDevice {
            name: e.key.clone(),
            label: e.key.clone(),
        })
        .collect()
}
#[test]
fn never_captures_a_physical_output() {
    assert!(virtual_endpoint(
        "FxSound Speakers (FxSound Audio Enhancer)"
    ));
    assert!(virtual_endpoint("CABLE Input (VB-Audio Virtual Cable)"));
    assert!(!virtual_endpoint("Altavoces (Realtek(R) Audio)"));
    assert!(!virtual_endpoint("HyperX QuadCast"));
}

#[test]
#[ignore = "Requires explicit virtual-source and physical-output environment variables; plays a quiet synthetic test tone"]
fn windows_hardware_preview() {
    use std::sync::atomic::Ordering::Relaxed;
    let source_id = std::env::var("SOUNDAVEN_WINDOWS_SOURCE").expect("set test virtual source");
    let output = std::env::var("SOUNDAVEN_WINDOWS_TEST_OUTPUT").expect("set physical output");
    let _com = Com::open().unwrap();
    let en = DeviceEnumerator::new().unwrap();
    for role in [
        wasapi::Role::Console,
        wasapi::Role::Multimedia,
        wasapi::Role::Communications,
    ] {
        if let Ok(default) = en.get_default_device_for_role(Direction::Render, role) {
            assert_ne!(
                default.get_id().unwrap(),
                source_id,
                "Do not run the probe on a default playback endpoint"
            );
        }
    }
    let source = endpoints(&en)
        .unwrap()
        .into_iter()
        .find(|d| d.id == source_id && virtual_endpoint(&d.label))
        .expect("dedicated virtual endpoint");
    let dev = en.get_device(&source.id).unwrap();
    let endpoint = windows_volume::endpoint(&source.id).unwrap();
    let (scalar, db, muted) = windows_volume::level(&endpoint).unwrap();
    let expected_gain = windows_volume::endpoint_gain(scalar, db, muted);
    assert!(expected_gain > 0.0, "Choose an unmuted test source");
    eprintln!("virtual endpoint master = {scalar:.3}, {db:.2} dB");
    let manager = dev.get_iaudiosessionmanager().unwrap();
    let sessions = manager.get_audiosessionenumerator().unwrap();
    for i in 0..sessions.get_count().unwrap() {
        assert_ne!(
            sessions.get_session(i).unwrap().get_state().unwrap(),
            wasapi::SessionState::Active,
            "Stop other audio applications on the virtual endpoint first"
        );
    }
    assert!(
        outputs(&en).unwrap().iter().any(|d| d.key == output),
        "Choose a physical output"
    );
    for cycle in 0..3 {
        let (tx, rx) = super::controls(timbryx_dsp::Settings::default());
        let meter = Arc::new(Meter::default());
        let worker_meter = meter.clone();
        let target = output.clone();
        let worker = thread::spawn(move || run(&target, rx, worker_meter, None));
        let mut tone = Playback::open(&en, &source.id).unwrap();
        let start = Instant::now();
        let mut phase = 0usize;
        let mut peaks = [0f32; 4];
        let mut output_peaks = [0f32; 4];
        RENDER_PEAK.store(0, Relaxed);
        DSP_PEAK.store(0, Relaxed);
        RENDER_TOTAL.store(0, Relaxed);
        RENDER_MISSING.store(0, Relaxed);
        CAPTURE_DISCONTINUITIES.store(0, Relaxed);
        QUEUE_DROPS.store(0, Relaxed);
        let mut stage = 0usize;
        while start.elapsed() < Duration::from_millis(3650) && !worker.is_finished() {
            let elapsed = start.elapsed().as_millis();
            let next_stage = if elapsed > 2700 {
                3
            } else if elapsed > 1800 {
                2
            } else if elapsed > 900 {
                1
            } else {
                0
            };
            if stage != next_stage {
                stage = next_stage;
                tx.set(timbryx_dsp::Settings {
                    pre: -12,
                    bypass: stage == 2,
                    ..Default::default()
                });
                meter.peak.swap(0, Relaxed);
            }
            let space = tone.audio.get_available_space_in_frames().unwrap() as usize;
            if space > 0 {
                for frame in tone.bytes[..space * 8].as_chunks_mut::<8>().0 {
                    // Short, quiet 1 kHz synthetic tone. No user media is logged.
                    let sample = 0.015 * (std::f32::consts::TAU * phase as f32 / 48.0).sin();
                    phase = (phase + 1) % 48;
                    frame[..4].copy_from_slice(&sample.to_le_bytes());
                    frame[4..].copy_from_slice(&sample.to_le_bytes());
                }
                tone.render
                    .write_to_device(&tone.bytes[..space * 8], None)
                    .unwrap();
            }
            let peak = f32::from_bits(DSP_PEAK.swap(0, Relaxed));
            let rendered = f32::from_bits(RENDER_PEAK.swap(0, Relaxed));
            let displayed = f32::from_bits(meter.peak.swap(0, Relaxed));
            assert!(
                (rendered - displayed).abs() < 0.002,
                "Peak meter tracks rendered output"
            );
            if elapsed > 400 + 900 * stage as u128 && elapsed < 900 + 900 * stage as u128 {
                peaks[stage] = peaks[stage].max(peak);
                output_peaks[stage] = output_peaks[stage].max(rendered);
            }
            let _ = tone.event.wait_for_event(25);
        }
        drop(tone);
        drop(tx);
        worker.join().unwrap().expect("WASAPI engine");
        eprintln!(
            "cycle {}: flat={:.5}, -12dB={:.5}, dry={:.5}, reenabled={:.5}",
            cycle + 1,
            peaks[0],
            peaks[1],
            peaks[2],
            peaks[3]
        );
        assert!(peaks[0] > 0.001, "The synthetic signal reached the DSP");
        assert!(
            peaks[1] > 0.0001 && peaks[1] < peaks[0] * 0.5,
            "Live settings affect the captured signal"
        );
        assert!(
            peaks[2] > peaks[0] * 0.7 && peaks[2] < peaks[0] * 1.3,
            "Dry bypass restores the original signal"
        );
        assert!(
            peaks[3] > 0.0001 && peaks[3] < peaks[0] * 0.5,
            "Reenabled effects use the prior gain"
        );
        for (input, output) in peaks.iter().zip(output_peaks) {
            let expected = input * expected_gain;
            assert!(
                (output - expected).abs() < expected * 0.15 + 0.00002,
                "Windows master level applied to rendered samples"
            );
        }
        eprintln!("master-adjusted output peaks: {output_peaks:?}");
        let frames = RENDER_TOTAL.load(Relaxed);
        let missing = RENDER_MISSING.load(Relaxed);
        let capture_gaps = CAPTURE_DISCONTINUITIES.load(Relaxed);
        let dropped = QUEUE_DROPS.load(Relaxed);
        eprintln!("capture discontinuities: {capture_gaps}, queue drops: {dropped}");
        eprintln!(
            "render continuity: {missing} / {frames} frames missing ({:.2}%)",
            missing as f64 / frames.max(1) as f64 * 100.0
        );
        thread::sleep(Duration::from_millis(200));
    }
}

#[cfg(test)]
#[path = "windows_native_lab.rs"]
mod windows_native_lab;
