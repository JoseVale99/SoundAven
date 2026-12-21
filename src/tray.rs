use crate::Msg;
use iced::{Task, futures::channel::mpsc};
use ksni::{Tray, TrayMethods, menu::StandardItem};

#[derive(Clone, Debug)]
pub enum Event {
    Ready,
    Lost,
    Show,
    Quit,
    Bypass,
    Toggle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub es: bool,
    pub active: bool,
    pub bypass: bool,
}
pub type Updates = mpsc::UnboundedSender<State>;
pub struct Icon {
    tx: mpsc::UnboundedSender<Event>,
    state: State,
}
impl Icon {
    fn send(&self, event: Event) {
        let _ = self.tx.unbounded_send(event);
    }
    fn item(&self, en: &str, es: &str, action: Event) -> ksni::MenuItem<Self> {
        StandardItem {
            label: if self.state.es { es } else { en }.into(),
            activate: Box::new(move |tray: &mut Self| tray.send(action.clone())),
            ..Default::default()
        }
        .into()
    }
}
impl Tray for Icon {
    fn id(&self) -> String {
        "timbryx".into()
    }
    fn title(&self) -> String {
        "Timbryx".into()
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let mut data = Vec::with_capacity(4096);
        for y in 0..32i32 {
            for x in 0..32i32 {
                let bar = (x - 3) / 5;
                let lit = (3..28).contains(&x)
                    && (x - 3) % 5 < 4
                    && (y - 16).abs() < [5, 9, 14, 9, 5][bar as usize];
                data.extend_from_slice(if lit {
                    &[255, 255, 52, 92]
                } else {
                    &[0, 0, 0, 0]
                });
            }
        }
        vec![ksni::Icon {
            width: 32,
            height: 32,
            data,
        }]
    }
    fn activate(&mut self, _: i32, _: i32) {
        self.send(Event::Show)
    }
    fn watcher_offline(&self, _: ksni::OfflineReason) -> bool {
        self.send(Event::Lost);
        true
    }
    fn watcher_online(&self) {
        self.send(Event::Ready)
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        vec![
            self.item("Show Timbryx", "Mostrar Timbryx", Event::Show),
            if self.state.active {
                self.item("Stop audio", "Detener audio", Event::Toggle)
            } else {
                self.item("Start audio", "Iniciar audio", Event::Toggle)
            },
            ksni::menu::CheckmarkItem {
                label: "Bypass".into(),
                checked: self.state.bypass,
                activate: Box::new(|t: &mut Self| t.send(Event::Bypass)),
                ..Default::default()
            }
            .into(),
            ksni::MenuItem::Separator,
            self.item("Quit", "Salir", Event::Quit),
        ]
    }
}
pub fn start(state: State) -> (Updates, Task<Msg>) {
    use iced::futures::StreamExt;
    let (tx, rx) = mpsc::unbounded();
    let (updates, mut changes) = mpsc::unbounded();
    (
        updates,
        Task::run(
            iced::stream::channel(8, async move |mut out: mpsc::Sender<Event>| {
                use iced::futures::SinkExt;
                let handle = match (Icon { tx, state }).spawn().await {
                    Ok(handle) => handle,
                    Err(e) => {
                        eprintln!("Tray: {e}");
                        return;
                    }
                };
                let _ = out.send(Event::Ready).await;
                let mut rx = rx;
                loop {
                    use iced::futures::future::{Either, select};
                    match select(rx.next(), changes.next()).await {
                        Either::Left((Some(event), _)) => {
                            if out.send(event).await.is_err() {
                                break;
                            }
                        }
                        Either::Right((Some(next), _)) => {
                            if handle.update(move |tray| tray.state = next).await.is_none() {
                                break;
                            }
                        }
                        _ => break,
                    }
                }
                let _ = out.send(Event::Lost).await;
                drop(handle);
            }),
            Msg::Tray,
        ),
    )
}
