//! Native notification-area icon. Win32 messages belong to this dedicated
//! thread, independent of Iced's event loop and the audio data thread.
use crate::Msg;
use iced::{
    Task,
    futures::{SinkExt, StreamExt, channel::mpsc},
};
use std::{sync::mpsc as sync, thread};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent,
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE,
    PeekMessageW, QS_ALLINPUT, TranslateMessage, WM_QUIT,
};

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
fn label(es: bool, en: &'static str, other: &'static str) -> &'static str {
    if es { other } else { en }
}
fn run(
    mut state: State,
    rx: sync::Receiver<State>,
    tx: mpsc::UnboundedSender<Event>,
) -> Result<(), String> {
    let menu = Menu::new();
    let show = MenuItem::new(
        label(state.es, "Show SoundAven", "Mostrar SoundAven"),
        true,
        None,
    );
    let toggle = MenuItem::new("Audio", true, None);
    let bypass = CheckMenuItem::new("Bypass", true, state.bypass, None);
    let separator = PredefinedMenuItem::separator();
    let quit = MenuItem::new(label(state.es, "Quit", "Salir"), true, None);
    menu.append_items(&[&show, &toggle, &bypass, &separator, &quit])
        .map_err(|e| e.to_string())?;
    let icon = Icon::from_rgba(crate::brand::rgba(32), 32, 32).map_err(|e| e.to_string())?;
    let tray = TrayIconBuilder::new()
        .with_icon(icon)
        .with_tooltip("SoundAven")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
        .map_err(|e| e.to_string())?;
    let update = |state: State| {
        show.set_text(label(state.es, "Show SoundAven", "Mostrar SoundAven"));
        toggle.set_text(if state.active {
            label(state.es, "Disable effects", "Desactivar efectos")
        } else {
            label(state.es, "Enable effects", "Activar efectos")
        });
        bypass.set_checked(state.bypass);
        quit.set_text(label(state.es, "Quit", "Salir"));
    };
    update(state);
    if tx.unbounded_send(Event::Ready).is_err() {
        return Ok(());
    }
    loop {
        loop {
            match rx.try_recv() {
                Ok(next) => {
                    state = next;
                    update(state);
                }
                Err(sync::TryRecvError::Empty) => break,
                Err(sync::TryRecvError::Disconnected) => return Ok(()),
            }
        }
        // No busy loop: wake immediately for Windows messages, or periodically
        // for state changes from the Iced thread. This never runs on audio.
        unsafe {
            MsgWaitForMultipleObjectsEx(0, std::ptr::null(), 100, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    return Ok(());
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        while let Ok(e) = TrayIconEvent::receiver().try_recv() {
            if matches!(e, TrayIconEvent::Click { id, button: MouseButton::Left, button_state: MouseButtonState::Up, .. } if id == *tray.id())
                && tx.unbounded_send(Event::Show).is_err()
            {
                return Ok(());
            }
        }
        while let Ok(e) = MenuEvent::receiver().try_recv() {
            let action = if e.id == *show.id() {
                Event::Show
            } else if e.id == *toggle.id() {
                Event::Toggle
            } else if e.id == *bypass.id() {
                bypass.set_checked(state.bypass);
                Event::Bypass
            } else if e.id == *quit.id() {
                Event::Quit
            } else {
                continue;
            };
            if tx.unbounded_send(action).is_err() {
                return Ok(());
            }
        }
    }
}
pub fn start(state: State) -> (Updates, Task<Msg>) {
    let (updates, mut changes) = mpsc::unbounded();
    let (tx, mut events) = mpsc::unbounded();
    let (state_tx, state_rx) = sync::channel();
    thread::spawn(move || {
        if let Err(e) = run(state, state_rx, tx.clone()) {
            eprintln!("Tray: {e}");
        }
        let _ = tx.unbounded_send(Event::Lost);
    });
    (
        updates,
        Task::run(
            iced::stream::channel(8, async move |mut out: mpsc::Sender<Event>| {
                loop {
                    use iced::futures::future::{Either, select};
                    match select(events.next(), changes.next()).await {
                        Either::Left((Some(e), _)) => {
                            if out.send(e).await.is_err() {
                                break;
                            }
                        }
                        Either::Right((Some(s), _)) => {
                            if state_tx.send(s).is_err() {
                                break;
                            }
                        }
                        _ => break,
                    }
                }
            }),
            Msg::Tray,
        ),
    )
}
