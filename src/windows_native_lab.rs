//! Isolated native-driver verification only; never run on a regular desktop.
use super::*;
use wasapi::AudioCaptureClient;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;

struct Tap {
    audio: AudioClient,
    reader: AudioCaptureClient,
    _event: wasapi::Handle,
    raw: Vec<u8>,
}
impl Tap {
    fn open(en: &DeviceEnumerator, id: &str) -> Self {
        let audio = client(&en.get_device(id).unwrap(), Direction::Capture).unwrap();
        let event = audio.set_get_eventhandle().unwrap();
        let reader = audio.get_audiocaptureclient().unwrap();
        let raw = vec![0; audio.get_buffer_size().unwrap() as usize * FRAME_BYTES];
        audio.start_stream().unwrap();
        Self {
            audio,
            reader,
            _event: event,
            raw,
        }
    }
    fn drain(&mut self, frames: &mut Vec<[f32; 2]>, record: bool) {
        while self.reader.get_next_packet_size().unwrap().unwrap_or(0) > 0 {
            let (n, info) = self.reader.read_from_device(&mut self.raw).unwrap();
            if n == 0 {
                break;
            }
            if record {
                for b in self.raw[..n as usize * FRAME_BYTES].as_chunks::<8>().0 {
                    let sample = if info.flags.silent {
                        [0.0; 2]
                    } else {
                        [
                            f32::from_le_bytes(b[..4].try_into().unwrap()),
                            f32::from_le_bytes(b[4..].try_into().unwrap()),
                        ]
                    };
                    frames.push(sample);
                }
            }
        }
    }
}
impl Drop for Tap {
    fn drop(&mut self) {
        let _ = self.audio.stop_stream();
    }
}
struct Tone {
    audio: AudioClient,
    render: AudioRenderClient,
    _event: wasapi::Handle,
    bytes: Vec<u8>,
    phase: f64,
    hz: f64,
    channel: usize,
}
impl Tone {
    fn open(en: &DeviceEnumerator, id: &str, hz: f64, channel: usize) -> Self {
        let mut audio = en.get_device(id).unwrap().get_iaudioclient().unwrap();
        let guid = windows::core::GUID::from_u128(
            0xA83B54CE123440009000000000000001u128 + channel as u128,
        );
        audio
            .initialize_client(
                &format(),
                Direction::Render,
                StreamMode::EventsShared {
                    autoconvert: true,
                    buffer_duration_hns: 200_000,
                },
                Some(guid),
            )
            .unwrap();
        let event = audio.set_get_eventhandle().unwrap();
        let render = audio.get_audiorenderclient().unwrap();
        let bytes = vec![0; audio.get_buffer_size().unwrap() as usize * FRAME_BYTES];
        render.write_to_device(&bytes, None).unwrap();
        audio.start_stream().unwrap();
        Self {
            audio,
            render,
            _event: event,
            bytes,
            phase: 0.,
            hz,
            channel,
        }
    }
    fn feed(&mut self) {
        let n = self.audio.get_available_space_in_frames().unwrap() as usize;
        if n == 0 {
            return;
        }
        for b in self.bytes[..n * 8].as_chunks_mut::<8>().0 {
            b.fill(0);
            let x = (self.phase.sin() * 0.025) as f32;
            self.phase = (self.phase + std::f64::consts::TAU * self.hz / RATE as f64)
                % std::f64::consts::TAU;
            b[self.channel * 4..self.channel * 4 + 4].copy_from_slice(&x.to_le_bytes());
        }
        self.render
            .write_to_device(&self.bytes[..n * 8], None)
            .unwrap();
    }
}
impl Drop for Tone {
    fn drop(&mut self) {
        let _ = self.audio.stop_stream();
    }
}
/// Hann-windowed two-bin stereo measurement. No recordings leave the test.
fn amplitudes(samples: &[[f32; 2]]) -> [[f64; 2]; 2] {
    if samples.len() < 4800 {
        return [[0.; 2]; 2];
    }
    let mut amps = [[0.; 2]; 2];
    let mut count = 0;
    for block in samples.as_chunks::<4800>().0 {
        for (bin, hz) in [523., 997.].into_iter().enumerate() {
            let mut sums = [[0.; 2]; 2];
            let mut weight = 0.;
            for (i, sample) in block.iter().enumerate() {
                let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / 4799.).cos();
                let (sin, cos) = (std::f64::consts::TAU * i as f64 * hz / RATE as f64).sin_cos();
                weight += w;
                for ch in 0..2 {
                    let x = sample[ch] as f64 * w;
                    sums[ch][0] += x * sin;
                    sums[ch][1] += x * cos;
                }
            }
            for ch in 0..2 {
                amps[ch][bin] += 2. * sums[ch][0].hypot(sums[ch][1]) / weight;
            }
        }
        count += 1;
    }
    for row in &mut amps {
        for a in row {
            *a /= count as f64;
        }
    }
    amps
}
struct VolumeGuard {
    dev: IAudioEndpointVolume,
    original: (f32, f32, bool),
}
impl VolumeGuard {
    fn new(id: &str) -> Self {
        let dev = windows_volume::endpoint(id).unwrap();
        let original = windows_volume::level(&dev).unwrap();
        Self { dev, original }
    }
    fn gain(&self, db: f32, mute: bool) -> f32 {
        unsafe {
            self.dev.SetMasterVolumeLevel(db, std::ptr::null()).unwrap();
            self.dev.SetMute(mute, std::ptr::null()).unwrap();
        }
        let (scalar, db, mute) = windows_volume::level(&self.dev).unwrap();
        windows_volume::endpoint_gain(scalar, db, mute)
    }
}
impl Drop for VolumeGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = self
                .dev
                .SetMasterVolumeLevel(self.original.1, std::ptr::null());
            let _ = self.dev.SetMute(self.original.2, std::ptr::null());
        }
    }
}
fn sample_stage(
    a: &mut Option<Tone>,
    b: &mut Option<Tone>,
    source: &mut Tap,
    output: &mut Tap,
) -> ([[f64; 2]; 2], [[f64; 2]; 2]) {
    let start = Instant::now();
    let mut src = Vec::new();
    let mut dst = Vec::new();
    while start.elapsed() < Duration::from_millis(2300) {
        if let Some(p) = a {
            p.feed();
        }
        if let Some(p) = b {
            p.feed();
        }
        let record = start.elapsed() > Duration::from_millis(800);
        source.drain(&mut src, record);
        output.drain(&mut dst, record);
        thread::sleep(Duration::from_millis(3));
    }
    (amplitudes(&src), amplitudes(&dst))
}
fn expect_channels(label: &str, signal: [[f64; 2]; 2], left: bool, right: bool) {
    eprintln!("{label}: {signal:?}");
    for (i, on) in [left, right].into_iter().enumerate() {
        if on {
            assert!(
                signal[i][i] > 0.005,
                "Missing intended tone {label} channel {i}"
            );
        } else {
            assert!(signal[i][i] < 0.002, "Unexpected tone {label} channel {i}");
        }
        assert!(
            signal[i][1 - i] < 0.003,
            "Cross-channel/mismatched frequency {label}"
        );
    }
}
fn idle(en: &DeviceEnumerator, id: &str) {
    let manager = en
        .get_device(id)
        .unwrap()
        .get_iaudiosessionmanager()
        .unwrap();
    let sessions = manager.get_audiosessionenumerator().unwrap();
    for i in 0..sessions.get_count().unwrap() {
        assert_ne!(
            sessions.get_session(i).unwrap().get_state().unwrap(),
            wasapi::SessionState::Active,
            "Lab endpoint already active"
        );
    }
}
#[test]
#[ignore = "Native test driver only on isolated SOUNDAVEN-LAB VM; changes lab endpoint volume, then restores it"]
fn native_endpoint_carries_two_independent_streams() {
    assert_eq!(
        std::env::var("COMPUTERNAME")
            .unwrap_or_default()
            .to_ascii_uppercase(),
        "SOUNDAVEN-LAB"
    );
    assert_eq!(std::env::var("SOUNDAVEN_NATIVE_LAB").as_deref(), Ok("1"));
    let _com = Com::open().unwrap();
    let en = DeviceEnumerator::new().unwrap();
    let compat = std::env::var("SOUNDAVEN_LAB_VBCABLE").as_deref() == Ok("1");
    let own = if compat {
        assert!(
            std::env::var_os("SOUNDAVEN_WINDOWS_SOURCE").is_none(),
            "Verify automatic detection without an override"
        );
        let chosen = select_source(endpoints(&en).unwrap(), None).unwrap();
        assert!(windows_devices::is_vbcable_endpoint(&chosen.id));
        assert!(chosen.vbcable && !chosen.own);
        eprintln!("Verifying unchanged VB-CABLE compatibility route, not the native driver");
        chosen
    } else {
        assert!(
            std::env::var_os("SOUNDAVEN_WINDOWS_SOURCE").is_none(),
            "Never substitute another virtual driver in native test"
        );
        let chosen = select_source(endpoints(&en).unwrap(), None).unwrap();
        assert!(chosen.own);
        chosen
    };
    let output = outputs(&en)
        .unwrap()
        .into_iter()
        .next()
        .expect("Physical lab output");
    assert_ne!(own.id, output.id);
    idle(&en, &own.id);
    idle(&en, &output.id);
    let source_volume = VolumeGuard::new(&own.id);
    let physical_volume = VolumeGuard::new(&output.id);
    source_volume.gain(0., false);
    physical_volume.gain(0., false);
    let mut source_tap = Tap::open(&en, &own.id);
    let mut output_tap = Tap::open(&en, &output.id);
    let (tx, rx) = super::super::controls(timbryx_dsp::Settings::default());
    let meter = Arc::new(Meter::default());
    let output_key = output.key.clone();
    let worker = thread::spawn(move || run(&output_key, rx, meter, None));
    let (mut a, mut b) = (None, None);
    let (s, o) = sample_stage(&mut a, &mut b, &mut source_tap, &mut output_tap);
    expect_channels("silence source", s, false, false);
    expect_channels("silence output", o, false, false);
    a = Some(Tone::open(&en, &own.id, 523., 0));
    let (s, o) = sample_stage(&mut a, &mut b, &mut source_tap, &mut output_tap);
    expect_channels("A source", s, true, false);
    expect_channels("A output", o, true, false);
    b = Some(Tone::open(&en, &own.id, 997., 1));
    let (s, baseline) = sample_stage(&mut a, &mut b, &mut source_tap, &mut output_tap);
    expect_channels("A+B source", s, true, true);
    expect_channels("A+B output", baseline, true, true);
    let gain = source_volume.gain(-6., false);
    let (_s, attenuated) = sample_stage(&mut a, &mut b, &mut source_tap, &mut output_tap);
    for i in 0..2 {
        let expected = baseline[i][i] * f64::from(gain);
        assert!(
            (attenuated[i][i] - expected).abs() < expected * 0.25 + 0.001,
            "Master gain must apply once, measured {} expected {}",
            attenuated[i][i],
            expected
        );
    }
    source_volume.gain(0., true);
    let (_, muted) = sample_stage(&mut a, &mut b, &mut source_tap, &mut output_tap);
    expect_channels("muted output", muted, false, false);
    source_volume.gain(0., false);
    tx.set(timbryx_dsp::Settings {
        pre: -12,
        ..Default::default()
    });
    let (wet_source, wet) = sample_stage(&mut a, &mut b, &mut source_tap, &mut output_tap);
    eprintln!("DSP -12 dB: source {wet_source:?}, output {wet:?}, baseline {baseline:?}");
    for i in 0..2 {
        assert!(
            (wet[i][i] - baseline[i][i] * 0.2512).abs() < 0.003,
            "DSP gain failed: measured {} expected {}",
            wet[i][i],
            baseline[i][i] * 0.2512
        );
    }
    tx.set(timbryx_dsp::Settings {
        pre: -12,
        bypass: true,
        ..Default::default()
    });
    let (dry_source, dry) = sample_stage(&mut a, &mut b, &mut source_tap, &mut output_tap);
    eprintln!("Bypass: source {dry_source:?}, output {dry:?}");
    for i in 0..2 {
        assert!((dry[i][i] - baseline[i][i]).abs() < 0.006, "Bypass failed");
    }
    tx.set(timbryx_dsp::Settings {
        pre: -12,
        ..Default::default()
    });
    let (_, wet_again) = sample_stage(&mut a, &mut b, &mut source_tap, &mut output_tap);
    for i in 0..2 {
        assert!(
            (wet_again[i][i] - wet[i][i]).abs() < 0.003,
            "Re-enabled DSP failed"
        );
    }
    tx.set(timbryx_dsp::Settings::default());
    drop(a.take());
    let (s, o) = sample_stage(&mut a, &mut b, &mut source_tap, &mut output_tap);
    expect_channels("B source", s, false, true);
    expect_channels("B output", o, false, true);
    drop(b.take());
    let (s, o) = sample_stage(&mut a, &mut b, &mut source_tap, &mut output_tap);
    expect_channels("end source", s, false, false);
    expect_channels("end output", o, false, false);
    drop(tx);
    worker.join().unwrap().unwrap();
    eprintln!(
        "Independent source and output taps, volume/mute/bypass passed; restored initial endpoint levels."
    );
}
#[test]
fn frequency_measurement_distinguishes_stereo_signals() {
    let frames: Vec<_> = (0..48000)
        .map(|i| {
            [
                (std::f64::consts::TAU * 523. * i as f64 / 48000.).sin() as f32 * 0.025,
                (std::f64::consts::TAU * 997. * i as f64 / 48000.).sin() as f32 * 0.025,
            ]
        })
        .collect();
    let a = amplitudes(&frames);
    assert!((a[0][0] - 0.025).abs() < 0.0001 && (a[1][1] - 0.025).abs() < 0.0001);
    assert!(a[0][1] < 0.0001 && a[1][0] < 0.0001);
}
