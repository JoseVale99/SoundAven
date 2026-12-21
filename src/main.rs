use iced::widget::column;
mod audio;
use iced::{Element, Length::Fill, Theme, widget::*};
use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};
use timbryx_dsp::{HZ, Settings};
type Worker = (
    mpsc::Sender<Settings>,
    thread::JoinHandle<Result<(), String>>,
);
#[derive(Default)]
struct App {
    s: Settings,
    devices: Vec<String>,
    device: Option<String>,
    worker: Option<Worker>,
    meter: Arc<AtomicU32>,
    peak: f32,
    status: String,
    es: bool,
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
        a.es = std::env::var("LANG").unwrap_or_default().starts_with("es");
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
        }
    }
    fn update(&mut self, m: Msg) {
        match m {
            Msg::Lang => self.es = !self.es,
            Msg::Tick => {
                self.peak = f32::from_bits(self.meter.swap(0, Ordering::Relaxed));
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
                    let (tx, rx) = mpsc::channel();
                    let meter = self.meter.clone();
                    self.status.clear();
                    let _ = tx.send(self.s);
                    self.worker = Some((tx, thread::spawn(move || audio::run(&d, rx, meter))))
                }
            }
            Msg::Set(s) => {
                self.s = s;
                if let Some((tx, _)) = &self.worker {
                    let _ = tx.send(s);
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
        let t = |en, es| if self.es { es } else { en };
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
                button("↻").on_press(Msg::Refresh)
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
                        .style(button::secondary)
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
                    .height(164),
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
        let mut fx = Column::new().spacing(10);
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
            fx = fx.push(
                row![
                    text(name).width(100),
                    slider(0..=100, s.fx[i], move |v| {
                        let mut p = s;
                        p.fx[i] = v;
                        Msg::Set(p)
                    }),
                    text(s.fx[i]).width(36)
                ]
                .spacing(10),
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
                    text("Timbryx").size(32).width(Fill),
                    button("EN / ES")
                        .style(button::secondary)
                        .on_press(Msg::Lang),
                    button(if active {
                        t("Stop", "Detener")
                    } else {
                        t("Start", "Iniciar")
                    })
                    .on_press_maybe(self.device.as_ref().map(|_| Msg::Toggle))
                ]
                .spacing(12),
                device,
                text(&self.status).size(14),
                row![
                    button(t("Flat", "Plano")).on_press(Msg::Set(Settings::default())),
                    button(t("Music", "Música")).on_press(Msg::Set(music)),
                    button(t("Speech", "Voz")).on_press(Msg::Set(voice)),
                    button(t("Save", "Guardar")).on_press(Msg::Save),
                    button(t("Load", "Cargar")).on_press(Msg::Load),
                    checkbox(s.bypass)
                        .label("Bypass")
                        .on_toggle(move |bypass| Msg::Set(Settings { bypass, ..s }))
                ]
                .spacing(12),
                container(
                    column![
                        row![
                            text("EQ   /   Hz").width(Fill),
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
                    fx,
                    column![
                        text(t("Parametric", "Paramétrico")),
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
                ]
                .spacing(40),
                progress_bar(0.0..=1.0, self.peak).length(Fill)
            ]
            .padding(28)
            .spacing(16),
        )
        .into()
    }
}
fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title("Timbryx")
        .theme(|_: &App| Theme::TokyoNight)
        .window_size((890., 730.))
        .subscription(|_| iced::time::every(Duration::from_millis(60)).map(|_| Msg::Tick))
        .run()
}
