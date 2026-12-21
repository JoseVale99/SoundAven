use std::{
    io::{Read, Write},
    process::{Child, Command, Stdio},
    sync::mpsc::Receiver,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
};
use timbryx_dsp::{Engine, Settings};
fn pactl(args: &[&str]) -> Result<String, String> {
    let r = Command::new("pactl")
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !r.status.success() {
        return Err(String::from_utf8_lossy(&r.stderr).into_owned());
    }
    Ok(String::from_utf8_lossy(&r.stdout).trim().into())
}
pub fn devices() -> Result<Vec<String>, String> {
    let default = pactl(&["get-default-sink"])?;
    let mut list: Vec<_> = pactl(&["list", "short", "sinks"])?
        .lines()
        .filter_map(|l| l.split_whitespace().nth(1))
        .filter(|s| *s != "timbryx")
        .map(String::from)
        .collect();
    list.sort_by_key(|s| s != &default);
    Ok(list)
}
struct Route(String);
impl Drop for Route {
    fn drop(&mut self) {
        let _ = pactl(&["unload-module", &self.0]);
    }
}
struct Stream(Child);
impl Drop for Stream {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
pub fn run(device: &str, rx: Receiver<Settings>, meter: Arc<AtomicU32>) -> Result<(), String> {
    if !devices()?.iter().any(|s| s == device)
        || pactl(&["list", "short", "sinks"])?
            .lines()
            .any(|l| l.split_whitespace().nth(1) == Some("timbryx"))
    {
        return Err("Output unavailable or Timbryx already active".into());
    }
    let _route = Route(pactl(&[
        "load-module",
        "module-null-sink",
        "sink_name=timbryx",
        "sink_properties=device.description=Timbryx",
        "rate=48000",
        "channels=2",
    ])?);
    let args = [
        "--raw",
        "--format=float32le",
        "--channels=2",
        "--rate=48000",
        "--latency-msec=25",
        "--client-name=Timbryx",
        "--device",
    ];
    let mut out = Stream(
        Command::new("pacat")
            .args(args)
            .arg(device)
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?,
    );
    let mut input = Stream(
        Command::new("parec")
            .args(args)
            .arg("timbryx.monitor")
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?,
    );
    let mut engine = Engine::default();
    let mut buf = [0; 2048];
    let mut frames = [[0.; 2]; 256];
    loop {
        input
            .0
            .stdout
            .as_mut()
            .unwrap()
            .read_exact(&mut buf)
            .map_err(|e| e.to_string())?;
        loop {
            match rx.try_recv() {
                Ok(s) => engine.configure(s),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(_) => return Ok(()),
            }
        }
        for (x, b) in frames.iter_mut().flatten().zip(buf.chunks_exact(4)) {
            *x = f32::from_le_bytes(b.try_into().unwrap())
        }
        engine.process(&mut frames);
        let mut peak = 0f32;
        for (x, b) in frames.iter().flatten().zip(buf.chunks_exact_mut(4)) {
            peak = peak.max(x.abs());
            b.copy_from_slice(&x.to_le_bytes())
        }
        meter.fetch_max(peak.to_bits(), Ordering::Relaxed);
        out.0
            .stdin
            .as_mut()
            .unwrap()
            .write_all(&buf)
            .map_err(|e| e.to_string())?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn enumerate_missing_command_error() {
        assert!(pactl(&["invalid-timbryx-command"]).is_err())
    }
}
