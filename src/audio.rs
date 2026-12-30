use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU32, Ordering::SeqCst},
};
#[cfg(target_os = "linux")]
use timbryx_dsp::Engine;
use timbryx_dsp::{Gains, Settings};
#[cfg(target_os = "windows")]
#[path = "audio_windows.rs"]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::{devices, endpoint_report, run};

// Single writer, single consumer. A generation around the atomic fields
// prevents torn settings; the data thread skips an in-progress edit.
struct Mailbox {
    open: AtomicBool,
    generation: AtomicU32,
    words: [AtomicU32; 42],
    output: Mutex<Option<Option<String>>>,
}
pub struct Controls(Arc<Mailbox>);
pub struct Pending(Arc<Mailbox>, u32);

pub fn controls(initial: Settings) -> (Controls, Pending) {
    let mailbox = Arc::new(Mailbox {
        open: AtomicBool::new(true),
        generation: AtomicU32::new(0),
        words: std::array::from_fn(|_| AtomicU32::new(0)),
        output: Mutex::new(None),
    });
    let tx = Controls(mailbox.clone());
    tx.set(initial);
    (tx, Pending(mailbox, 0))
}
impl Controls {
    pub fn set_output(&self, next: Option<String>) {
        *self.0.output.lock().unwrap_or_else(|e| e.into_inner()) = Some(next);
    }

    pub fn set(&self, next: Settings) {
        let mut words = [0; 42];
        words[0] = next.gain.len() as u32;
        for (word, gain) in words[1..32].iter_mut().zip(next.gain.iter()) {
            *word = *gain as i32 as u32;
        }
        for (word, fx) in words[32..37].iter_mut().zip(next.fx) {
            *word = u32::from(fx);
        }
        words[37] = next.pre as i32 as u32;
        words[38] = u32::from(next.freq);
        words[39] = u32::from(next.q);
        words[40] = next.peak as i32 as u32;
        words[41] = u32::from(next.bypass);
        self.0.generation.fetch_add(1, SeqCst);
        for (dst, value) in self.0.words.iter().zip(words) {
            dst.store(value, SeqCst);
        }
        self.0.generation.fetch_add(1, SeqCst);
    }
}
impl Drop for Controls {
    fn drop(&mut self) {
        self.0.open.store(false, SeqCst);
    }
}
impl Pending {
    pub(crate) fn take(&mut self) -> Option<Option<Settings>> {
        if !self.0.open.load(SeqCst) {
            return None;
        }
        let first = self.0.generation.load(SeqCst);
        if first == self.1 || first & 1 != 0 {
            return Some(None);
        }
        let words = self.0.words.each_ref().map(|w| w.load(SeqCst));
        if self.0.generation.load(SeqCst) != first {
            return Some(None);
        }
        let mut gain = match words[0] {
            10 => Gains::Ten([0; 10]),
            15 => Gains::Fifteen([0; 15]),
            31 => Gains::Third([0; 31]),
            _ => return Some(None),
        };
        for (dst, value) in gain.iter_mut().zip(&words[1..32]) {
            *dst = *value as i16;
        }
        let mut fx = [0; 5];
        for (dst, value) in fx.iter_mut().zip(&words[32..37]) {
            *dst = *value as u8;
        }
        self.1 = first;
        Some(Some(Settings {
            gain,
            fx,
            pre: words[37] as i16,
            freq: words[38] as u16,
            q: words[39] as u16,
            peak: words[40] as i16,
            bypass: words[41] != 0,
        }))
    }
}

