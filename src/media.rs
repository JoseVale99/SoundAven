//! Desktop media controls. All D-Bus work runs on Iced's async runtime.
use crate::{Msg, soft};
use iced::{
    Element,
    Length::Fill,
    Task,
    futures::{SinkExt, StreamExt, channel::mpsc, stream},
    widget::{button, container, row, text, tooltip},
};
use std::{collections::HashMap, sync::Arc, time::Duration};
use zbus::{
    Connection, MatchRule, MessageStream, fdo::DBusProxy, message::Type, zvariant::OwnedValue,
};

const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const PROPS: &str = "org.freedesktop.DBus.Properties";
const PREFIX: &str = "org.mpris.MediaPlayer2";
type Props = HashMap<String, OwnedValue>;

#[derive(Clone, Debug, PartialEq)]
struct Track {
    owner: String,
    label: String,
    playing: bool,
    toggle: Option<&'static str>,
    previous: bool,
    next: bool,
}

fn clean(s: &str) -> String {
    s.chars()
        .take(256)
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn track(owner: &str, mut props: Props) -> Option<Track> {
    let playing = match <&str>::try_from(props.get("PlaybackStatus")?).ok()? {
        "Playing" => true,
        "Paused" => false,
        _ => return None,
    };
    let mut meta = Props::try_from(props.remove("Metadata")?).ok()?;
    let title = clean(<&str>::try_from(meta.get("xesam:title")?).ok()?);
    if title.is_empty() {
        return None;
    }
    let artist = meta
        .remove("xesam:artist")
        .and_then(|a| Vec::<String>::try_from(a).ok())
        .map(|names| clean(&names.join(", ")))
        .unwrap_or_default();
    let flag = |key: &str| {
        props
            .get(key)
            .and_then(|v| bool::try_from(v).ok())
            .unwrap_or(false)
    };
    let can = |key: &str| flag("CanControl") && flag(key);
    Some(Track {
        owner: owner.into(),
        label: if artist.is_empty() {
            title
        } else {
            format!("{title}  ·  {artist}")
        },
        playing,
        toggle: match (can("CanPlay"), can("CanPause"), playing) {
            (true, true, _) => Some("PlayPause"),
            (true, false, false) => Some("Play"),
            (false, true, true) => Some("Pause"),
            _ => None,
        },
        previous: can("CanGoPrevious"),
        next: can("CanGoNext"),
    })
}

async fn read(bus: &Connection, owner: &str) -> Option<Track> {
    let reply = bus
        .call_method(Some(owner), PATH, Some(PROPS), "GetAll", &(PLAYER,))
        .await
        .ok()?;
    track(owner, reply.body().deserialize().ok()?)
}

#[derive(Clone, Debug)]
pub struct Player {
    bus: Connection,
    track: Track,
}

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Previous,
    Toggle,
    Next,
}

impl Player {
    pub fn command(&self, action: Action) -> Task<Msg> {
        let method = match action {
            Action::Previous => "Previous",
            Action::Toggle => match self.track.toggle {
                Some(method) => method,
                None => return Task::none(),
            },
            Action::Next => "Next",
        };
        let bus = self.bus.clone();
        let owner = self.track.owner.clone();
        Task::future(async move {
            // Use the unique owner so a newly launched player cannot receive an old click.
            let _ = bus
                .call_method(Some(owner.as_str()), PATH, Some(PLAYER), method, &())
                .await;
        })
        .discard()
    }

    pub fn view(&self, es: bool, accent: iced::Color) -> Element<'_, Msg> {
        let t = |en, sp| if es { sp } else { en };
        let control = |symbol: &'static str, tip: &'static str, enabled: bool, action| {
            tooltip(
                button(text(symbol).size(12).center())
                    .width(30)
                    .padding([3, 4])
                    .style(if enabled && matches!(action, Action::Toggle) {
                        crate::action
                    } else {
                        soft
                    })
                    .on_press_maybe(enabled.then_some(Msg::MediaAction(action))),
                text(tip).size(12),
                tooltip::Position::Bottom,
            )
            .style(container::rounded_box)
        };
        let song = &self.track;
        let (icon, tip) = if song.playing {
            ("Ⅱ", t("Pause", "Pausar"))
        } else {
            ("▶", t("Play", "Reproducir"))
        };
        let title = container(
            text(song.label.as_str())
                .size(14)
                .width(Fill)
                .wrapping(text::Wrapping::None)
                .shaping(text::Shaping::Advanced),
        )
        .width(Fill)
        .clip(true);
        // Anchor transport to the left so changing metadata and meters cannot move click targets.
        row![
            control(
                "|◀",
                t("Previous", "Anterior"),
                song.previous,
                Action::Previous
            ),
            control(icon, tip, song.toggle.is_some(), Action::Toggle),
            control("▶|", t("Next", "Siguiente"), song.next, Action::Next),
            text("♫").size(16).color(accent),
            tooltip(
                title,
                text(song.label.as_str())
                    .size(13)
                    .width(320)
                    .shaping(text::Shaping::Advanced),
                tooltip::Position::Bottom
            )
            .style(container::rounded_box),
        ]
        .align_y(iced::Center)
        .spacing(6)
        .width(Fill)
        .into()
    }
}

