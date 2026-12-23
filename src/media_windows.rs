//! Native Windows media transport. Never uses D-Bus or the audio thread.
use crate::{Msg, soft};
use iced::{
    Element,
    Length::Fill,
    Task,
    futures::channel::{mpsc, oneshot},
    widget::{button, container, keyed_column, progress_bar, row, slider, text, tooltip},
};
use std::{
    sync::Arc,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
};

struct Apartment;
impl Apartment {
    fn init() -> windows::core::Result<Self> {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}
#[derive(Clone, Debug)]
struct Timeline {
    start: i64,
    seek_min: i64,
    seek_max: i64,
    position: f64,
    duration: f64,
    rate: f64,
    sampled: Instant,
}
impl Timeline {
    fn new(
        start: i64,
        end: i64,
        position: i64,
        seek_min: i64,
        seek_max: i64,
        updated: i64,
        rate: f64,
    ) -> Option<Self> {
        let duration = end.checked_sub(start)? as f64 / 1e7;
        if duration <= 0.0 || !duration.is_finite() {
            return None;
        }
        let wall = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
        let now = (wall.as_secs() as i64 + 11_644_473_600) * 10_000_000
            + i64::from(wall.subsec_nanos() / 100);
        let elapsed = if updated > 0 {
            (now.saturating_sub(updated).max(0) as f64 / 1e7).min(3600.0)
        } else {
            0.0
        };
        let rate = if rate.is_finite() {
            rate.clamp(0.0, 16.0)
        } else {
            0.0
        };
        let position =
            ((position.saturating_sub(start) as f64 / 1e7) + elapsed * rate).clamp(0.0, duration);
        Some(Self {
            start,
            seek_min: seek_min.max(start),
            seek_max: seek_max.min(end),
            position,
            duration,
            rate,
            sampled: Instant::now(),
        })
    }
    fn at(&self, now: Instant) -> f64 {
        (self.position + now.saturating_duration_since(self.sampled).as_secs_f64() * self.rate)
            .clamp(0., self.duration)
    }
    fn seek_ticks(&self, seconds: f64) -> Option<i64> {
        if !seconds.is_finite() || self.seek_min >= self.seek_max {
            return None;
        }
        Some(
            self.start
                .saturating_add((seconds.clamp(0.0, self.duration) * 1e7).round() as i64)
                .clamp(self.seek_min, self.seek_max),
        )
    }
    fn view(&self, seekable: bool, preview: Option<f64>, generation: u64) -> Element<'_, Msg> {
        let elapsed = preview.unwrap_or_else(|| self.at(Instant::now()));
        let bar: Element<'_, Msg> = if seekable {
            let line = slider(0.0..=self.duration, elapsed, move |s| {
                Msg::Scrub(generation, s)
            })
            .step(0.1)
            .on_release(Msg::Seek(generation))
            .height(20)
            .style(|theme: &iced::Theme, state| {
                let mut style = slider::default(theme, state).with_circular_handle(5.);
                let accent = theme.palette().primary;
                style.handle.background = accent.into();
                style.handle.border_width = 0.;
                style.rail.width = 4.;
                style.rail.backgrounds = (accent.into(), accent.scale_alpha(0.25).into());
                style
            });
            // Drop the slider's drag state if the player changes tracks mid-gesture.
            keyed_column([(generation, line.into())]).width(Fill).into()
        } else {
            progress_bar(0.0..=1.0, (elapsed / self.duration) as f32)
                .girth(4)
                .into()
        };
        row![
            text(clock(elapsed)).size(12).width(60).align_x(iced::Right),
            bar,
            text(clock(self.duration)).size(12).width(60),
        ]
        .spacing(9)
        .align_y(iced::Center)
        .width(Fill)
        .into()
    }
}
fn clock(seconds: f64) -> String {
    let s = seconds.max(0.) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}
