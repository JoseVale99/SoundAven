//! Opt-in headless exercise using the actual view, Iced event pipeline and
//! Tiny Skia rasterizer. It never starts the audio backend or uses real presets.
//! Run with an isolated XDG_CONFIG_HOME and --ignored --nocapture.
use super::*;
use iced::{Font, Pixels, Point, Size, mouse};
use iced_core::{clipboard, renderer};
use iced_runtime::{UserInterface, user_interface::Cache};

fn memory() -> (u64, u64) {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let read = |name: &str| {
        status
            .lines()
            .find_map(|line| line.strip_prefix(name))
            .and_then(|s| s.split_whitespace().next())
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    };
    (read("VmRSS:"), read("VmHWM:"))
}

#[test]
#[ignore = "opt-in full raster performance exercise; use isolated config"]
fn full_ui_performance() {
    assert!(
        std::env::var_os("SOUNDAVEN_PERF_ISOLATED").is_some(),
        "Run using an isolated temporary configuration"
    );
    let mut app = App::default();
    app.window = Some(window::Id::unique());
    app.height = 700.;
    app.bank = profiles::factory();
    for i in 0..32 {
        let mut s = Settings::default();
        s.gain[0] = (i % 24) as i16 - 12;
        app.bank.insert(format!("Lab Profile {i:02}"), s);
    }
    let id = app.window.unwrap();
    let size = Size::new(1000., 700.);
    let mut renderer = iced::Renderer::new(Font::DEFAULT, Pixels(16.));
    let mut cache = Cache::new();
    for scenario in [
        "spectrum",
        "drag-31",
        "gallery-scroll",
        "theme-switch",
        "profile-search",
        "navigation",
    ] {
        if scenario == "gallery-scroll" {
            app.update(Msg::Open);
        }
        if scenario == "drag-31" {
            app.update(Msg::Bands(31));
        }
        if scenario == "profile-search" {
            app.update(Msg::Cancel);
            app.update(Msg::OpenProfilePicker);
        }
        if scenario == "navigation" {
            app.update(Msg::CloseProfilePicker);
            app.update(Msg::Open);
        }
        let mut times = Vec::new();
        let mut captured = 0;
        let mut scroll_captured = 0;
        let start_mem = memory().0;
        let mut peak_rss = start_mem;
        for i in 0..48 {
            let start = Instant::now();
            let mut events = Vec::new();
            let cursor = mouse::Cursor::Available(Point::new(710., 410.));
            match scenario {
                "spectrum" | "drag-31" => {
                    app.bands =
                        std::array::from_fn(|k| 0.002 + ((k * 13 + i * 7) % 101) as f32 / 140.);
                    if scenario == "drag-31" {
                        let previous = i.saturating_sub(1) % 31;
                        app.update(Msg::BandStroke(
                            31,
                            Some((previous, (previous % 25) as i16 - 12)),
                            (i % 31, (i % 25) as i16 - 12),
                        ));
                    }
                }
                "gallery-scroll" => {
                    events.push(iced::Event::Mouse(mouse::Event::WheelScrolled {
                        delta: mouse::ScrollDelta::Pixels {
                            x: 0.,
                            y: if (i / 12) % 2 == 0 { -56. } else { 56. },
                        },
                    }));
                }
                "theme-switch" => app.update(Msg::Style(i % STYLES.len())),
                "profile-search" => {
                    app.update(Msg::ProfileSearch(format!("Lab Profile {:02}", i % 32)))
                }
                "navigation" => app.update(Msg::SettingsSection(if i % 2 == 0 {
                    settings_ui::Section::General
                } else {
                    settings_ui::Section::Themes
                })),
                _ => unreachable!(),
            }
            let mut ui = UserInterface::build(app.view(id), size, cache, &mut renderer);
            let mut messages = Vec::new();
            let (_, statuses) = ui.update(
                &events,
                cursor,
                &mut renderer,
                &mut clipboard::Null,
                &mut messages,
            );
            scroll_captured += statuses
                .iter()
                .filter(|s| **s == iced::event::Status::Captured)
                .count();
            captured += messages.len();
            ui.draw(
                &mut renderer,
                app.theme(),
                &renderer::Style {
                    text_color: app.palette().text,
                },
                cursor,
            );
            let frame = renderer::Headless::screenshot(
                &mut renderer,
                Size::new(1000, 700),
                1.,
                app.palette().background,
            );
            std::hint::black_box(&frame);
            drop(frame);
            cache = ui.into_cache();
            times.push(start.elapsed().as_secs_f64() * 1000.);
            peak_rss = peak_rss.max(memory().0);
        }
        times.sort_by(f64::total_cmp);
        let (rss, hwm) = memory();
        println!(
            "{scenario:16} p50={:.2}ms p95={:.2}ms max={:.2}ms RSS={:.2}->{:.2}MiB peak_sample={:.2}MiB HWM={:.2}MiB captured_scroll={scroll_captured} messages={captured}",
            times[24],
            times[45],
            times[47],
            start_mem as f64 / 1024.,
            rss as f64 / 1024.,
            peak_rss as f64 / 1024.,
            hwm as f64 / 1024.
        );
        if scenario == "gallery-scroll" {
            assert!(scroll_captured > 0, "wheel inputs did not reach gallery");
        }
    }
}

