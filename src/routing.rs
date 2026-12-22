// Only the interactive mixer adopts playback. The service and probes leave
// the desktop policy alone. Never change the user's default output.
use serde_json::Value;
use std::{collections::HashSet, process::Command, sync::mpsc, time::Duration};

pub enum Event {
    Output(Option<String>),
    Devices(Vec<crate::audio::OutputDevice>),
    Manual,
}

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

fn query(args: &[&str]) -> Option<String> {
    let output = Command::new("pactl").args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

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
    // Respect streams the user has moved back out of Timbryx.
    let mut present = HashSet::new();
    for stream in &streams {
        if let Some(index) = stream["index"].as_u64() {
            present.insert(index);
        }
        if let Some(index) = eligible(stream, source)
            && !seen.contains(&index)
        {
            query(&["move-sink-input", &index.to_string(), &target.to_string()])?;
        }
    }
    *seen = present;
    Some(())
}

// Registry events may arrive before pipewire-pulse publishes a stream.
// Coalesce bursts and do all subprocess work outside both audio callbacks.
pub fn start(events: mpsc::Sender<Event>) -> mpsc::Sender<Option<String>> {
    let (tx, rx) = mpsc::channel::<Option<String>>();
    std::thread::spawn(move || {
        let mut seen = HashSet::new();
        let mut previous = None;
        while let Ok(mut device) = rx.recv() {
            std::thread::sleep(Duration::from_millis(220));
            loop {
                match rx.try_recv() {
                    Ok(newest) => device = newest,
                    Err(mpsc::TryRecvError::Disconnected) => return,
                    Err(mpsc::TryRecvError::Empty) => break,
                }
            }
            if previous != device {
                seen.clear();
                previous = device.clone();
            }
            if let Some(device) = device
                && connect(&device, &mut seen).is_none()
                && events.send(Event::Manual).is_err()
            {
                break;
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
