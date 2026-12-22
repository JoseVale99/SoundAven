use super::{audio, path};
use std::{io, thread, time::Duration};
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
    let mut current = profile().map_err(|e| e.to_string())?;
    let (tx, rx) = audio::controls(current);
    let worker = thread::spawn(move || audio::run(&device, rx, Default::default(), None));
    while !worker.is_finished() {
        thread::sleep(Duration::from_millis(300));
        if let Ok(next) = profile()
            && next != current
        {
            tx.set(next);
            current = next
        }
    }
    worker.join().map_err(|_| "Audio worker failed")?
}
