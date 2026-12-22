#[cfg(target_os = "linux")]
#[path = "../src/audio.rs"]
mod audio;
#[cfg(target_os = "linux")]
#[path = "../src/routing.rs"]
#[allow(dead_code)]
mod routing;
#[cfg(target_os = "linux")]
#[path = "../src/spectrum.rs"]
// This headless probe uses the meter, not the GUI display ballistics.
#[allow(dead_code)]
mod spectrum;
#[cfg(target_os = "linux")]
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

#[cfg(not(target_os = "linux"))]
fn main() {
    println!("The probe uses the isolated Linux PipeWire test graph.");
}
