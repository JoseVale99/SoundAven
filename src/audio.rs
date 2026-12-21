use std::{
    process::Command,
    sync::mpsc::Receiver,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
};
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
#[cfg(target_os = "linux")]
pub fn run(device: &str, rx: Receiver<Settings>, meter: Arc<AtomicU32>) -> Result<(), String> {
    use std::ffi::{CString, c_char, c_void};
    struct State {
        engine: Engine,
        rx: Receiver<Settings>,
        meter: Arc<AtomicU32>,
    }
    unsafe extern "C" {
        fn timbryx_run(
            target: *const c_char,
            user: *mut c_void,
            process: extern "C" fn(*mut c_void, *mut f32, u32),
            poll: extern "C" fn(*mut c_void) -> i32,
        ) -> i32;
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
        let peak = frames.iter().flatten().fold(0f32, |p, x| p.max(x.abs()));
        state.meter.fetch_max(peak.to_bits(), Ordering::Relaxed);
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
    let target = CString::new(device).map_err(|e| e.to_string())?;
    let mut state = State {
        engine: Engine::default(),
        rx,
        meter,
    };
    let r = unsafe { timbryx_run(target.as_ptr(), (&raw mut state).cast(), process, poll) };
    if r < 0 {
        Err(std::io::Error::from_raw_os_error(-r).to_string())
    } else {
        Ok(())
    }
}
#[cfg(not(target_os = "linux"))]
pub fn run(_: &str, _: Receiver<Settings>, _: Arc<AtomicU32>) -> Result<(), String> {
    Err("Linux required".into())
}
