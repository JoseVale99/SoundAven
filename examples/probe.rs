#[path = "../src/audio.rs"]
mod audio;
fn main() {
    assert!(audio::devices().unwrap().iter().any(|d| d == "measurement"));
    let (tx, rx) = std::sync::mpsc::channel();
    tx.send(timbryx_dsp::Settings {
        peak: 6,
        ..Default::default()
    })
    .unwrap();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(5));
        drop(tx)
    });
    audio::run("measurement", rx, Default::default()).unwrap()
}
