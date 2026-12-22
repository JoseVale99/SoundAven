// Only the interactive mixer adopts playback. The service and probes leave
// the desktop policy alone. Never change the user's default output.
#[cfg(any(target_os = "linux", test))]
use serde_json::Value;
#[cfg(target_os = "linux")]
use std::{
    collections::HashSet,
    process::Command,
    sync::mpsc,
    time::{Duration, Instant},
};

pub enum Event {
    Output(Option<String>),
    Devices(Vec<crate::audio::OutputDevice>),
    #[cfg(target_os = "linux")]
    Manual,
    #[cfg(target_os = "windows")]
    WindowsSource(String),
}

#[cfg(any(target_os = "linux", test))]
fn eligible(stream: &Value, source: u64) -> Option<u64> {
    let props = &stream["properties"];
    let name = props["node.name"].as_str().unwrap_or_default();
    let app = props["application.name"].as_str()?;
    let role = props["media.role"].as_str().unwrap_or_default();
    if stream["sink"].as_u64()? != source
        || name.starts_with("timbryx")
        || app.eq_ignore_ascii_case("timbryx")
        || app.eq_ignore_ascii_case("soundvell")
        || app.eq_ignore_ascii_case("soundaven")
        || !matches!(
            role,
            "" | "music" | "Music" | "movie" | "Movie" | "video" | "game" | "Game"
        )
    {
        return None;
    }
    stream["index"].as_u64()
}

#[cfg(target_os = "linux")]
fn query(args: &[&str]) -> Option<String> {
    let output = Command::new("pactl").args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(target_os = "linux")]
fn connect(device: &str, seen: &mut HashSet<u64>) -> Option<()> {
    let sinks = query(&["list", "short", "sinks"])?;
    let id = |key: &str| {
        sinks.lines().find_map(|row| {
            let mut fields = row.split_whitespace();
            let index = fields.next()?.parse::<u64>().ok()?;
            (fields.next()? == key).then_some(index)
        })
    };
    let source = id(device)?;
    let target = id("timbryx")?;
    if target == source {
        return None;
    }
    let streams: Vec<Value> =
        serde_json::from_str(&query(&["-f", "json", "list", "sink-inputs"])?).ok()?;
    let present: HashSet<_> = streams.iter().filter_map(|s| s["index"].as_u64()).collect();
    seen.retain(|index| present.contains(index));
    let mut complete = true;
    for stream in &streams {
        if let Some(index) = eligible(stream, target) {
            // Already routed. Respect an intentional later move once the
            // initial WirePlumber reconciliation has finished.
            seen.insert(index);
        } else if let Some(index) = eligible(stream, source)
            && !seen.contains(&index)
        {
            if query(&["move-sink-input", &index.to_string(), &target.to_string()]).is_some() {
                seen.insert(index);
            } else {
                // The stream can appear in the registry before Pulse has
                // finished publishing it. Failed moves must remain retryable.
                complete = false;
            }
        }
    }
    complete.then_some(())
}

// PipeWire may announce its virtual sink before Pulse and WirePlumber have
// finished restoring existing playback streams. Reconcile for a short,
// bounded startup window; then respect intentional manual moves. New
// player events get a small retry burst too. No continuous polling.
#[cfg(target_os = "linux")]
pub fn start(events: mpsc::Sender<Event>) -> mpsc::Sender<Option<String>> {
    let (tx, rx) = mpsc::channel::<Option<String>>();
    std::thread::spawn(move || {
        let mut seen = HashSet::new();
        let mut previous = None;
        let mut startup_until = Instant::now();
        let mut pending = None;
        loop {
            let mut device = match pending.take().or_else(|| rx.recv().ok()) {
                Some(device) => device,
                None => return,
            };
            // Coalesce a burst, and stop immediately if the audio engine
            // is disabled before we can act.
            loop {
                match rx.recv_timeout(Duration::from_millis(150)) {
                    Ok(newest) => device = newest,
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    Err(mpsc::RecvTimeoutError::Timeout) => break,
                }
            }
            if previous != device {
                seen.clear();
                startup_until = Instant::now() + Duration::from_secs(2);
                previous = device.clone();
            }
            let Some(device) = device else { continue };
            let mut success = false;
            for (attempt, wait) in [250, 350, 500, 650, 0].into_iter().enumerate() {
                if Instant::now() < startup_until {
                    // Initial fallback/migration may move the same stream
                    // back to the physical sink even after a successful move.
                    seen.clear();
                }
                success = connect(&device, &mut seen).is_some();
                if wait == 0 || (attempt >= 1 && Instant::now() >= startup_until && success) {
                    break;
                }
                match rx.recv_timeout(Duration::from_millis(wait)) {
                    Ok(next) => {
                        pending = Some(next);
                        break;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
            }
            if pending.is_none() && !success && events.send(Event::Manual).is_err() {
                return;
            }
        }
    });
    tx
}

#[test]
fn only_moves_players_on_selected_device() {
    let mut stream = serde_json::json!({"sink":58,"index":2538,"properties":{"node.name":"Limusic","application.name":"Limusic"}});
    assert_eq!(eligible(&stream, 58), Some(2538));
    assert_eq!(eligible(&stream, 56), None);
    stream["properties"]["media.role"] = "phone".into();
    assert_eq!(eligible(&stream, 58), None);
    stream["properties"]["media.role"] = "music".into();
    stream["properties"]["node.name"] = "timbryx.output".into();
    assert_eq!(eligible(&stream, 58), None);
}
