use timbryx_dsp::*;
fn main() {
    let mut e = Engine::default();
    e.configure(Settings {
        fx: [50; 5],
        gain: Gains::Ten([2; 10]),
        peak: -3,
        ..Default::default()
    });
    let start = std::time::Instant::now();
    for _ in 0..11250 {
        let mut buf = std::hint::black_box([[0.1, -0.05]; 256]);
        e.process(&mut buf);
        std::hint::black_box(buf);
    }
    println!("60 s stereo in {:?}", start.elapsed());
}