fn clean(s: &str) -> String {
    s.chars()
        .take(256)
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
#[derive(Clone, Debug)]
struct Track {
    owner: String,
    title: String,
    artist: String,
    label: String,
    playing: bool,
    toggle: bool,
    previous: bool,
    next: bool,
    seekable: bool,
    timeline: Option<Timeline>,
}
impl Track {
    fn same_song(&self, other: &Self) -> bool {
        self.owner == other.owner && self.title == other.title && self.artist == other.artist
    }
    fn changed(&self, other: &Self) -> bool {
        if !self.same_song(other)
            || self.playing != other.playing
            || self.toggle != other.toggle
            || self.previous != other.previous
            || self.next != other.next
            || self.seekable != other.seekable
        {
            return true;
        }
        match (&self.timeline, &other.timeline) {
            (Some(a), Some(b)) => {
                (a.duration - b.duration).abs() > 0.1
                    || (a.rate - b.rate).abs() > 0.001
                    || (a.at(Instant::now()) - b.at(Instant::now())).abs() > 1.5
            }
            (None, None) => false,
            _ => true,
        }
    }
}
fn playback(session: &Session) -> Option<bool> {
    let status = session.GetPlaybackInfo().ok()?.PlaybackStatus().ok()?;
    match status {
        Status::Playing => Some(true),
        Status::Paused => Some(false),
        _ => None,
    }
}
fn read_track(session: &Session) -> Option<Track> {
    let playing = playback(session)?;
    let props = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let title = clean(&props.Title().ok()?.to_string_lossy());
    if title.is_empty() {
        return None;
    }
    let artist = clean(
        &props
            .Artist()
            .ok()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default(),
    );
    let label = if artist.is_empty() {
        title.clone()
    } else {
        format!("{title} — {artist}")
    };
    let owner = session.SourceAppUserModelId().ok()?.to_string_lossy();
    let info = session.GetPlaybackInfo().ok()?;
    let controls = info.Controls().ok()?;
    let rate = if playing {
        info.PlaybackRate()
            .ok()
            .and_then(|r| r.Value().ok())
            .unwrap_or(1.0)
    } else {
        0.0
    };
    let timeline = session.GetTimelineProperties().ok().and_then(|t| {
        Timeline::new(
            t.StartTime().ok()?.Duration,
            t.EndTime().ok()?.Duration,
            t.Position().ok()?.Duration,
            t.MinSeekTime().ok()?.Duration,
            t.MaxSeekTime().ok()?.Duration,
            t.LastUpdatedTime().ok()?.UniversalTime,
            rate,
        )
    });
    let seekable = controls.IsPlaybackPositionEnabled().unwrap_or(false)
        && timeline.as_ref().is_some_and(|t| t.seek_min < t.seek_max);
    let toggle = controls.IsPlayPauseToggleEnabled().unwrap_or(false)
        || if playing {
            controls.IsPauseEnabled().unwrap_or(false)
        } else {
            controls.IsPlayEnabled().unwrap_or(false)
        };
    Some(Track {
        owner,
        title,
        artist,
        label,
        playing,
        toggle,
        previous: controls.IsPreviousEnabled().unwrap_or(false),
        next: controls.IsNextEnabled().unwrap_or(false),
        seekable,
        timeline,
    })
}
#[derive(Clone, Debug)]
pub struct Player {
    session: Session,
    track: Track,
}
#[derive(Clone, Copy, Debug)]
pub enum Action {
    Previous,
    Toggle,
    Next,
}
impl Player {
    pub fn advancing(&self) -> bool {
        self.track.timeline.as_ref().is_some_and(|t| t.rate > 0.0)
    }
    pub fn seek(&self, seconds: f64) -> Task<Msg> {
        if !self.track.seekable || !seconds.is_finite() {
            return Task::none();
        }
        let player = self.clone();
        thread::spawn(move || {
            let Ok(_apartment) = Apartment::init() else {
                return;
            };
            let Some(fresh) = read_track(&player.session) else {
                return;
            };
            if !fresh.same_song(&player.track) || !fresh.seekable {
                return;
            }
            if let Some(ticks) = fresh.timeline.and_then(|t| t.seek_ticks(seconds)) {
                let _ = player
                    .session
                    .TryChangePlaybackPositionAsync(ticks)
                    .and_then(|op| op.join());
            }
        });
        Task::none()
    }
    pub fn command(&self, action: Action) -> Task<Msg> {
        let player = self.clone();
        thread::spawn(move || {
            let Ok(_apartment) = Apartment::init() else {
                return;
            };
            let Some(fresh) = read_track(&player.session) else {
                return;
            };
            match action {
                Action::Previous if fresh.previous => {
                    let _ = player
                        .session
                        .TrySkipPreviousAsync()
                        .and_then(|op| op.join());
                }
                Action::Next if fresh.next => {
                    let _ = player.session.TrySkipNextAsync().and_then(|op| op.join());
                }
                Action::Toggle if fresh.toggle => {
                    let use_toggle = player
                        .session
                        .GetPlaybackInfo()
                        .and_then(|i| i.Controls())
                        .and_then(|c| c.IsPlayPauseToggleEnabled())
                        .unwrap_or(false);
                    let op = if use_toggle {
                        player.session.TryTogglePlayPauseAsync()
                    } else if fresh.playing {
                        player.session.TryPauseAsync()
                    } else {
                        player.session.TryPlayAsync()
                    };
                    let _ = op.and_then(|op| op.join());
                }
                _ => {}
            }
        });
        Task::none()
    }
    pub fn view(
        &self,
        es: bool,
        accent: iced::Color,
        preview: Option<f64>,
        generation: u64,
    ) -> Element<'_, Msg> {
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
            control(icon, tip, song.toggle, Action::Toggle),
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
            song.timeline
                .as_ref()
                .map(|line| line.view(song.seekable, preview, generation)),
        ]
        .align_y(iced::Center)
        .spacing(6)
        .width(Fill)
        .into()
    }
}
fn current(manager: &Manager) -> Option<Player> {
    let preferred = manager.GetCurrentSession().ok();
    if let Some(session) = &preferred
        && playback(session) == Some(true)
        && let Some(track) = read_track(session)
    {
        return Some(Player {
            session: session.clone(),
            track,
        });
    }
    if let Ok(sessions) = manager.GetSessions() {
        for i in 0..sessions.Size().unwrap_or(0) {
            let Ok(session) = sessions.GetAt(i) else {
                continue;
            };
            if playback(&session) == Some(true)
                && let Some(track) = read_track(&session)
            {
                return Some(Player { session, track });
            }
        }
    }
    preferred.and_then(|session| read_track(&session).map(|track| Player { session, track }))
}
fn monitor(mut out: mpsc::Sender<Msg>) {
    let Ok(_apartment) = Apartment::init() else {
        return;
    };
    let mut previous: Option<Player> = None;
    let mut manager = None;
    while !out.is_closed() {
        if manager.is_none() {
            manager = Manager::RequestAsync().and_then(|op| op.join()).ok();
        }
        let next = manager.as_ref().and_then(current);
        let changed = match (&previous, &next) {
            (Some(a), Some(b)) => a.track.changed(&b.track),
            (None, None) => false,
            _ => true,
        };
        if changed {
            let mut msg = Msg::Media(next.clone().map(Arc::new));
            loop {
                match out.try_send(msg) {
                    Ok(()) => break,
                    Err(err) if err.is_full() => {
                        msg = err.into_inner();
                        thread::sleep(Duration::from_millis(20));
                    }
                    Err(_) => return,
                }
            }
            previous = next;
        }
        // Low-frequency query only on a dedicated non-audio thread.
        thread::sleep(if manager.is_some() {
            Duration::from_millis(1000)
        } else {
            Duration::from_secs(5)
        });
    }
}
pub fn subscription() -> iced::Subscription<Msg> {
    iced::Subscription::run(|| {
        iced::stream::channel(2, async |out| {
            let (done, wait) = oneshot::channel();
            thread::spawn(move || {
                monitor(out);
                let _ = done.send(());
            });
            let _ = wait.await;
        })
    })
}
#[test]
fn timeline_seek_stays_inside_native_range() {
    let t = Timeline {
        start: 10_000_000,
        seek_min: 20_000_000,
        seek_max: 90_000_000,
        position: 2.,
        duration: 10.,
        rate: 0.,
        sampled: Instant::now(),
    };
    assert_eq!(t.seek_ticks(-100.), Some(20_000_000));
    assert_eq!(t.seek_ticks(100.), Some(90_000_000));
    assert_eq!(t.seek_ticks(f64::NAN), None);
    assert_eq!(t.seek_ticks(2.), Some(30_000_000));
}
#[test]
#[ignore = "Requires an active local Windows media session; read-only diagnostic"]
fn windows_media_session_probe() {
    let _apartment = Apartment::init().unwrap();
    let manager = Manager::RequestAsync().unwrap().join().unwrap();
    let count = manager.GetSessions().unwrap().Size().unwrap();
    let player = current(&manager);
    eprintln!(
        "native media sessions: {count}; recognized player: {}; timeline: {}",
        player.is_some(),
        player.as_ref().is_some_and(|p| p.track.timeline.is_some())
    );
}
