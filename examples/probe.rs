#[path = "../src/audio.rs"]
mod audio;
#[path = "../src/routing.rs"]
#[allow(dead_code)]
mod routing;
#[path = "../src/spectrum.rs"]
mod spectrum;
fn main() {
    assert!(audio::devices().unwrap().iter().any(|d| d == "measurement"));
    let (tx, rx) = audio::controls(timbryx_dsp::Settings::default());
    tx.set_output(None);
    tx.set(timbryx_dsp::Settings {
        peak: 6,
        ..Default::default()
    });
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(5));
        drop(tx)
    });
    let meter = std::sync::Arc::new(spectrum::Meter::default());
    audio::run("measurement", rx, meter.clone(), None).unwrap();
    let _ = meter.read(&mut 0);
    println!("Peak limiting observed: {}", meter.take_limit());
}