fn current(
    players: &HashMap<String, Option<Track>>,
    last: Option<&Track>,
    changed: &str,
) -> Option<Track> {
    players
        .values()
        .flatten()
        .max_by_key(|p| {
            (
                p.playing,
                p.playing && p.owner == changed,
                last.is_some_and(|old| old.owner == p.owner),
                &p.owner,
            )
        })
        .cloned()
}

async fn monitor(out: &mut mpsc::Sender<Msg>) -> zbus::Result<()> {
    let bus = zbus::connection::Builder::session()?
        .method_timeout(Duration::from_secs(2))
        .build()
        .await?;
    let dbus = DBusProxy::new(&bus).await?;
    let owners = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender("org.freedesktop.DBus")?
        .interface("org.freedesktop.DBus")?
        .member("NameOwnerChanged")?
        .arg0ns(PREFIX)?
        .build();
    let properties = MatchRule::builder()
        .msg_type(Type::Signal)
        .path(PATH)?
        .interface(PROPS)?
        .member("PropertiesChanged")?
        .arg(0, PLAYER)?
        .build();
    let mut events = stream::select(
        MessageStream::for_match_rule(owners, &bus, None).await?,
        MessageStream::for_match_rule(properties, &bus, None).await?,
    );
    // Keep stopped players in the map so their next playback signal is recognized.
    let mut players = HashMap::new();
    for name in dbus.list_names().await? {
        if name.starts_with("org.mpris.MediaPlayer2.")
            && let Ok(owner) = dbus.get_name_owner(name.inner().clone()).await
        {
            players.insert(owner.to_string(), read(&bus, owner.as_str()).await);
        }
    }
    let mut previous = None;
    let mut changed = String::new();
    loop {
        let next = current(&players, previous.as_ref(), &changed);
        if previous != next {
            previous = next.clone();
            let player = next.map(|track| {
                Arc::new(Player {
                    bus: bus.clone(),
                    track,
                })
            });
            if out.send(Msg::Media(player)).await.is_err() {
                break;
            }
        }
        let Some(event) = events.next().await else {
            break;
        };
        let event = event?;
        let header = event.header();
        let body = event.body();
        if header
            .member()
            .is_some_and(|m| m.as_str() == "NameOwnerChanged")
        {
            let (_, old, new): (&str, &str, &str) = body.deserialize()?;
            players.remove(old);
            if !new.is_empty() {
                changed = new.into();
                players.insert(changed.clone(), read(&bus, new).await);
            }
        } else if let Some(sender) = header.sender()
            && let Some(item) = players.get_mut(sender.as_str())
        {
            let Ok((_, updates, invalid)) = body.deserialize::<(&str, Props, Vec<String>)>() else {
                continue;
            };
            if !updates.keys().chain(&invalid).any(|key| {
                matches!(
                    key.as_str(),
                    "Metadata"
                        | "PlaybackStatus"
                        | "CanControl"
                        | "CanPlay"
                        | "CanPause"
                        | "CanGoNext"
                        | "CanGoPrevious"
                )
            }) {
                continue;
            }
            let next = read(&bus, sender.as_str()).await;
            if *item != next {
                changed = sender.to_string();
                *item = next;
            }
        }
    }
    Ok(())
}

pub fn subscription() -> iced::Subscription<Msg> {
    iced::Subscription::run(|| {
        iced::stream::channel(2, async |mut out| {
            let _ = monitor(&mut out).await;
            let _ = out.send(Msg::Media(None)).await;
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::Str;

    fn sample(status: &str, title: &str) -> Props {
        let meta = Props::from([("xesam:title".into(), Str::from(title).into())]);
        Props::from([
            ("Metadata".into(), meta.into()),
            ("PlaybackStatus".into(), Str::from(status).into()),
            ("CanControl".into(), true.into()),
            ("CanPlay".into(), true.into()),
            ("CanPause".into(), false.into()),
        ])
    }

    #[test]
    fn hides_stopped_and_untitled_media() {
        assert!(track(":1.1", sample("Stopped", "Test")).is_none());
        assert!(track(":1.1", sample("Playing", "  ")).is_none());
        assert!(track(":1.1", Props::new()).is_none());
    }

    #[test]
    fn respects_player_capabilities_and_single_line_titles() {
        let playing = track(":1.1", sample("Playing", "A\n  B")).unwrap();
        assert_eq!(playing.label, "A B");
        assert!(playing.toggle.is_none() && !playing.previous && !playing.next);
        let mut paused = sample("Paused", "Test");
        assert_eq!(track(":1.1", paused.clone()).unwrap().toggle, Some("Play"));
        paused.insert("CanControl".into(), false.into());
        assert!(track(":1.1", paused).unwrap().toggle.is_none());
    }

    #[test]
    fn active_player_wins_over_a_paused_one() {
        let a = track(":1.1", sample("Playing", "Song A")).unwrap();
        let b = track(":1.2", sample("Paused", "Song B")).unwrap();
        let mut players = HashMap::from([
            (a.owner.clone(), Some(a.clone())),
            (b.owner.clone(), Some(b.clone())),
        ]);
        assert_eq!(current(&players, Some(&b), &b.owner), Some(a.clone()));
        players.remove(&a.owner);
        assert_eq!(current(&players, Some(&a), ""), Some(b));
    }
}
