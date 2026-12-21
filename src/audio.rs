use std::{process::Command, sync::Arc, sync::mpsc::Receiver};
use timbryx_dsp::{Engine, Settings};
pub fn devices() -> Result<Vec<String>, String> {
    let dump = Command::new("pw-dump")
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
            && name != "timbryx"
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
#[derive(Default)]
struct Routes {
    preferred: String,
    available: Vec<(u32, String, bool)>,
}
impl Routes {
    fn add(&mut self, id: u32, name: &str, description: &str, form: &str, initial: bool) {
        self.remove(id);
        if name == "timbryx" || name.is_empty() {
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
        self.available.push((id, name.into(), !initial && headset));
    }
    fn remove(&mut self, id: u32) {
        self.available.retain(|(key, _, _)| *key != id)
    }
    fn selected(&self) -> Option<&str> {
        self.available
            .iter()
            .rev()
            .find(|(_, n, auto)| *auto || n == &self.preferred)
            .map(|(_, n, _)| n.as_str())
    }
}
#[cfg(target_os = "linux")]
pub fn run(
    device: &str,
    rx: Receiver<Settings>,
    meter: Arc<crate::spectrum::Meter>,
    notify: Option<(std::sync::mpsc::Sender<crate::routing::Event>, bool)>,
) -> Result<(), String> {
    use std::ffi::{CString, c_char, c_void};
    struct State {
        routes: Routes,
        current: Option<CString>,
        notify: Option<std::sync::mpsc::Sender<crate::routing::Event>>,
        router: Option<mpsc::Sender<Option<String>>>,
        engine: Engine,
        rx: Receiver<Settings>,
        meter: Arc<crate::spectrum::Meter>,
    }
    unsafe extern "C" {
        fn timbryx_run(
            user: *mut c_void,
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
        let mut last = None;
        for _ in 0..32 {
            match state.rx.try_recv() {
                Ok(s) => last = Some(s),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(_) => return 0,
            }
        }
        if let Some(s) = last {
            state.engine.configure(s)
        }
        1
    }
    extern "C" fn process(ptr: *mut c_void, data: *mut f32, n: u32) {
        let state = unsafe { &mut *ptr.cast::<State>() };
        // pw.c supplies n writable interleaved F32 stereo frames, offset zero.
        let frames = unsafe { std::slice::from_raw_parts_mut(data.cast::<[f32; 2]>(), n as usize) };
        state.engine.process(frames);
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
    lock.try_lock().map_err(|_| "Timbryx is already running")?;

    let mut state = State {
        routes: Routes {
            preferred: device.to_owned(),
            ..Default::default()
        },
        current: None,
        router: notify
            .as_ref()
            .filter(|(_, on)| *on)
            .map(|(tx, _)| crate::routing::start(tx.clone())),
        notify: notify.map(|(tx, _)| tx),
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
        state.current = None;
        if let Some(tx) = &state.notify {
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
#[cfg(not(target_os = "linux"))]
pub fn run(
    _: &str,
    _: Receiver<Settings>,
    _: Arc<crate::spectrum::Meter>,
    _: Option<(std::sync::mpsc::Sender<crate::routing::Event>, bool)>,
) -> Result<(), String> {
    Err("Linux required".into())
}

#[cfg(test)]
mod tests {
    use super::*;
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