#[cfg(target_os = "linux")]
pub fn devices() -> Result<Vec<String>, String> {
    let dump = std::process::Command::new("pw-dump")
        .output()
        .map_err(|e| e.to_string())?;
    if !dump.status.success() {
        return Err(String::from_utf8_lossy(&dump.stderr).into_owned());
    }
    let objects: Vec<serde_json::Value> =
        serde_json::from_slice(&dump.stdout).map_err(|e| e.to_string())?;
    let mut list = Vec::new();
    let mut default = None;
    for item in &objects {
        let props = &item["info"]["props"];
        if item["type"] == "PipeWire:Interface:Node"
            && props["media.class"] == "Audio/Sink"
            && let Some(name) = props["node.name"].as_str()
            && output_is_eligible(name)
        {
            list.push(name.to_owned())
        }
        if let Some(metadata) = item["metadata"].as_array() {
            for entry in metadata {
                if entry["key"] == "default.audio.sink" {
                    default = entry["value"]["name"].as_str()
                }
            }
        }
    }
    list.sort_by_key(|s| Some(s.as_str()) != default);
    Ok(list)
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputDevice {
    pub name: String,
    label: String,
}

#[cfg(test)]
impl OutputDevice {
    pub(crate) fn documentation_fixture(name: &str, label: &str) -> Self {
        Self {
            name: name.into(),
            label: label.into(),
        }
    }
}

impl std::fmt::Display for OutputDevice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

#[cfg(any(target_os = "linux", test))]
fn output_is_eligible(name: &str) -> bool {
    !name.is_empty() && !matches!(name, "timbryx" | "timbryx.output" | "auto_null")
}

#[derive(Default)]
#[cfg(any(target_os = "linux", test))]
struct Routes {
    preferred: String,
    available: Vec<(u32, OutputDevice, bool)>,
    manual: Option<String>,
}
#[cfg(any(target_os = "linux", test))]
impl Routes {
    fn add(&mut self, id: u32, name: &str, description: &str, form: &str, initial: bool) {
        self.remove(id);
        if !output_is_eligible(name) {
            return;
        }
        let label = format!("{name} {description} {form}").to_lowercase();
        let headset = [
            "headphone",
            "headset",
            "earbud",
            "auricular",
            "audífono",
            "airpods",
        ]
        .iter()
        .any(|v| label.contains(v));
        self.available.push((
            id,
            OutputDevice {
                name: name.into(),
                label: if description.is_empty() {
                    name
                } else {
                    description
                }
                .into(),
            },
            !initial && headset,
        ));
    }
    fn remove(&mut self, id: u32) {
        self.available.retain(|(key, _, _)| *key != id)
    }
    fn devices(&self) -> Vec<OutputDevice> {
        let mut devices: Vec<_> = self.available.iter().map(|(_, d, _)| d.clone()).collect();
        devices.sort_by(|a, b| a.label.cmp(&b.label).then(a.name.cmp(&b.name)));
        devices.dedup_by(|a, b| a.name == b.name);
        devices
    }

    fn selected(&self) -> Option<&str> {
        if let Some(manual) = &self.manual
            && self
                .available
                .iter()
                .any(|(_, device, _)| &device.name == manual)
        {
            return Some(manual);
        }
        self.available
            .iter()
            .rev()
            .find(|(_, device, auto)| *auto || device.name == self.preferred)
            .map(|(_, device, _)| device.name.as_str())
    }
}
#[cfg(target_os = "linux")]
pub fn run(
    device: &str,
    rx: Pending,
    meter: Arc<crate::spectrum::Meter>,
    notify: Option<(std::sync::mpsc::Sender<crate::routing::Event>, bool)>,
) -> Result<(), String> {
    use std::ffi::{CString, c_char, c_void};
    struct State {
        routes: Routes,
        current: Option<CString>,
        available: Vec<OutputDevice>,
        notify: Option<std::sync::mpsc::Sender<crate::routing::Event>>,
        router: Option<mpsc::Sender<Option<String>>>,
        open: Arc<Mailbox>,
    }
    // PipeWire owns the DSP exclusively on the playback data thread.
    // State is independent and only touched by the main-loop callbacks.
    struct Dsp {
        engine: Engine,
        rx: Pending,
        meter: Arc<crate::spectrum::Meter>,
    }
    unsafe extern "C" {
        fn timbryx_run(
            user: *mut c_void,
            audio_user: *mut c_void,
            process: extern "C" fn(*mut c_void, *mut f32, u32),
            poll: extern "C" fn(*mut c_void) -> i32,
            device: extern "C" fn(
                *mut c_void,
                u32,
                *const c_char,
                *const c_char,
                *const c_char,
                i32,
            ),
            target: extern "C" fn(*mut c_void) -> *const c_char,
            player: extern "C" fn(*mut c_void),
        ) -> i32;
    }
    extern "C" fn player(ptr: *mut c_void) {
        let state = unsafe { &mut *ptr.cast::<State>() };
        if let (Some(router), Some(current)) = (&state.router, &state.current) {
            let _ = router.send(Some(current.to_string_lossy().into_owned()));
        }
    }
    extern "C" fn change(
        ptr: *mut c_void,
        id: u32,
        name: *const c_char,
        desc: *const c_char,
        form: *const c_char,
        initial: i32,
    ) {
        let state = unsafe { &mut *ptr.cast::<State>() };
        if name.is_null() {
            state.routes.remove(id);
            return;
        }
        // The registry owns these strings for the duration of the callback.
        let read = |s: *const c_char| {
            if s.is_null() {
                ""
            } else {
                unsafe { std::ffi::CStr::from_ptr(s) }
                    .to_str()
                    .unwrap_or("")
            }
        };
        state
            .routes
            .add(id, read(name), read(desc), read(form), initial != 0);
    }
    extern "C" fn target(ptr: *mut c_void) -> *const c_char {
        let state = unsafe { &mut *ptr.cast::<State>() };
        let available = state.routes.devices();
        if available != state.available {
            state.available = available;
            if let Some(tx) = &state.notify {
                let _ = tx.send(crate::routing::Event::Devices(state.available.clone()));
            }
        }
        let next = state.routes.selected();
        if state.current.as_ref().and_then(|v| v.to_str().ok()) != next {
            state.current = next.and_then(|v| CString::new(v).ok());
            if let Some(tx) = &state.notify {
                let _ = tx.send(crate::routing::Event::Output(next.map(String::from)));
                if let Some(router) = &state.router {
                    let _ = router.send(next.map(String::from));
                }
            }
        }
        state
            .current
            .as_ref()
            .map_or(std::ptr::null(), |v| v.as_ptr())
    }
    // The loop owns the State exclusively and dispatches synchronously until teardown.
    extern "C" fn poll(ptr: *mut c_void) -> i32 {
        let state = unsafe { &mut *ptr.cast::<State>() };
        if !state.open.open.load(SeqCst) {
            return 0;
        }
        if let Some(next) = state
            .open
            .output
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            state.routes.manual = next;
            return 3; // RUN | ROUTE_CHANGED (consumed by the PipeWire control loop).
        }
        1
    }
    extern "C" fn process(ptr: *mut c_void, data: *mut f32, n: u32) {
        let state = unsafe { &mut *ptr.cast::<Dsp>() };
        if let Some(Some(settings)) = state.rx.take() {
            state.engine.configure(settings);
        }
        // pw.c supplies n writable interleaved F32 stereo frames, offset zero.
        let frames = unsafe { std::slice::from_raw_parts_mut(data.cast::<[f32; 2]>(), n as usize) };
        if state.engine.process(frames) {
            state.meter.report_limit();
        }
        state.meter.record(frames);
    }
    use std::sync::mpsc;
    if device == "timbryx" || device.is_empty() {
        return Err("Invalid target".into());
    }
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR missing")?;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(std::path::PathBuf::from(runtime).join("timbryx.lock"))
        .map_err(|e| e.to_string())?;
    lock.try_lock()
        .map_err(|_| "SoundAven is already running")?;

    let mut state = State {
        routes: Routes {
            preferred: device.to_owned(),
            ..Default::default()
        },
        current: None,
        available: Vec::new(),
        router: notify
            .as_ref()
            .filter(|(_, on)| *on)
            .map(|(tx, _)| crate::routing::start(tx.clone())),
        notify: notify.map(|(tx, _)| tx),
        open: rx.0.clone(),
    };
    let mut dsp = Dsp {
        engine: Engine::default(),
        rx,
        meter,
    };
    let mut delay = 250;
    loop {
        let started = std::time::Instant::now();
        let r = unsafe {
            timbryx_run(
                (&raw mut state).cast(),
                (&raw mut dsp).cast(),
                process,
                poll,
                change,
                target,
                player,
            )
        };
        if r == 0 {
            return Ok(());
        }
        let err = std::io::Error::from_raw_os_error(-r);
        if !matches!(
            err.kind(),
            std::io::ErrorKind::BrokenPipe
                | std::io::ErrorKind::ConnectionReset
                | std::io::ErrorKind::ConnectionRefused
                | std::io::ErrorKind::NotFound
                | std::io::ErrorKind::NotConnected
                | std::io::ErrorKind::HostUnreachable
        ) {
            return Err(err.to_string());
        }
        state.routes.available.clear();
        state.available.clear();
        state.current = None;
        if let Some(tx) = &state.notify {
            let _ = tx.send(crate::routing::Event::Devices(Vec::new()));
            let _ = tx.send(crate::routing::Event::Output(None));
        }
        if started.elapsed().as_secs() > 3 {
            delay = 250;
        }
        // Keep the lock and service control messages during a server restart.
        for _ in 0..delay / 25 {
            if poll((&raw mut state).cast()) == 0 {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        delay = (delay * 2).min(3000);
    }
}
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn run(
    _: &str,
    _: Pending,
    _: Arc<crate::spectrum::Meter>,
    _: Option<(std::sync::mpsc::Sender<crate::routing::Event>, bool)>,
) -> Result<(), String> {
    Err("Linux required".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn controls_coalesce_to_the_latest_edit_without_waiting() {
        let (tx, mut rx) = controls(Settings::default());
        for pre in -12..=12 {
            tx.set(Settings {
                pre,
                ..Default::default()
            });
        }
        tx.0.generation.fetch_add(1, SeqCst);
        assert_eq!(rx.take(), Some(None));
        tx.0.generation.fetch_add(1, SeqCst);
        assert_eq!(rx.take().unwrap().unwrap().pre, 12);
        assert_eq!(rx.take(), Some(None));
        drop(tx);
        assert_eq!(rx.take(), None);
    }

    #[test]
    fn control_snapshot_never_mixes_two_presets() {
        let left = Settings {
            gain: Gains::Ten([-4; 10]),
            pre: -4,
            fx: [10; 5],
            ..Default::default()
        };
        let right = Settings {
            gain: Gains::Third([6; 31]),
            pre: 6,
            fx: [90; 5],
            ..Default::default()
        };
        let (tx, mut rx) = controls(left);
        let writer = std::thread::spawn(move || {
            for i in 0..20000 {
                tx.set(if i % 2 == 0 { left } else { right });
            }
        });
        while let Some(snapshot) = rx.take() {
            if let Some(s) = snapshot {
                assert!(s == left || s == right);
            }
        }
        writer.join().unwrap();
    }

    #[test]
    fn manual_output_overrides_headphone_detection_and_can_return_to_auto() {
        let mut routes = Routes {
            preferred: "studio".into(),
            ..Default::default()
        };
        routes.add(1, "studio", "Built-in audio", "", true);
        routes.add(2, "usb", "USB audio", "", true);
        routes.add(3, "bluetooth", "Bluetooth headset", "", false);
        routes.add(4, "timbryx", "SoundAven", "", false);
        routes.add(5, "auto_null", "Dummy Output", "", false);
        assert_eq!(
            routes
                .devices()
                .iter()
                .map(|v| v.name.as_str())
                .collect::<Vec<_>>(),
            ["bluetooth", "studio", "usb"]
        );
        assert_eq!(routes.selected(), Some("bluetooth"));
        routes.manual = Some("usb".into());
        assert_eq!(routes.selected(), Some("usb"));
        routes.remove(2);
        assert_eq!(routes.selected(), Some("bluetooth"));
        routes.add(6, "usb", "USB audio", "", false);
        assert_eq!(routes.selected(), Some("usb"));
        routes.manual = None;
        assert_eq!(routes.selected(), Some("bluetooth"));
    }

    #[test]
    fn unplug_and_return() {
        let mut routes = Routes {
            preferred: "studio".into(),
            ..Default::default()
        };
        routes.add(1, "studio", "", "", true);
        routes.add(2, "usb", "Headphones", "", true);
        assert_eq!(routes.selected(), Some("studio"));
        routes.add(3, "bluetooth", "", "headset", false);
        routes.add(4, "hdmi", "Monitor", "", false);
        assert_eq!(routes.selected(), Some("bluetooth"));
        routes.remove(3);
        assert_eq!(routes.selected(), Some("studio"));
        routes.remove(1);
        routes.add(5, "timbryx", "headset", "", false);
        assert_eq!(routes.selected(), None);
        routes.add(9, "studio", "", "", false);
        assert_eq!(routes.selected(), Some("studio"));
    }
}
