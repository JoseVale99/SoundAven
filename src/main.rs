use iced::widget::column;
mod audio;
mod look;
mod service;
mod spectrum;
use iced::{Element, Length::Fill, Theme, widget::*};
use look::{Look, STYLES, action, soft};
use std::{
    sync::{Arc, atomic::Ordering, mpsc},
    thread,
    time::Duration,
};
use timbryx_dsp::{HZ, Settings};
type Worker = (
    mpsc::SyncSender<Settings>,
    thread::JoinHandle<Result<(), String>>,
);
#[derive(Default)]
struct App {
    s: Settings,
    devices: Vec<String>,
    device: Option<String>,
    worker: Option<Worker>,
    dirty: bool,
    meter: Arc<spectrum::Meter>,
    cursor: usize,
    bands: [f32; spectrum::BANDS],
    rms: f32,
    peak: f32,
    status: String,
    remembered: [u8; 5],
    look: Look,
    draft: Option<Look>,
}
#[derive(Debug, Clone)]
enum Msg {
    Set(Settings),
    Device(String),
    Refresh,
    Toggle,
    Save,
    Load,
    Tick,
    Lang,
    Open,
    Apply,
    Cancel,
    Style(usize),
    Color(usize, String),
}
fn path() -> std::path::PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(Into::into)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
        })
        .join("timbryx/profile-v1.json")
}
impl Drop for App {
    fn drop(&mut self) {
        self.stop()
    }
}
impl App {
    fn new() -> Self {
        let mut a = Self::default();
        a.look = Look::load();
        if std::env::args_os()
            .nth(1)
            .is_some_and(|v| v == "--settings")
        {
            a.update(Msg::Open)
        }
        a.update(Msg::Refresh);
        if path().exists() {
            a.update(Msg::Load)
        }
        a
    }
    fn stop(&mut self) {
        if let Some((tx, h)) = self.worker.take() {
            drop(tx);
            self.status = h
                .join()
                .unwrap_or_else(|_| Err("Audio thread failed".into()))
                .err()
                .unwrap_or_default();
            self.peak = 0.;
            self.meter = Default::default();
            self.cursor = 0;
            self.bands.fill(0.);
            self.rms = 0.;
        }
    }
    fn update(&mut self, m: Msg) {
        match m {
            Msg::Open => self.draft = Some(self.look.clone()),
            Msg::Cancel => self.draft = None,
            Msg::Apply => {
                if let Some(d) = &self.draft
                    && d.theme().is_some()
                {
                    match d.save() {
                        Ok(()) => {
                            self.look = d.clone();
                            self.draft = None;
                            self.status.clear()
                        }
                        Err(e) => self.status = e.to_string(),
                    }
                }
            }
            Msg::Lang => {
                if let Some(d) = &mut self.draft {
                    d.es = !d.es
                }
            }
            Msg::Style(i) => {
                if let Some(d) = &mut self.draft {
                    d.colors = STYLES[i].1.map(String::from)
                }
            }
            Msg::Color(i, v) => {
                if let Some(d) = &mut self.draft {
                    d.colors[i] = v.chars().take(7).collect()
                }
            }
            Msg::Tick => {
                if self.dirty
                    && let Some((tx, _)) = &self.worker
                {
                    self.dirty = tx.try_send(self.s).is_err()
                }
                self.peak = f32::from_bits(self.meter.peak.swap(0, Ordering::Relaxed));
                (self.bands, self.rms) = self.meter.read(&mut self.cursor);
                if self.worker.as_ref().is_some_and(|w| w.1.is_finished()) {
                    self.stop()
                }
            }
            Msg::Device(d) => self.device = Some(d),
            Msg::Refresh => match audio::devices() {
                Ok(d) => {
                    self.device = d.first().cloned();
                    self.devices = d;
                    self.status.clear()
                }
                Err(e) => self.status = e,
            },
            Msg::Toggle => {
                if self.worker.is_some() {
                    self.stop()
                } else if let Some(d) = self.device.clone() {
                    let (tx, rx) = mpsc::sync_channel(1);
                    let meter = self.meter.clone();
                    self.status.clear();
                    let _ = tx.send(self.s);
                    self.worker = Some((tx, thread::spawn(move || audio::run(&d, rx, meter))))
                }
            }
            Msg::Set(s) => {
                for (old, new) in self.remembered.iter_mut().zip(self.s.fx) {
                    if new != 0 {
                        *old = new
                    }
                }
                self.s = s;
                if let Some((tx, _)) = &self.worker {
                    self.dirty = tx.try_send(s).is_err();
                }
            }
            Msg::Save => {
                let p = path();
                let tmp = p.with_extension("tmp");
                self.status = std::fs::create_dir_all(p.parent().unwrap())
                    .and_then(|_| std::fs::write(&tmp, serde_json::to_vec(&self.s)?))
                    .and_then(|_| std::fs::rename(tmp, p))
                    .map(|_| "✓".into())
                    .unwrap_or_else(|e| e.to_string())
            }
            Msg::Load => match std::fs::read(path())
                .ok()
                .and_then(|v| serde_json::from_slice::<Settings>(&v).ok())
                .filter(Settings::valid)
            {
                Some(s) => self.update(Msg::Set(s)),
                None => self.status = "Invalid profile".into(),
            },
        }
    }
    fn view(&self) -> Element<'_, Msg> {
        let t = |en, es| {
            if self.draft.as_ref().unwrap_or(&self.look).es {
                es
            } else {
                en
            }
        };
        if let Some(d) = &self.draft {
            let mut choices = Row::new().spacing(10);
            for (i, (name, colors)) in STYLES.iter().enumerate() {
                let bg = look::hex(colors[0]).unwrap();
                let accent = look::hex(colors[2]).unwrap();
                let selected = d.colors == colors.map(String::from);
                choices = choices.push(
                    button(
                        column![
                            text("━━━━").color(accent),
                            text(*name).color(look::hex(colors[1]).unwrap())
                        ]
                        .spacing(14),
                    )
                    .padding(16)
                    .width(Fill)
                    .style(move |_, status| button::Style {
                        background: Some(bg.into()),
                        border: iced::Border {
                            radius: 12.into(),
                            width: if selected || status == button::Status::Hovered {
                                2.
                            } else {
                                0.
                            },
                            color: accent,
                        },
                        ..Default::default()
                    })
                    .on_press(Msg::Style(i)),
                )
            }
            let mut fields = Column::new().spacing(16);
            for (i, label) in [
                t("Background", "Fondo"),
                t("Text", "Texto"),
                t("Accent", "Acento"),
            ]
            .into_iter()
            .enumerate()
            {
                let color = look::hex(&d.colors[i]).unwrap_or(iced::Color::TRANSPARENT);
                fields = fields.push(
                    row![
                        text(label).width(130),
                        container(iced::widget::Space::new())
                            .width(32)
                            .height(32)
                            .style(move |_| container::Style {
                                background: Some(color.into()),
                                border: iced::Border::default().rounded(8),
                                ..Default::default()
                            }),
                        text_input("#RRGGBB", &d.colors[i])
                            .on_input(move |v| Msg::Color(i, v))
                            .padding(10)
                            .width(160)
                    ]
                    .align_y(iced::Center)
                    .spacing(16),
                )
            }
            let valid = d.theme().is_some();
            return scrollable(
                column![
                    row![
                        text(t("Appearance", "Apariencia")).size(30).width(Fill),
                        button(if d.es {
                            "Español / EN"
                        } else {
                            "English / ES"
                        })
                        .style(soft)
                        .padding([10, 16])
                        .on_press(Msg::Lang)
                    ]
                    .align_y(iced::Center),
                    text(t(
                        "Choose a theme or customize the colors below.",
                        "Elige un tema o personaliza los colores."
                    )),
                    choices,
                    container(
                        column![
                            text(t("Custom palette", "Paleta personalizada")).size(20),
                            fields,
                            text(if valid {
                                t("Live preview", "Vista previa en vivo")
                            } else {
                                t(
                                    "Check hex values and contrast",
                                    "Revisa el formato #RRGGBB y el contraste",
                                )
                            }),
                            progress_bar(0.0..=1.0, self.peak).girth(6)
                        ]
                        .spacing(20)
                    )
                    .width(Fill)
                    .padding(24)
                    .style(container::rounded_box),
                    text(&self.status),
                    row![
                        button(t("Reset", "Restablecer"))
                            .style(soft)
                            .padding([10, 16])
                            .on_press(Msg::Style(0)),
                        iced::widget::Space::new().width(Fill),
                        button(t("Cancel", "Cancelar"))
                            .style(soft)
                            .padding([10, 16])
                            .on_press(Msg::Cancel),
                        button(t("Save changes", "Guardar cambios"))
                            .style(action)
                            .padding([10, 16])
                            .on_press_maybe(valid.then_some(Msg::Apply))
                    ]
                    .spacing(10)
                ]
                .spacing(22)
                .padding(32),
            )
            .into();
        }
        let s = self.s;
        let active = self.worker.is_some();
        let device: Element<'_, Msg> = if active {
            text(t(
                "Select Timbryx as system output",
                "Selecciona Timbryx como salida del sistema",
            ))
            .into()
        } else {
            row![
                pick_list(self.devices.as_slice(), self.device.as_ref(), Msg::Device).width(Fill),
                button(t("Refresh", "Actualizar"))
                    .style(soft)
                    .on_press(Msg::Refresh)
            ]
            .spacing(8)
            .into()
        };
        let mut eq = Row::new().spacing(14);
        for (i, hz) in HZ.iter().enumerate() {
            let v = s.gain[i];
            eq = eq.push(
                column![
                    button(text(format!("{v:+}")).size(13))
                        .style(soft)
                        .on_press(Msg::Set({
                            let mut p = s;
                            p.gain[i] = 0;
                            p
                        })),
                    vertical_slider(-12..=12, v, move |x| {
                        let mut p = s;
                        p.gain[i] = x;
                        Msg::Set(p)
                    })
                    .height(138),
                    text(if *hz >= 1000 {
                        format!("{}k", hz / 1000)
                    } else {
                        hz.to_string()
                    })
                    .size(14)
                ]
                .spacing(9)
                .align_x(iced::Center)
                .width(Fill),
            )
        }
        let mut fx = Column::new()
            .push(text(t("Effects", "Efectos")).size(20))
            .spacing(7);
        for (i, name) in [
            t("Clarity", "Claridad"),
            t("Room", "Ambiente"),
            t("Width", "Amplitud"),
            t("Dynamics", "Dinámica"),
            t("Bass", "Graves"),
        ]
        .into_iter()
        .enumerate()
        {
            let hint = [
                t("Presence at 3.6 kHz", "Presencia en 3,6 kHz"),
                t("Cross-channel reflections", "Reflexiones entre canales"),
                t("Widen the stereo image", "Amplía la imagen estéreo"),
                t(
                    "Compress peaks and raise quiet passages",
                    "Comprime picos y eleva pasajes suaves",
                ),
                t("Boost around 85 Hz", "Refuerzo alrededor de 85 Hz"),
            ][i];
            let recalled = if self.remembered[i] > 0 {
                self.remembered[i]
            } else {
                25
            };
            fx = fx.push(
                row![
                    checkbox(s.fx[i] > 0).on_toggle(move |on| {
                        let mut p = s;
                        p.fx[i] = if on { recalled } else { 0 };
                        Msg::Set(p)
                    }),
                    tooltip(
                        text(name).width(86),
                        text(hint).size(14),
                        tooltip::Position::Top
                    )
                    .style(container::rounded_box),
                    slider(0..=100, s.fx[i], move |v| {
                        let mut p = s;
                        p.fx[i] = v;
                        Msg::Set(p)
                    }),
                    button(text(format!("{}%", s.fx[i])).size(13))
                        .width(52)
                        .style(soft)
                        .on_press(Msg::Set({
                            let mut p = s;
                            p.fx[i] = 0;
                            p
                        }))
                ]
                .align_y(iced::Center)
                .spacing(10),
            )
        }
        let mut graph = Row::new().spacing(5).height(58).align_y(iced::Bottom);
        for amp in self.bands {
            let height = (1. + amp.max(0.0001).log10() / 4.).clamp(0., 1.) * 56.;
            graph = graph.push(
                container(iced::widget::Space::new())
                    .width(Fill)
                    .height(height.max(1.))
                    .style(move |t: &Theme| container::Style {
                        background: Some(
                            if height > 1. {
                                t.palette().primary
                            } else {
                                t.extended_palette().background.strong.color
                            }
                            .into(),
                        ),
                        border: iced::Border::default().rounded(3),
                        ..Default::default()
                    }),
            )
        }
        let music = Settings {
            fx: [28, 8, 24, 18, 35],
            pre: -3,
            ..Default::default()
        };
        let voice = Settings {
            gain: [-6, -4, -2, 0, 0, 1, 3, 2, 0, 0],
            pre: -3,
            fx: [20, 0, 0, 28, 0],
            ..Default::default()
        };
        scrollable(
            column![
                row![
                    text("Timbryx").size(30).width(Fill),
                    button(t("Settings", "Configuración"))
                        .padding([10, 16])
                        .style(soft)
                        .on_press(Msg::Open),
                    button(if active {
                        t("Stop", "Detener")
                    } else {
                        t("Start", "Iniciar")
                    })
                    .style(action)
                    .padding([10, 22])
                    .on_press_maybe(self.device.as_ref().map(|_| Msg::Toggle))
                ]
                .spacing(12),
                device,
                active.then(|| row![
                    graph,
                    text(if self.rms > 0. {
                        format!("RMS · M\n{:.1} dBFS", 20. * self.rms.log10())
                    } else {
                        "RMS · M\n−∞ dBFS".to_string()
                    })
                    .width(100)
                    .size(14)
                ]
                .spacing(20)
                .align_y(iced::Center)),
                (!self.status.is_empty()).then(|| text(&self.status).size(14)),
                row![
                    button(t("Flat", "Plano"))
                        .style(soft)
                        .on_press(Msg::Set(Settings::default())),
                    button(t("Music", "Música"))
                        .style(soft)
                        .on_press(Msg::Set(music)),
                    button(t("Speech", "Voz"))
                        .style(soft)
                        .on_press(Msg::Set(voice)),
                    button(t("Save", "Guardar")).style(soft).on_press(Msg::Save),
                    button(t("Load", "Cargar")).style(soft).on_press(Msg::Load),
                    checkbox(s.bypass)
                        .label("Bypass")
                        .on_toggle(move |bypass| Msg::Set(Settings { bypass, ..s }))
                ]
                .spacing(12),
                container(
                    column![
                        row![
                            text(t("Equalizer", "Ecualizador")).size(20).width(Fill),
                            text(format!("Pre   {:+} dB", s.pre)),
                            slider(-12..=12, s.pre, move |pre| Msg::Set(Settings { pre, ..s }))
                                .width(170)
                        ]
                        .spacing(16),
                        eq
                    ]
                    .spacing(16)
                )
                .style(container::rounded_box)
                .padding(20),
                row![
                    container(fx)
                        .width(Fill)
                        .padding(20)
                        .style(container::rounded_box),
                    container(
                        column![
                            text(t("Parametric", "Paramétrico")).size(20),
                            text(format!("{} Hz", s.freq)),
                            slider(20..=20000, s.freq, move |freq| Msg::Set(Settings {
                                freq,
                                ..s
                            })),
                            text(format!("Q {:.1}", s.q as f32 / 10.)),
                            slider(2..=100, s.q, move |q| Msg::Set(Settings { q, ..s })),
                            text(format!("{:+} dB", s.peak)),
                            slider(-12..=12, s.peak, move |peak| Msg::Set(Settings {
                                peak,
                                ..s
                            }))
                        ]
                        .spacing(5)
                    )
                    .width(Fill)
                    .padding(20)
                    .style(container::rounded_box)
                ]
                .spacing(16),
                row![
                    text(t("Output", "Salida")).size(13),
                    progress_bar(0.0..=1.0, self.peak).girth(7).length(Fill),
                    text(if self.peak > 0. {
                        format!("{:.1} dBFS", 20. * self.peak.log10())
                    } else {
                        "−∞ dBFS".into()
                    })
                    .size(13)
                    .width(82)
                ]
                .align_y(iced::Center)
                .spacing(12)
            ]
            .padding(28)
            .spacing(16),
        )
        .into()
    }
}
fn main() -> iced::Result {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--service") => {
            if let Err(e) = service::serve(args.next()) {
                eprintln!("{e}");
                std::process::exit(1)
            }
            return Ok(());
        }
        Some("--devices") => {
            match audio::devices() {
                Ok(devices) => {
                    for d in devices {
                        println!("{d}")
                    }
                }
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1)
                }
            }
            return Ok(());
        }
        None | Some("--settings") => {}
        _ => {
            eprintln!("timbryx [--settings | --devices | --service [NODE]]");
            std::process::exit(2)
        }
    }
    iced::application(App::new, App::update, App::view)
        .title("Timbryx")
        .theme(|a: &App| {
            a.draft
                .as_ref()
                .and_then(Look::theme)
                .or_else(|| a.look.theme())
                .unwrap_or(Theme::TokyoNight)
        })
        .window_size((940., 820.))
        .subscription(|app: &App| {
            if app.worker.is_some() {
                iced::time::every(Duration::from_millis(60)).map(|_| Msg::Tick)
            } else {
                iced::Subscription::none()
            }
        })
        .run()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preferences_round_trip() {
        if std::env::var_os("TIMBRYX_TEST_CHILD").is_none() {
            let dir = std::env::temp_dir().join(format!("timbryx-test-{}", std::process::id()));
            std::fs::create_dir(&dir).unwrap();
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "tests::preferences_round_trip"])
                .env("TIMBRYX_TEST_CHILD", "1")
                .env("XDG_CONFIG_HOME", &dir)
                .status()
                .unwrap();
            std::fs::remove_dir_all(dir).unwrap();
            assert!(status.success());
            return;
        }
        let mut a = App::default();
        a.update(Msg::Open);
        a.update(Msg::Style(3));
        a.update(Msg::Color(2, "#1144A0".into()));
        a.update(Msg::Lang);
        a.update(Msg::Apply);
        assert!(a.draft.is_none());
        assert_eq!(Look::load(), a.look);
        a.update(Msg::Open);
        a.update(Msg::Style(2));
        a.update(Msg::Cancel);
        assert_eq!(Look::load(), a.look);
    }
}
