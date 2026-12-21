use super::{audio, path};
use std::{io, sync::mpsc, thread, time::Duration};
use timbryx_dsp::Settings;
fn profile() -> io::Result<Settings> {
    let bytes = match std::fs::read(path()) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Settings::default()),
        Err(e) => return Err(e),
    };
    let s: Settings = serde_json::from_slice(&bytes)?;
    if !s.valid() {
        return Err(io::Error::other("Invalid profile"));
    }
    Ok(s)
}
pub fn serve(target: Option<String>) -> Result<(), String> {
    let devices = audio::devices()?;
    let device = target
        .or_else(|| devices.first().cloned())
        .filter(|d| devices.contains(d))
        .ok_or("Output unavailable")?;
    let (tx, rx) = mpsc::sync_channel(1);
    let mut current = profile().map_err(|e| e.to_string())?;
    tx.send(current).map_err(|e| e.to_string())?;
    let worker = thread::spawn(move || audio::run(&device, rx, Default::default(), None));
    while !worker.is_finished() {
        thread::sleep(Duration::from_millis(300));
        if let Ok(next) = profile()
            && next != current
            && tx.try_send(next).is_ok()
        {
            current = next
        }
    }
    worker.join().map_err(|_| "Audio worker failed")?
}