/// Render the actual desktop widgets with synthetic levels and a fictitious
/// profile. No OS audio, media sessions, preferences, or personal profiles.
#[test]
#[ignore = "opt-in documentation screenshot generator"]
fn render_documentation_previews() {
    let out = std::path::PathBuf::from(
        std::env::var_os("SOUNDAVEN_DOC_IMAGES").expect("set output directory"),
    );
    std::fs::create_dir_all(&out).unwrap();
    let mut app = App::default();
    app.window = Some(window::Id::unique());
    app.height = 760.;
    app.look.es = false;
    app.device = Some("demo-output".into());
    app.routed = app.device.clone();
    app.routed_devices
        .push(audio::OutputDevice::documentation_fixture(
            "demo-output",
            "Built-in Audio Analog Stereo",
        ));
    app.bank = profiles::factory();
    let (tx, _rx) = audio::controls(app.s);
    app.worker = Some((tx, thread::spawn(|| Ok(()))));
    app.bands = std::array::from_fn(|i| {
        0.005 + (0.28 + 0.21 * (i as f32 * 0.68).cos()).max(0.) * (1. - i as f32 / 30.)
    });
    app.levels.observe(Instant::now(), 0.62, Some(0.18));
    let mut renderer = iced::Renderer::new(Font::DEFAULT, Pixels(16.));
    let size = Size::new(1120., 760.);
    let id = app.window.unwrap();
    for (name, n) in [
        ("mode10", 10),
        ("mode15", 15),
        ("mixer", 31),
        ("appearance", 31),
    ] {
        app.s.gain = app.s.gain.resized(n);
        for (i, gain) in app.s.gain.iter_mut().enumerate() {
            *gain = if i < n / 4 {
                5 - (i * 3 / n.max(1)) as i16
            } else {
                (((i as f32 / n as f32) * 6.0).cos() * 3.).round() as i16 + 1
            };
        }
        app.s.pre = -5;
        app.s.fx = [18, 20, 28, 30, 25];
        app.s.freq = 1000;
        app.name = "Studio demo".into();
        app.bank.insert(app.name.clone(), app.s);
        app.selected = Some(app.name.clone());
        app.saved_s = app.s;
        app.session_s = app.s;
        if name == "appearance" {
            app.update(Msg::Open);
        }
        let mut ui = UserInterface::build(app.view(id), size, Cache::new(), &mut renderer);
        let _ = ui.update(
            &[iced::Event::Window(window::Event::RedrawRequested(
                Instant::now(),
            ))],
            mouse::Cursor::Unavailable,
            &mut renderer,
            &mut clipboard::Null,
            &mut Vec::new(),
        );
        ui.draw(
            &mut renderer,
            app.theme(),
            &renderer::Style {
                text_color: app.palette().text,
            },
            mouse::Cursor::Unavailable,
        );
        let bytes = renderer::Headless::screenshot(
            &mut renderer,
            Size::new(1120, 760),
            1.,
            app.palette().background,
        );
        std::fs::write(out.join(format!("{name}.rgba")), bytes).unwrap();
    }
}
