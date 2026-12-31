#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod autostart;
mod brand;
mod device_profiles;
mod instance;
mod plot;
mod profiles;
#[cfg(target_os = "linux")]
mod tray;
#[cfg(target_os = "windows")]
#[path = "tray_windows.rs"]
mod tray;
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
#[path = "tray_fallback.rs"]
mod tray;
use iced::{Center, Task, window};
#[derive(Clone, Copy, Debug)]
enum Win {
    Close,
    Min,
    Max,
    Drag,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CloseIntent {
    Hide,
    Quit,
}
#[derive(Clone, Copy, Debug)]
enum CloseChoice {
    Save,
    Discard,
    Cancel,
}
use iced::widget::column;
mod audio;
mod look;
#[cfg(target_os = "linux")]
mod media;
#[cfg(target_os = "windows")]
#[path = "media_windows.rs"]
mod media;
#[cfg(any(target_os = "linux", target_os = "windows"))]
mod media_ui;
mod routing;
mod service;
mod settings_ui;
mod spectrum;
use iced::{Element, Length::Fill, Theme, widget::*};
use look::{Look, STYLES, action, soft};
use std::{
    sync::{Arc, atomic::Ordering, mpsc},
    thread,
    time::{Duration, Instant},
};
use timbryx_dsp::Settings;
type Worker = (audio::Controls, thread::JoinHandle<Result<(), String>>);
#[derive(Default)]
struct App {
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    player: Option<Arc<media::Player>>,
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    media_generation: u64,
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    scrub: Option<f64>,
    tray_ready: bool,
    updates: Option<tray::Updates>,
    minimized: bool,
    height: f32,
    window: Option<window::Id>,
    bank: profiles::Bank,
    name: String,
    selected: Option<String>,
    profile_dialog: bool,
    s: Settings,
    saved_s: Settings,
    session_s: Settings,
    pending_close: Option<CloseIntent>,
    close_error: Option<String>,
    devices: Vec<String>,
    scanning: bool,
    startup_pending: bool,
    background_since: Option<Instant>,
    instance_request: Option<std::path::PathBuf>,
    autostart_enabled: bool,
    scan_error: Option<String>,
    routed: Option<String>,
    last_routed: Option<String>,
    restore_saved_on_first_route: bool,
    device_profiles: device_profiles::Bindings,
    device_profile_error: bool,
    route_events: Option<mpsc::Receiver<routing::Event>>,
    routed_devices: Vec<audio::OutputDevice>,
    manual_output: Option<String>,
    device: Option<String>,
    worker: Option<Worker>,
    effects_off: bool,
    meter: Arc<spectrum::Meter>,
    cursor: usize,
    bands: [f32; spectrum::BANDS],
    hide_eq_spectrum: bool,
    levels: spectrum::DisplayLevels,
    limit_seen: Option<Instant>,
    status: String,
    remembered: [u8; 5],
    look: Look,
    draft: Option<Look>,
    custom_theme: bool,
    all_themes: bool,
    settings_section: settings_ui::Section,
    menu_open: bool,
    theme: std::cell::OnceCell<Theme>,
    names: std::cell::OnceCell<Vec<ProfileChoice>>,
    profile_picker: Option<String>,
    delete_profile: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct ProfileChoice {
    name: String,
    personal: bool,
}

impl std::fmt::Display for ProfileChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.personal {
            write!(f, "★ {}", self.name)
        } else {
            f.write_str(&self.name)
        }
    }
}

fn profile_choices(bank: &profiles::Bank) -> Vec<ProfileChoice> {
    let mut entries: Vec<_> = bank
        .keys()
        .map(|name| ProfileChoice {
            name: name.clone(),
            personal: !profiles::is_factory(name),
        })
        .collect();
    entries.sort_by(|a, b| {
        b.personal
            .cmp(&a.personal)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.name.cmp(&b.name))
    });
    entries
}

fn matching_profiles<'a>(entries: &'a [ProfileChoice], query: &str) -> Vec<&'a ProfileChoice> {
    let query = query.to_lowercase();
    entries
        .iter()
        .filter(|entry| {
            let name = entry.name.to_lowercase();
            query.split_whitespace().all(|part| name.contains(part))
        })
        .collect()
}

const PROFILE_SEARCH_ID: &str = "soundaven-profile-search";

#[derive(Debug, Clone)]
enum Msg {
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    Media(Option<Arc<media::Player>>),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    MediaAction(media::Action),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    MediaClock,
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    Scrub(u64, f64),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    Seek(u64),
    Tray(tray::Event),
    Focused(window::Id),
    Resized(f32),
    Window(Win),
    CloseChoice(CloseChoice),
    Name(String),
    Select(String),
    OpenProfilePicker,
    CloseProfilePicker,
    ProfileSearch(String),
    ProfileSearchSubmit,
    ChooseProfile(String),
    RequestDeleteProfile(String),
    CancelDeleteProfile,
    ConfirmDeleteProfile,
    Menu(bool),
    Bands(usize),
    Store,
    ImportProfile,
    ExportProfile,
    ProfileTransfer(Result<profiles::Transfer, String>),
    Set(Settings),
    BandStroke(usize, Option<(usize, i16)>, (usize, i16)),
    ToggleEqSpectrum,
    Device(String),
    RouteDevice(audio::OutputDevice),
    RouteAutomatic,
    BindDeviceProfile,
    UnbindDeviceProfile,
    Refresh,
    Scan,
    Outputs(Result<Vec<String>, String>),
    Toggle,
    Save,
    Load,
    UndoEdits,
    Tick,
    Language(bool),
    Automatic(bool),
    Autostart(bool),
    #[cfg(target_os = "windows")]
    OpenWindowsSoundSettings,
    SessionPoll,
    Open,
    Apply,
    Cancel,
    Style(usize),
    ResetCustom,
    CustomTheme,
    ThemeGallery,
    AllThemes,
    SettingsSection(settings_ui::Section),
    Color(usize, String),
}
// Iced 0.14's software renderer damages centered pick-list text from
// its baseline down. Draw the label top-aligned so both buffers repaint
// the complete previous value, including when a preset becomes custom.
// Equal travel per octave provides low-frequency precision. Profiles
// still persist exact integer Hz, not a slider position.
fn freq_to_slider(hz: u16) -> u16 {
    (1000. * (f64::from(hz) / 20.).log10() / 3.)
        .round()
        .clamp(0., 1000.) as u16
}
fn slider_to_freq(value: u16) -> u16 {
    (20. * 10f64.powf(f64::from(value) * 3. / 1000.))
        .round()
        .clamp(20., 20000.) as u16
}

#[test]
fn frequency_slider_is_logarithmic() {
    assert_eq!(slider_to_freq(0), 20);
    assert_eq!(slider_to_freq(1000), 20000);
    assert!((slider_to_freq(freq_to_slider(3034)) as i32 - 3034).abs() < 12);
    assert!(slider_to_freq(100) < 50);
}

fn selector<'a, T>(
    options: &'a [T],
    selected: Option<&'a T>,
    placeholder: &'static str,
    change: fn(T) -> Msg,
) -> Element<'a, Msg>
where
    T: ToString + Clone + PartialEq + 'a,
{
    stack![
        pick_list(options, selected, change)
            .on_open(Msg::Menu(true))
            .on_close(Msg::Menu(false))
            .style(|theme, status| {
                let mut style = pick_list::default(theme, status);
                style.text_color = iced::Color::TRANSPARENT;
                style.handle_color = theme.palette().primary;
                style.border.radius = 8.into();
                style
            })
            .text_size(15)
            .width(Fill)
            .padding(10),
        container(
            text(
                selected
                    .map(ToString::to_string)
                    .unwrap_or_else(|| placeholder.into())
            )
            .size(15)
            .wrapping(iced::widget::text::Wrapping::None)
        )
        .padding(iced::Padding::new(10.).right(34.))
        .width(Fill)
        .clip(true)
    ]
    .width(Fill)
    .clip(true)
    .into()
}
fn profile_button_style(theme: &Theme, status: button::Status, primary: bool) -> button::Style {
    if status == button::Status::Disabled {
        let mut style = soft(theme, status);
        style.background = Some(theme.palette().text.scale_alpha(0.055).into());
        style.text_color = theme.palette().text.scale_alpha(0.45);
        style.border.color = theme.palette().text.scale_alpha(0.10);
        style.border.width = 1.;
        style
    } else if primary {
        action(theme, status)
    } else {
        soft(theme, status)
    }
}

fn path() -> std::path::PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(Into::into)
        .unwrap_or_else(|| {
            if cfg!(target_os = "windows") {
                std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
            } else {
                std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                    .join(".config")
            }
        })
        .join("timbryx/profile-v1.json")
}
impl Drop for App {
    fn drop(&mut self) {
        self.stop()
    }
}
impl App {
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn media_view(&self) -> Option<Element<'_, Msg>> {
        self.player
            .as_ref()
            .map(|p| p.view(self.look.es, self.scrub, self.media_generation))
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    fn media_view(&self) -> Option<Element<'_, Msg>> {
        None
    }

    fn new() -> Self {
        let mut a = Self::default();
        a.look = Look::load();
        a.autostart_enabled = autostart::enabled();
        a.bank = profiles::read().unwrap_or_else(|_| profiles::factory());
        match device_profiles::read(&Self::device_profiles_path()) {
            Ok(bindings) => a.device_profiles = bindings,
            Err(_) => a.device_profile_error = true,
        }
        // The appearance-only launcher must not start a second audio engine.
        let settings_only = std::env::args_os()
            .nth(1)
            .is_some_and(|v| v == "--settings");
        if settings_only {
            a.update(Msg::Open);
        }
        a.startup_pending = !settings_only;
        if path().exists() {
            a.update(Msg::Load)
        }
        a.selected = a
            .bank
            .iter()
            .find(|(_, v)| **v == a.s)
            .map(|(k, _)| k.clone());
        a
    }
    fn effects_active(&self) -> bool {
        self.worker.is_some() && !self.effects_off
    }

    fn processing_settings(&self) -> Settings {
        Settings {
            bypass: self.effects_off || self.s.bypass,
            ..self.s
        }
    }

    fn stop(&mut self) {
        self.effects_off = false;
        if let Some((tx, h)) = self.worker.take() {
            drop(tx);
            self.status = h
                .join()
                .unwrap_or_else(|_| Err("Audio thread failed".into()))
                .err()
                .unwrap_or_default();
            self.route_events = None;
            // Preserve the actual physical output and current EQ across
            // power toggles. A stopped engine has no active route, but this
            // is not a real device change.
            if let Some(output) = self.routed.take() {
                self.device = Some(output);
            }
            self.routed_devices.clear();
            self.levels = Default::default();
            self.limit_seen = None;
            self.meter = Default::default();
            self.cursor = 0;
            self.bands.fill(0.);
        }
    }
    fn theme(&self) -> &Theme {
        self.theme.get_or_init(|| {
            self.draft
                .as_ref()
                .and_then(Look::theme)
                .or_else(|| self.look.theme())
                .unwrap_or(Theme::TokyoNight)
        })
    }
    fn showing_meter(&self) -> bool {
        self.window.is_some()
            && !self.minimized
            && self.draft.is_none()
            && !self.menu_open
            && self.profile_picker.is_none()
            && self.pending_close.is_none()
    }
    fn device_profiles_path() -> std::path::PathBuf {
        path().with_file_name("device-profiles-v1.json")
    }

    fn has_audio_edits(&self) -> bool {
        self.s != self.saved_s
    }

    fn can_remember_session(&self) -> bool {
        self.has_audio_edits() || self.s != self.session_s
    }

    fn can_store_profile(&self) -> bool {
        let name = self.name.trim();
        !name.is_empty()
            && !name.chars().any(char::is_control)
            && !profiles::is_factory(name)
            && self.bank.get(name) != Some(&self.s)
    }

    fn bindable_profile(&self) -> Option<&String> {
        if self.s != self.saved_s {
            return None;
        }
        self.selected
            .as_ref()
            .filter(|name| self.bank.get(*name) == Some(&self.s))
    }

    fn change_device_profile(&mut self, bind: bool) {
        let Some(device) = self.routed.clone() else {
            return;
        };
        // Re-read before writing so a damaged file, or a change by another
        // app instance since launch, is not silently overwritten.
        let p = Self::device_profiles_path();
        let result = device_profiles::read(&p).and_then(|mut next| {
            if bind {
                let Some(profile) = self.bindable_profile() else {
                    return Ok(None);
                };
                next.insert(device, profile.clone());
            } else {
                next.remove(&device);
            }
            device_profiles::write(&p, &next)?;
            Ok(Some(next))
        });
        match result {
            Ok(Some(next)) => {
                self.device_profiles = next;
                self.device_profile_error = false;
            }
            Ok(None) => {}
            Err(_) => self.device_profile_error = true,
        }
    }

    fn observe_routed_output(&mut self, next: Option<String>) {
        if self.routed == next {
            return;
        }
        self.routed = next;
        let Some(output) = self.routed.as_ref() else {
            // Audio graphs may temporarily report no output when idle.
            // Don't forget the physical device or reapply its preset.
            return;
        };
        let same_physical_output = self.last_routed.as_ref() == Some(output);
        self.last_routed = Some(output.clone());
        if std::mem::take(&mut self.restore_saved_on_first_route) || same_physical_output {
            return;
        }
        let Some(preset) = self.device_profiles.get(output) else {
            return;
        };
        if self.s != self.saved_s {
            self.status = if self.look.es {
                "Perfil automático omitido: hay cambios sin guardar"
            } else {
                "Automatic profile skipped: you have unsaved changes"
            }
            .into();
        } else if self.bank.contains_key(preset) {
            self.update(Msg::Select(preset.clone()));
        }
    }

    fn update(&mut self, m: Msg) {
        if matches!(
            m,
            Msg::Open
                | Msg::Cancel
                | Msg::Apply
                | Msg::Color(..)
                | Msg::Style(_)
                | Msg::ResetCustom
                | Msg::ThemeGallery
                | Msg::SettingsSection(_)
                | Msg::CustomTheme
        ) {
            self.theme.take();
        }
        if matches!(
            m,
            Msg::Open | Msg::Select(_) | Msg::Device(_) | Msg::RouteDevice(_)
        ) {
            self.menu_open = false;
        }
        match m {
            Msg::Window(_)
            | Msg::Tray(_)
            | Msg::Focused(_)
            | Msg::CloseChoice(_)
            | Msg::SessionPoll => {}
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            Msg::Media(player) => {
                self.media_generation = self.media_generation.wrapping_add(1);
                self.scrub = None;
                self.player = player;
            }
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            Msg::Scrub(generation, seconds) if generation == self.media_generation => {
                self.scrub = Some(seconds)
            }
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            Msg::Scrub(..) | Msg::Seek(_) => {}
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            Msg::MediaAction(_) | Msg::MediaClock => {}
            Msg::Resized(height) => self.height = height,
            Msg::Name(v) => self.name = v.chars().take(48).collect(),
            Msg::Menu(open) => self.menu_open = open,
            Msg::OpenProfilePicker => {
                self.menu_open = false;
                self.profile_picker = Some(String::new());
                self.delete_profile = None;
            }
            Msg::CloseProfilePicker => {
                self.profile_picker = None;
                self.delete_profile = None;
            }
            Msg::ProfileSearch(query) => {
                if let Some(current) = &mut self.profile_picker {
                    *current = query.chars().take(100).collect();
                }
            }
            Msg::ProfileSearchSubmit => {
                if let Some(query) = &self.profile_picker {
                    let choices = self.names.get_or_init(|| profile_choices(&self.bank));
                    let matches = matching_profiles(choices, query);
                    if matches.len() == 1 {
                        let name = matches[0].name.clone();
                        self.update(Msg::ChooseProfile(name));
                    }
                }
            }
            Msg::ChooseProfile(name) => {
                self.profile_picker = None;
                self.delete_profile = None;
                self.update(Msg::Select(name));
            }
            Msg::RequestDeleteProfile(name) => {
                if !profiles::is_factory(&name) && self.bank.contains_key(&name) {
                    self.delete_profile = Some(name);
                }
            }
            Msg::CancelDeleteProfile => self.delete_profile = None,
            Msg::ConfirmDeleteProfile => {
                if let Some(name) = self.delete_profile.take() {
                    match profiles::delete(&name) {
                        Ok(bank) => {
                            self.bank = bank;
                            self.names.take();
                            if self.selected.as_deref() == Some(&name) {
                                self.selected = None;
                            }
                            if self.name == name {
                                self.name.clear();
                            }
                            let path = Self::device_profiles_path();
                            let result = device_profiles::read(&path).and_then(|mut bindings| {
                                let before = bindings.len();
                                bindings.retain(|_, n| n != &name);
                                if before != bindings.len() {
                                    device_profiles::write(&path, &bindings)?;
                                }
                                Ok(bindings)
                            });
                            if let Ok(bindings) = result {
                                self.device_profiles = bindings;
                                self.device_profile_error = false;
                            } else {
                                self.device_profiles.retain(|_, n| n != &name);
                                self.device_profile_error = true;
                            }
                            self.status = if self.look.es {
                                "Perfil eliminado"
                            } else {
                                "Preset deleted"
                            }
                            .into();
                        }
                        Err(e) => self.status = e.to_string(),
                    }
                }
            }
            Msg::Bands(n) => {
                if matches!(n, 10 | 15 | 31) && self.s.gain.len() != n {
                    self.update(Msg::Set(Settings {
                        gain: self.s.gain.resized(n),
                        ..self.s
                    }));
                }
            }
            Msg::Select(n) => {
                if let Some(s) = self.bank.get(&n).copied() {
                    self.update(Msg::Set(s));
                    self.saved_s = s;
                    self.name = if profiles::is_factory(&n) {
                        String::new()
                    } else {
                        n.clone()
                    };
                    self.selected = Some(n);
                }
            }
            Msg::BindDeviceProfile => self.change_device_profile(true),
            Msg::UnbindDeviceProfile => self.change_device_profile(false),
            Msg::ImportProfile | Msg::ExportProfile => {}
            Msg::ProfileTransfer(result) => {
                self.profile_dialog = false;
                match result {
                    Ok(profiles::Transfer::Imported(name, bank)) => {
                        self.bank = bank;
                        self.names.take();
                        self.status = if self.look.es {
                            format!("Perfil importado: {name}")
                        } else {
                            format!("Imported preset: {name}")
                        };
                    }
                    Ok(profiles::Transfer::Exported) => {
                        self.status = if self.look.es {
                            "Perfil exportado"
                        } else {
                            "Preset exported"
                        }
                        .into()
                    }
                    Ok(profiles::Transfer::Cancelled) => {}
                    Err(e) => {
                        self.status = if self.look.es {
                            format!("No se pudo transferir el perfil: {e}")
                        } else {
                            format!("Could not transfer preset: {e}")
                        }
                    }
                }
            }
            Msg::Store => {
                if !self.can_store_profile() {
                    return;
                }
                let name = self.name.trim().to_owned();
                match profiles::save(&name, self.s) {
                    Ok(bank) => {
                        self.bank = bank;
                        self.names.take();
                        self.selected = Some(name);
                        self.save_session();
                    }
                    Err(e) => self.status = e.to_string(),
                }
            }

            Msg::Open => {
                self.draft = Some(self.look.clone());
                self.custom_theme = false;
                self.all_themes = true;
                self.settings_section = settings_ui::Section::Themes;
            }
            Msg::Cancel if self.custom_theme => {
                self.draft = Some(self.look.clone());
                self.custom_theme = false;
            }
            Msg::Cancel => self.draft = None,
            Msg::ThemeGallery => {
                // Leaving the custom editor discards only its unsaved palette.
                self.draft = Some(self.look.clone());
                self.custom_theme = false;
            }
            Msg::AllThemes => self.all_themes = !self.all_themes,
            Msg::SettingsSection(section) => {
                if section != self.settings_section && self.draft.is_some() {
                    self.settings_section = section;
                    self.draft = Some(self.look.clone());
                    self.custom_theme = false;
                }
            }
            Msg::CustomTheme => {
                if let Some(d) = &mut self.draft {
                    if let Some(saved) = &d.personal {
                        d.colors = saved.clone();
                    }
                    self.custom_theme = true;
                }
            }
            Msg::Apply => {
                if self.custom_theme
                    && let Some(d) = &mut self.draft
                    && d.theme().is_some()
                {
                    let mut next = d.clone();
                    next.personal = Some(next.colors.clone());
                    match next.save() {
                        Ok(()) => {
                            self.look = next.clone();
                            self.draft = Some(next);
                            self.custom_theme = false;
                            self.status.clear();
                        }
                        Err(e) => self.status = e.to_string(),
                    }
                }
            }
            #[cfg(target_os = "windows")]
            Msg::OpenWindowsSoundSettings => {
                if let Err(error) = std::process::Command::new("explorer.exe")
                    .arg("ms-settings:sound")
                    .spawn()
                {
                    self.status = error.to_string();
                }
            }
            Msg::Autostart(on) => match autostart::set(on) {
                Ok(()) => {
                    self.autostart_enabled = on;
                    self.status.clear();
                }
                Err(e) => self.status = e.to_string(),
            },
            Msg::Automatic(on) => {
                let mut next = self.look.clone();
                next.manual = !on;
                match next.save() {
                    Ok(()) => {
                        self.look = next;
                        if let Some(d) = &mut self.draft {
                            d.manual = !on;
                        }
                        self.status.clear();
                    }
                    Err(e) => self.status = e.to_string(),
                }
            }
            Msg::Language(es) => {
                if es != self.look.es {
                    let mut next = self.look.clone();
                    next.es = es;
                    match next.save() {
                        Ok(()) => {
                            self.look = next;
                            if let Some(d) = &mut self.draft {
                                d.es = es;
                            }
                            self.status.clear();
                        }
                        Err(e) => self.status = e.to_string(),
                    }
                }
            }
            Msg::Style(i) => {
                if self.draft.is_some()
                    && !self.custom_theme
                    && let Some((_, colors)) = STYLES.get(i)
                {
                    let mut next = self.look.clone();
                    next.colors = colors.map(String::from);
                    if next == self.look {
                        return;
                    }
                    match next.save() {
                        Ok(()) => {
                            self.look = next.clone();
                            self.draft = Some(next);
                            self.status.clear();
                        }
                        Err(e) => self.status = e.to_string(),
                    }
                }
            }
            Msg::ResetCustom => {
                if self.custom_theme
                    && let Some(d) = &mut self.draft
                {
                    d.colors = STYLES[0].1.map(String::from);
                }
            }
            Msg::Color(i, v) => {
                if let Some(d) = &mut self.draft {
                    d.colors[i] = v.chars().take(7).collect();
                    self.custom_theme = true;
                }
            }
            Msg::Tick => {
                let mut routed_output = None;
                if let Some(events) = &self.route_events {
                    for event in events.try_iter() {
                        match event {
                            routing::Event::Output(next) => routed_output = Some(next),
                            routing::Event::Devices(devices) => self.routed_devices = devices,
                            #[cfg(target_os = "windows")]
                            routing::Event::WindowsSource(source) => {
                                self.status = if self.look.es {
                                    format!(
                                        "Selecciona {source} como salida de Windows o del reproductor"
                                    )
                                } else {
                                    format!("Select {source} as Windows or player output")
                                };
                            }
                            #[cfg(target_os = "linux")]
                            routing::Event::Manual => {
                                self.status = if self.look.es {
                                    "Elige SoundAven como salida del reproductor"
                                } else {
                                    "Choose SoundAven as your player's output"
                                }
                                .into()
                            }
                        }
                    }
                }

                if let Some(next) = routed_output {
                    self.observe_routed_output(next);
                }
                let now = Instant::now();
                if self.meter.take_limit() {
                    self.limit_seen = Some(now);
                } else if self
                    .limit_seen
                    .is_some_and(|seen| !recent_signal(seen, now))
                {
                    self.limit_seen = None;
                }
                let raw_peak = f32::from_bits(self.meter.peak.swap(0, Ordering::Relaxed));
                if self.showing_meter() {
                    let before = self.cursor;
                    let (bands, rms) = self.meter.read(&mut self.cursor);
                    self.levels
                        .observe(now, raw_peak, (before != self.cursor).then_some(rms));
                    for (v, next) in self.bands.iter_mut().zip(bands) {
                        *v = next.max(
                            *v * if self.levels.signal_seen.is_some() {
                                0.75
                            } else {
                                0.65
                            },
                        );
                        if *v < 0.0001 {
                            *v = 0.;
                        }
                    }
                } else {
                    self.levels.observe(now, raw_peak, None);
                }
                if self.worker.as_ref().is_some_and(|w| w.1.is_finished()) {
                    self.stop()
                }
            }
            Msg::Device(d) => {
                self.manual_output = Some(d.clone());
                self.device = Some(d);
            }
            Msg::RouteDevice(d) => {
                if let Some((tx, _)) = &self.worker {
                    tx.set_output(Some(d.name.clone()));
                    self.manual_output = Some(d.name);
                }
            }
            Msg::RouteAutomatic => {
                if let Some((tx, _)) = &self.worker {
                    tx.set_output(None);
                    self.manual_output = None;
                }
            }
            Msg::Refresh => self.update(Msg::Outputs(audio::devices())),
            Msg::Scan => {}
            Msg::Outputs(result) => {
                self.scanning = false;
                if self.worker.is_some() {
                    return;
                }
                match result {
                    Ok(d) => {
                        if self.scan_error.take().as_deref() == Some(self.status.as_str()) {
                            self.status.clear();
                        }
                        if !self.device.as_ref().is_some_and(|v| d.contains(v)) {
                            self.device = d.first().cloned();
                        }
                        self.devices = d;
                    }
                    Err(e) => {
                        self.scan_error = Some(e.clone());
                        self.status = e;
                        self.devices.clear();
                        self.device = None;
                    }
                }
            }
            Msg::Toggle => {
                self.startup_pending = false;
                if let Some((tx, _)) = &self.worker {
                    // A power toggle is a dry/wet transition, not a graph
                    // teardown. The player remains on the same audio endpoint.
                    self.effects_off = !self.effects_off;
                    tx.set(self.processing_settings());
                    self.limit_seen = None;
                } else if let Some(d) = self.device.clone() {
                    self.start_audio(d);
                }
            }
            Msg::ToggleEqSpectrum => self.hide_eq_spectrum = !self.hide_eq_spectrum,
            Msg::BandStroke(count, from, to) => {
                if count == self.s.gain.len() {
                    let mut next = self.s;
                    plot::apply_stroke(&mut next.gain, from, to);
                    self.update(Msg::Set(next));
                }
            }
            Msg::Set(s) if s == self.s => {}
            Msg::Set(s) => {
                for (old, new) in self.remembered.iter_mut().zip(self.s.fx) {
                    if new != 0 {
                        *old = new
                    }
                }
                self.s = s;
                self.status.clear();
                if let Some((tx, _)) = &self.worker {
                    tx.set(self.processing_settings());
                }
            }
            Msg::Save => {
                if self.can_remember_session() {
                    self.save_session();
                }
            }
            Msg::UndoEdits => {
                if self.has_audio_edits() {
                    self.update(Msg::Set(self.saved_s));
                }
            }
            Msg::Load => match std::fs::read(path())
                .ok()
                .and_then(|v| serde_json::from_slice::<Settings>(&v).ok())
                .filter(Settings::valid)
            {
                Some(s) => {
                    self.update(Msg::Set(s));
                    self.saved_s = s;
                    self.session_s = s;
                    // An explicitly remembered session always wins on
                    // launch. Auto profiles are for subsequent real
                    // output changes, not the first announcement.
                    self.restore_saved_on_first_route = true;
                    self.selected = self
                        .bank
                        .iter()
                        .find(|(_, v)| **v == s)
                        .map(|(k, _)| k.clone());
                    self.name = self
                        .selected
                        .clone()
                        .filter(|n| !profiles::is_factory(n))
                        .unwrap_or_default();
                }
                None => self.status = "Invalid profile".into(),
            },
        }
    }
    fn take_startup_device(&mut self) -> Option<String> {
        if !self.startup_pending || self.worker.is_some() || self.pending_close.is_some() {
            return None;
        }
        let device = self.device.clone()?;
        self.startup_pending = false;
        Some(device)
    }

    fn start_audio(&mut self, device: String) {
        if self.worker.is_some() {
            return;
        }
        self.effects_off = false;
        let (tx, rx) = audio::controls(self.processing_settings());
        if let Some(output) = &self.manual_output {
            tx.set_output(Some(output.clone()));
        }
        let meter = self.meter.clone();
        self.status.clear();
        let (events, receiver) = mpsc::channel();
        self.route_events = Some(receiver);
        let automatic = !self.look.manual;
        self.worker = Some((
            tx,
            thread::spawn(move || audio::run(&device, rx, meter, Some((events, automatic)))),
        ));
    }
    fn save_session(&mut self) -> bool {
        let p = path();
        let tmp = p.with_extension("tmp");
        match std::fs::create_dir_all(p.parent().unwrap())
            .and_then(|_| std::fs::write(&tmp, serde_json::to_vec(&self.s)?))
            .and_then(|_| std::fs::rename(tmp, p))
        {
            Ok(()) => {
                self.saved_s = self.s;
                self.session_s = self.s;
                self.status = if self.look.es {
                    "Ajustes guardados para el próximo inicio"
                } else {
                    "Settings saved for next launch"
                }
                .into();
                true
            }
            Err(e) => {
                self.status = e.to_string();
                false
            }
        }
    }
    fn request_close(&mut self, intent: CloseIntent) -> Task<Msg> {
        self.profile_picker = None;
        if self.pending_close.is_some() {
            return Task::none();
        }
        if self.s != self.saved_s {
            self.pending_close = Some(intent);
            self.close_error = None;
            if self.window.is_none() || self.minimized {
                return self.show();
            }
            return Task::none();
        }
        self.finish_close(intent)
    }
    fn finish_close(&mut self, intent: CloseIntent) -> Task<Msg> {
        self.pending_close = None;
        self.close_error = None;
        match intent {
            CloseIntent::Hide if self.tray_ready => {
                self.minimized = false;
                self.window
                    .take()
                    .map(window::close)
                    .unwrap_or_else(Task::none)
            }
            _ => {
                self.stop();
                iced::exit()
            }
        }
    }
    fn decide_close(&mut self, choice: CloseChoice) -> Task<Msg> {
        let Some(intent) = self.pending_close else {
            return Task::none();
        };
        match choice {
            CloseChoice::Cancel => {
                self.pending_close = None;
                self.close_error = None;
                Task::none()
            }
            CloseChoice::Save => {
                if self.save_session() {
                    self.finish_close(intent)
                } else {
                    self.close_error = Some(self.status.clone());
                    Task::none()
                }
            }
            CloseChoice::Discard => {
                self.update(Msg::Set(self.saved_s));
                self.finish_close(intent)
            }
        }
    }
    fn show(&mut self) -> Task<Msg> {
        // Wayland has no xdg_toplevel.unset_minimized. Recreate only the surface.
        self.menu_open = false;
        self.background_since = None;
        let old = if std::mem::take(&mut self.minimized)
            && std::env::var_os("WAYLAND_DISPLAY").is_some()
        {
            self.window.take()
        } else {
            None
        };
        if let Some(id) = self.window {
            return Task::batch([window::minimize(id, false), window::gain_focus(id)]);
        }
        let (id, task) = window::open(window::Settings {
            exit_on_close_request: false,
            decorations: false,
            icon: window::icon::from_rgba(brand::rgba(64), 64, 64).ok(),
            size: iced::Size::new(1000., 700.),
            min_size: Some(iced::Size::new(940., 580.)),
            ..Default::default()
        });
        self.window = Some(id);
        Task::batch([old.map(window::close).unwrap_or_default(), task.discard()])
    }
    fn tray_state(&self) -> tray::State {
        tray::State {
            es: self.look.es,
            active: self.effects_active(),
            bypass: self.s.bypass,
        }
    }
    fn boot(background: bool, request: std::path::PathBuf) -> (Self, Task<Msg>) {
        let mut app = Self::new();
        let (updates, tray) = tray::start(app.tray_state());
        app.updates = Some(updates);
        app.scanning = true;
        let scan = Task::perform(async { audio::devices() }, Msg::Outputs);
        app.instance_request = Some(request);
        let window = if background {
            app.background_since = Some(Instant::now());
            Task::none()
        } else {
            app.show()
        };
        let task = Task::batch([window, tray, scan]);
        (app, task)
    }
    fn dispatch(&mut self, m: Msg) -> Task<Msg> {
        use tray::Event;
        if self.profile_dialog && matches!(m, Msg::Window(Win::Close) | Msg::Tray(Event::Quit)) {
            self.status = if self.look.es {
                "Cierra el selector de archivos primero"
            } else {
                "Close the file picker first"
            }
            .into();
            return Task::none();
        }
        if let Msg::CloseChoice(choice) = m {
            return self.decide_close(choice);
        }
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        let media_update = matches!(&m, Msg::Media(_));
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        let media_update = false;
        if self.pending_close.is_some()
            && !media_update
            && !matches!(
                m,
                Msg::Tick
                    | Msg::Resized(_)
                    | Msg::Focused(_)
                    | Msg::Outputs(_)
                    | Msg::SessionPoll
                    | Msg::ProfileTransfer(_)
                    | Msg::Tray(Event::Ready | Event::Lost | Event::Show)
            )
        {
            return Task::none();
        }
        let before = self.tray_state();
        let had_worker = self.worker.is_some();
        match m {
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            Msg::Seek(generation) if generation == self.media_generation => {
                if let (Some(player), Some(seconds)) = (&self.player, self.scrub.take()) {
                    return player.seek(seconds);
                }
            }
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            Msg::MediaAction(action) => {
                return self
                    .player
                    .as_ref()
                    .map(|p| p.command(action))
                    .unwrap_or_default();
            }
            Msg::OpenProfilePicker if !self.profile_dialog && self.draft.is_none() => {
                self.update(Msg::OpenProfilePicker);
                return iced::widget::operation::focus(PROFILE_SEARCH_ID);
            }
            Msg::OpenProfilePicker => return Task::none(),
            Msg::ImportProfile | Msg::ExportProfile if !self.profile_dialog => {
                self.profile_dialog = true;
                let importing = matches!(m, Msg::ImportProfile);
                let spanish = self.look.es;
                let settings = self.s;
                let name = if !self.name.trim().is_empty() {
                    self.name.trim().to_owned()
                } else if let Some(selected) = &self.selected {
                    selected.clone()
                } else {
                    "SoundAven".into()
                };
                return Task::perform(
                    async move {
                        let title = match (importing, spanish) {
                            (true, true) => "Importar perfil de SoundAven",
                            (true, false) => "Import SoundAven preset",
                            (false, true) => "Exportar perfil de SoundAven",
                            (false, false) => "Export SoundAven preset",
                        };
                        let dialog = rfd::AsyncFileDialog::new()
                            .set_title(title)
                            .add_filter("SoundAven JSON", &["json"]);
                        let result = if importing {
                            if let Some(file) = dialog.pick_file().await {
                                profiles::import_file(file.path())
                            } else {
                                Ok(profiles::Transfer::Cancelled)
                            }
                        } else if let Some(file) = dialog
                            .set_file_name("soundaven-profile.json")
                            .save_file()
                            .await
                        {
                            profiles::export_file(file.path(), name, settings)
                        } else {
                            Ok(profiles::Transfer::Cancelled)
                        };
                        result.map_err(|e| e.to_string())
                    },
                    Msg::ProfileTransfer,
                );
            }
            Msg::ImportProfile | Msg::ExportProfile => return Task::none(),

            Msg::Scan | Msg::Refresh if !self.scanning => {
                self.scanning = true;
                return Task::perform(async { audio::devices() }, Msg::Outputs);
            }
            Msg::Refresh => return Task::none(),
            Msg::Outputs(result) => {
                self.update(Msg::Outputs(result));
                if let Some(device) = self.take_startup_device() {
                    self.start_audio(device);
                }
            }
            Msg::Focused(id) if self.window == Some(id) => self.minimized = false,
            Msg::SessionPoll => {
                if let Some(request) = self
                    .instance_request
                    .as_deref()
                    .and_then(instance::take_request)
                {
                    if request == instance::Request::Settings {
                        self.update(Msg::Open);
                    }
                    return self.show();
                }
                // A desktop without a working notification area must not hide
                // the only way to control the equalizer indefinitely.
                if !self.tray_ready
                    && self
                        .background_since
                        .is_some_and(|t| t.elapsed() >= Duration::from_secs(5))
                {
                    return self.show();
                }
            }
            Msg::Tray(Event::Ready) => {
                self.tray_ready = true;
                self.background_since = None;
            }
            Msg::Tray(Event::Lost) => {
                self.tray_ready = false;
                if self.window.is_none() {
                    return self.show();
                }
            }
            Msg::Tray(Event::Show) => return self.show(),
            Msg::Tray(Event::Toggle) => self.update(Msg::Toggle),
            Msg::Tray(Event::Bypass) => self.update(Msg::Set(Settings {
                bypass: !self.s.bypass,
                ..self.s
            })),
            Msg::Tray(Event::Quit) => return self.request_close(CloseIntent::Quit),
            Msg::Window(w) => {
                let Some(id) = self.window else {
                    return Task::none();
                };
                return match w {
                    Win::Close => self.request_close(if self.tray_ready {
                        CloseIntent::Hide
                    } else {
                        CloseIntent::Quit
                    }),
                    Win::Min => {
                        self.minimized = true;
                        window::minimize(id, true)
                    }
                    Win::Max => window::toggle_maximize(id),
                    Win::Drag => window::drag(id),
                };
            }
            msg => self.update(msg),
        }
        let state = self.tray_state();
        if before != state
            && let Some(tx) = &self.updates
        {
            let _ = tx.unbounded_send(state);
        }
        if self.window.is_none() && had_worker && self.worker.is_none() && !self.status.is_empty() {
            return self.show();
        }

        Task::none()
    }
    fn view(&self, _id: window::Id) -> Element<'_, Msg> {
        let control = |label: &'static str, w| {
            button(text(label).size(19).center().width(24))
                .padding([4, 5])
                .style(button::text)
                .on_press(Msg::Window(w))
        };
        let active = self.effects_active();
        let power = button(canvas(plot::Power(active)).width(24).height(24))
            .padding(8)
            .style(move |t: &Theme, status| {
                let mut style = if active {
                    action(t, status)
                } else {
                    soft(t, status)
                };
                style.border = iced::Border::default()
                    .rounded(20)
                    .width(1.)
                    .color(t.palette().primary.scale_alpha(0.65));
                style.shadow = Default::default();
                style
            })
            .on_press_maybe(
                (self.worker.is_some() || self.device.is_some() || self.startup_pending)
                    .then_some(Msg::Toggle),
            );
        let bar = row![
            tooltip(
                control("×", Win::Close),
                text(match (self.tray_ready, self.look.es) {
                    (true, true) => "Ocultar en la bandeja",
                    (true, false) => "Hide in tray",
                    (false, true) => "Salir",
                    _ => "Quit",
                })
                .size(13),
                tooltip::Position::Bottom
            )
            .style(container::rounded_box),
            control("−", Win::Min),
            control("□", Win::Max),
            container(rule::vertical(1)).height(20),
            mouse_area(
                container(
                    row![
                        canvas(brand::Mark(None)).width(28).height(28),
                        text("SoundAven").size(19).color(self.palette().text)
                    ]
                    .spacing(10)
                )
                .padding(10)
                .width(Fill)
            )
            .on_press(Msg::Window(Win::Drag))
            .on_double_click(Msg::Window(Win::Max)),
            tooltip(
                power,
                text(match (self.look.es, active) {
                    (true, true) => "Desactivar efectos (mantener audio)",
                    (true, false) => "Activar efectos",
                    (false, true) => "Disable effects (keep audio playing)",
                    (false, false) => "Enable effects",
                })
                .size(13),
                tooltip::Position::Left
            )
            .style(container::rounded_box)
            .gap(6),
            Space::new().width(12),
            button(if self.draft.is_some() {
                if self.look.es { "Volver" } else { "Back" }
            } else if self.look.es {
                "Configuración"
            } else {
                "Settings"
            })
            .style(soft)
            .padding([7, 15])
            .on_press(if self.draft.is_some() {
                Msg::Cancel
            } else {
                Msg::Open
            })
        ]
        .align_y(Center)
        .padding([8, 14]);
        // Only theme previews need a full-window background in the damage
        // history. Keep the mixer's spectrum updates local to its panel.
        let preview = self.draft.is_some();
        let base: Element<'_, Msg> = container(column![bar, rule::horizontal(1), self.body()])
            .width(Fill)
            .height(Fill)
            .style(move |t: &Theme| {
                if preview {
                    container::background(t.palette().background)
                } else {
                    container::Style::default()
                }
            })
            .into();
        if let Some(intent) = self.pending_close {
            let t = |en, es| if self.look.es { es } else { en };
            let description = match intent {
                CloseIntent::Hide => t(
                    "Your audio adjustments have not been saved. Save them, discard them, or keep editing before hiding the window.",
                    "No has guardado tus ajustes de audio. Guárdalos, descártalos o sigue editando antes de ocultar la ventana.",
                ),
                CloseIntent::Quit => t(
                    "Your audio adjustments have not been saved. Do you want to save them before exiting?",
                    "No has guardado tus ajustes de audio. ¿Quieres guardarlos antes de salir?",
                ),
            };
            let dialog = container(
                column![
                    text(t("Unsaved changes", "Cambios sin guardar")).size(23),
                    text(description).size(15),
                    self.close_error.as_ref().map(|error| text(format!(
                        "{}: {error}",
                        t("Could not save", "No se pudo guardar")
                    ))
                    .size(13)),
                    row![
                        button(t("Keep editing", "Seguir editando"))
                            .style(soft)
                            .padding([9, 12])
                            .on_press(Msg::CloseChoice(CloseChoice::Cancel)),
                        Space::new().width(Fill),
                        button(t("Discard", "Descartar"))
                            .style(soft)
                            .padding([9, 12])
                            .on_press(Msg::CloseChoice(CloseChoice::Discard)),
                        button(t("Save session", "Guardar sesión"))
                            .style(action)
                            .padding([9, 12])
                            .on_press(Msg::CloseChoice(CloseChoice::Save))
                    ]
                    .spacing(8)
                    .align_y(Center)
                ]
                .spacing(18),
            )
            .width(510)
            .padding(22)
            .style(|theme: &Theme| container::Style {
                background: Some(theme.palette().background.into()),
                border: iced::Border::default()
                    .rounded(14)
                    .width(1.)
                    .color(theme.palette().text.scale_alpha(0.24)),
                ..Default::default()
            });
            stack![
                base,
                opaque(
                    container(dialog)
                        .center(Fill)
                        .style(|_| container::background(iced::Color::BLACK.scale_alpha(0.60)))
                )
            ]
            .into()
        } else if let Some(query) = &self.profile_picker {
            // The renderer's transient dropdown damage tracking can leave
            // rows behind when filtering. Use a fixed-size, opaque panel;
            // results change inside a scroll viewport, not an overlay menu.
            stack![
                base,
                opaque(
                    container(self.profile_picker_view(query))
                        .center(Fill)
                        .style(|_| container::background(iced::Color::BLACK.scale_alpha(0.60)))
                )
            ]
            .into()
        } else {
            base
        }
    }

    fn profile_picker_view(&self, query: &str) -> Element<'_, Msg> {
        let t = |en, es| if self.look.es { es } else { en };
        let choices = self.names.get_or_init(|| profile_choices(&self.bank));
        let matches = matching_profiles(choices, query);
        let count = matches.len();
        let mut results = Column::new().spacing(4);
        let mut category = None;
        for entry in matches {
            if category != Some(entry.personal) {
                category = Some(entry.personal);
                results = results.push(
                    container(
                        text(if entry.personal {
                            t("YOUR PRESETS", "TUS PERFILES")
                        } else {
                            t("INCLUDED PRESETS", "PERFILES INCLUIDOS")
                        })
                        .size(11)
                        .color(self.palette().text.scale_alpha(0.72)),
                    )
                    .padding([8, 6]),
                );
            }
            let selected = self.selected.as_deref() == Some(entry.name.as_str())
                && self.bank.get(&entry.name) == Some(&self.s);
            let choose = button(
                row![
                    text(entry.to_string()).size(14).width(Fill),
                    selected.then(|| text("✓").size(14).color(self.palette().primary))
                ]
                .align_y(Center)
                .spacing(8),
            )
            .width(Fill)
            .padding([9, 12])
            .style(move |theme: &Theme, status| {
                let palette = theme.palette();
                let hovered = status == button::Status::Hovered;
                button::Style {
                    background: Some(
                        if selected {
                            palette.primary.scale_alpha(0.12)
                        } else if hovered {
                            palette.text.scale_alpha(0.085)
                        } else {
                            theme.extended_palette().background.weak.color
                        }
                        .into(),
                    ),
                    text_color: palette.text,
                    border: iced::Border::default()
                        .rounded(8)
                        .width(1.)
                        .color(if selected {
                            palette.primary
                        } else {
                            palette.text.scale_alpha(0.08)
                        }),
                    ..Default::default()
                }
            })
            .on_press(Msg::ChooseProfile(entry.name.clone()));
            let mut row = Row::new().spacing(6).align_y(Center).push(choose);
            if entry.personal {
                row = row.push(
                    tooltip(
                        button(canvas(plot::TrashIcon).width(17).height(17))
                            .padding(8)
                            .style(|theme: &Theme, status| button::Style {
                                background: Some(
                                    theme
                                        .palette()
                                        .text
                                        .scale_alpha(if status == button::Status::Hovered {
                                            0.12
                                        } else {
                                            0.045
                                        })
                                        .into(),
                                ),
                                border: iced::Border::default().rounded(8),
                                text_color: theme.palette().text,
                                ..Default::default()
                            })
                            .on_press(Msg::RequestDeleteProfile(entry.name.clone())),
                        text(t("Delete preset", "Eliminar perfil")),
                        tooltip::Position::Top,
                    )
                    .style(container::rounded_box),
                );
            } else {
                row = row.push(Space::new().width(33));
            }
            results = results.push(row);
        }
        if count == 0 {
            results = results.push(
                container(text(t("No matching presets", "No hay perfiles que coincidan")).size(14))
                    .padding(14),
            );
        }
        container(
            column![
                row![
                    text(t("Choose a preset", "Elegir perfil"))
                        .size(21)
                        .width(Fill),
                    button(text("×").size(20))
                        .style(soft)
                        .padding([3, 12])
                        .on_press(Msg::CloseProfilePicker)
                ]
                .align_y(Center),
                text_input(t("Search by name…", "Buscar por nombre…"), query)
                    .id(PROFILE_SEARCH_ID)
                    .padding(11)
                    .size(16)
                    .on_input(Msg::ProfileSearch)
                    .on_submit(Msg::ProfileSearchSubmit),
                text(format!("{}: {count}", t("Results", "Resultados")))
                    .size(12)
                    .color(self.palette().text.scale_alpha(0.75)),
                self.delete_profile.as_ref().map(|name| container(
                    column![
                        text(format!(
                            "{} «{}»?",
                            t("Delete preset", "¿Eliminar perfil"),
                            name
                        ))
                        .size(14),
                        row![
                            button(t("Cancel", "Cancelar"))
                                .style(soft)
                                .on_press(Msg::CancelDeleteProfile),
                            button(t("Delete", "Eliminar"))
                                .style(button::danger)
                                .on_press(Msg::ConfirmDeleteProfile)
                        ]
                        .spacing(8)
                    ]
                    .spacing(8)
                )
                .padding(9)
                .width(Fill)
                .style(container::rounded_box)),
                scrollable(results)
                    .direction(scrollable::Direction::Vertical(
                        scrollable::Scrollbar::new()
                            .width(5)
                            .scroller_width(5)
                            .spacing(8)
                    ))
                    .height(iced::Length::Fixed(300.))
                    .width(Fill),
                (!self.status.is_empty()).then(|| text(&self.status).size(12)),
                row![
                    text(t("★ Personal presets", "★ Perfiles personales"))
                        .size(12)
                        .width(Fill),
                    button(t("Cancel", "Cancelar"))
                        .style(soft)
                        .on_press(Msg::CloseProfilePicker)
                ]
                .align_y(Center)
            ]
            .spacing(10),
        )
        .width(460)
        .padding(18)
        .style(|theme| container::Style {
            background: Some(theme.palette().background.into()),
            border: iced::Border::default()
                .rounded(14)
                .width(1.)
                .color(theme.palette().text.scale_alpha(0.24)),
            ..Default::default()
        })
        .into()
    }
    fn palette(&self) -> iced::theme::Palette {
        self.theme().palette()
    }
    fn body(&self) -> Element<'_, Msg> {
        let t = |en, es| {
            if self.draft.as_ref().unwrap_or(&self.look).es {
                es
            } else {
                en
            }
        };
        if let Some(d) = &self.draft {
            return settings_ui::view(self, d);
        }
        let s = self.s;
        let compact = self.height > 0. && self.height < 655.;
        let active = self.worker.is_some();
        let device: Element<'_, Msg> = if active {
            let mut association = Row::new().spacing(6).align_y(Center);
            if let Some(output) = &self.routed {
                let assigned = self.device_profiles.get(output);
                let current_profile = self.bindable_profile();
                if let Some(profile) = assigned {
                    let label = if self.bank.contains_key(profile) {
                        format!("{}: {profile}", t("Auto profile", "Perfil automático"))
                    } else {
                        t(
                            "Auto profile unavailable",
                            "Perfil automático no disponible",
                        )
                        .to_owned()
                    };
                    association = association.push(text(label).size(12)).push(
                        button(text(t("Remove", "Quitar")).size(12))
                            .style(soft)
                            .on_press(Msg::UnbindDeviceProfile),
                    );
                }
                if current_profile.is_some() && current_profile != assigned {
                    association = association.push(
                        button(
                            text(t(
                                "Use profile for this output",
                                "Usar perfil en esta salida",
                            ))
                            .size(12),
                        )
                        .style(soft)
                        .on_press(Msg::BindDeviceProfile),
                    );
                }
            }
            let selected = self
                .routed_devices
                .iter()
                .find(|d| Some(&d.name) == self.routed.as_ref());
            let mut details = column![
                row![
                    selector(
                        &self.routed_devices,
                        selected,
                        t("Waiting for output…", "Esperando la salida…"),
                        Msg::RouteDevice
                    ),
                    button(text(t("Auto", "Auto")).size(12))
                        .style(soft)
                        .on_press_maybe(
                            self.manual_output.is_some().then_some(Msg::RouteAutomatic)
                        )
                ]
                .spacing(6)
                .align_y(Center),
                text(if self.effects_off {
                    t(
                        "Effects off · original audio",
                        "Efectos apagados · audio original",
                    )
                } else if s.bypass {
                    t("Bypass · original audio", "Bypass · audio original")
                } else if self.levels.signal_seen.is_some() {
                    t("Processing audio", "Procesando audio")
                } else {
                    t("Waiting for audio", "Esperando audio")
                })
                .color(self.palette().primary)
                .size(12)
            ]
            .spacing(3);
            details = details.push(association);
            if self.device_profile_error {
                details = details.push(
                    text(t(
                        "Could not read or save output profiles",
                        "No se pudieron leer o guardar los perfiles por salida",
                    ))
                    .size(12),
                );
            }
            details.into()
        } else {
            row![
                selector(
                    &self.devices,
                    self.device.as_ref(),
                    t("Output", "Salida"),
                    Msg::Device
                ),
                button(t("Refresh", "Actualizar"))
                    .style(soft)
                    .on_press(Msg::Refresh)
            ]
            .spacing(8)
            .into()
        };
        let mut fx = Column::new().spacing(if compact { 4 } else { 10 });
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
                t(
                    "Stereo room reflections and concert-hall tail",
                    "Reflejos estéreo y reverberación de sala",
                ),
                t(
                    "Widen the stereo image while preserving the center",
                    "Amplía el estéreo y conserva el centro",
                ),
                t(
                    "Lift quiet passages and control loud peaks",
                    "Eleva pasajes suaves y controla picos fuertes",
                ),
                t("Boost around 85 Hz", "Refuerzo alrededor de 85 Hz"),
            ][i];
            let recalled = if self.remembered[i] > 0 {
                self.remembered[i]
            } else {
                25
            };
            fx = fx.push(
                column![
                    row![
                        tooltip(
                            checkbox(s.fx[i] > 0)
                                .size(13)
                                .label(name)
                                .text_size(14)
                                .on_toggle(move |on| {
                                    let mut p = s;
                                    p.fx[i] = if on { recalled } else { 0 };
                                    Msg::Set(p)
                                }),
                            text(hint).size(14),
                            tooltip::Position::Top
                        )
                        .style(container::rounded_box),
                        Space::new().width(Fill),
                        button(text(format!("{}%", s.fx[i])).size(12))
                            .padding([2, 4])
                            .style(button::text)
                            .on_press(Msg::Set({
                                let mut p = s;
                                p.fx[i] = 0;
                                p
                            }))
                    ]
                    .align_y(Center),
                    slider(0..=100, s.fx[i], move |v| {
                        let mut p = s;
                        p.fx[i] = v;
                        Msg::Set(p)
                    })
                    .height(16)
                    .style(|t: &Theme, state| {
                        let mut v = slider::default(t, state).with_circular_handle(6.);
                        let c = t.palette().primary;
                        v.handle.border_color = c;
                        v.handle.border_width = 3.;
                        v.handle.background = t.palette().background.into();
                        v.rail.backgrounds = (c.into(), c.scale_alpha(0.24).into());
                        v.rail.width = 2.;
                        v
                    })
                ]
                .spacing(3),
            );
        }
        let bars = canvas(plot::Spectrum(self.bands)).width(Fill).height(Fill);
        let name = self.name.trim();
        let can_save = self.can_store_profile();
        let has_edits = self.has_audio_edits();
        let can_remember = self.can_remember_session();
        let updating = self.bank.contains_key(name) && !profiles::is_factory(name);
        let edit_status = if has_edits {
            t("● Unsaved changes", "● Cambios sin guardar")
        } else if can_remember {
            t(
                "Preset ready · not saved for next launch",
                "Perfil listo · no recordado al iniciar",
            )
        } else {
            t("✓ No unsaved changes", "✓ Sin cambios pendientes")
        };
        let selected = self
            .selected
            .as_deref()
            .filter(|name| self.bank.get(*name) == Some(&s));
        let panel = |t: &Theme| container::Style {
            background: Some(
                if t.extended_palette().is_dark {
                    iced::Color::WHITE.scale_alpha(0.038)
                } else {
                    iced::Color::WHITE.scale_alpha(0.78)
                }
                .into(),
            ),
            border: iced::Border::default()
                .rounded(12)
                .width(1)
                .color(t.palette().text.scale_alpha(0.07)),
            ..Default::default()
        };
        let mut modes = Row::new().spacing(3);
        for n in [10, 15, 31] {
            let current = n == s.gain.len();
            modes = modes.push(
                button(text(n.to_string()).size(14).center().width(26))
                    .padding([5, 6])
                    .style(move |theme, status| {
                        if current {
                            action(theme, status)
                        } else {
                            soft(theme, status)
                        }
                    })
                    .on_press(Msg::Bands(n)),
            );
        }
        column![
            row![
                container(button(row![
                    text("⌕").size(19).color(self.palette().primary),
                    text(selected.map(|name| {
                        if profiles::is_factory(name) { name.to_owned() } else { format!("★ {name}") }
                    }).unwrap_or_else(|| t("Search presets…", "Buscar perfiles…").to_owned()))
                        .size(15).width(Fill),
                    text("▾").color(self.palette().primary).size(15)
                ].align_y(Center).spacing(8))
                    .width(Fill)
                    .padding(10)
                    .style(soft)
                    .on_press(Msg::OpenProfilePicker))
                .width(iced::Length::FillPortion(2)),
                button(t("Import", "Importar"))
                    .style(soft)
                    .padding([8, 10])
                    .on_press_maybe((!self.profile_dialog).then_some(Msg::ImportProfile)),
                button(t("Export", "Exportar"))
                    .style(soft)
                    .padding([8, 10])
                    .on_press_maybe((!self.profile_dialog).then_some(Msg::ExportProfile)),
                container(device).width(iced::Length::FillPortion(3)),
            ]
            .align_y(Center)
            .spacing(14),
            container(
                column![
                    row![
                        text(t("SPECTRUM", "ESPECTRO")).size(12).width(Fill),
                        row![(self.effects_active() && self.limit_seen.is_some() && self.levels.signal_seen.is_some()).then(|| {
                            tooltip(
                                text(t("Limiter active", "Limitador activo")).size(12)
                                    .style(|theme: &Theme| iced::widget::text::Style {
                                        color: Some(theme.extended_palette().danger.strong.color),
                                    }),
                                text(t(
                                    "Output peaks exceeded 0 dBFS and were reduced. Lower preamp for more headroom.",
                                    "El limitador redujo picos por encima de 0 dBFS. Baja la preamplificación para dejar margen.",
                                )).size(12),
                                tooltip::Position::Bottom,
                            ).style(container::rounded_box)
                        })].width(118),
                        text(if active && self.levels.signal_seen.is_some() {
                            format!(
                                "RMS   {:.1}    /    Peak   {:.1} dBFS",
                                spectrum::DisplayLevels::db(self.levels.rms),
                                spectrum::DisplayLevels::db(self.levels.peak)
                            )
                        } else if active {
                            t("Waiting for signal", "Esperando señal").into()
                        } else {
                            t("Engine off", "Motor apagado").into()
                        })
                        .size(13).width(225).align_x(iced::Right)
                    ].spacing(10).align_y(Center),
                    bars,
                    self.media_view()
                ]
                .spacing(4)
            )
            .padding([10, 16])
            .height(iced::Length::FillPortion(1))
            .style(panel),
            row![
                container(fx)
                    .width(200)
                    .height(Fill)
                    .center_y(Fill)
                    .padding([8, 14])
                    .style(panel),
                container(
                    column![
                        row![
                            text(t("Bands", "Bandas")).size(15),
                            modes,
                            button(text(t("Spectrum", "Espectro")).size(12))
                                .style(if self.hide_eq_spectrum { soft } else { action })
                                .padding([5, 8])
                                .on_press(Msg::ToggleEqSpectrum),
                            Space::new().width(Fill),
                            tooltip(
                                text(format!("Pre  {:+} dB", s.pre)).size(14),
                                text(t("Overall gain before EQ; limiter protects loud peaks", "Ganancia global antes del EQ; el limitador protege los picos")).size(12),
                                tooltip::Position::Top
                            ),
                            slider(-12..=12, s.pre, move |pre| Msg::Set(Settings { pre, ..s }))
                                .width(105),
                            button(t("Reset", "Reiniciar"))
                                .style(soft)
                                .on_press(Msg::Set(Settings {
                                    gain: {
                                        let mut g = s.gain;
                                        g.fill(0);
                                        g
                                    },
                                    pre: 0,
                                    peak: 0,
                                    ..s
                                }))
                        ]
                        .spacing(12)
                        .align_y(Center),
                        canvas(plot::Curve(s, if self.hide_eq_spectrum { [0.; spectrum::BANDS] } else { self.bands })).width(Fill).height(Fill)
                    ]
                    .spacing(5)
                )
                .width(Fill)
                .height(Fill)
                .padding([10, 14])
                .style(panel)
            ]
            .spacing(12)
            .height(iced::Length::FillPortion(2)),
            container(
                row![
                    tooltip(
                        text(t("Parametric", "Paramétrico")),
                        text(t("Dashed trace shows this filter only", "La curva punteada muestra solo este filtro")).size(12),
                        tooltip::Position::Top
                    ),
                    text(format!("{} Hz", s.freq)).size(14),
                    slider(0..=1000, freq_to_slider(s.freq), move |position| Msg::Set(Settings {
                        freq: slider_to_freq(position),
                        ..s
                    })),
                    tooltip(
                        text(format!("Q {:.1}", s.q as f32 / 10.)).size(14),
                        text(t("Higher Q = narrower range; gain must be nonzero", "Q alto = rango estrecho; ajusta la ganancia para oírlo")).size(12),
                        tooltip::Position::Top
                    ),
                    slider(2..=100, s.q, move |q| Msg::Set(Settings { q, ..s })),
                    text(format!("{:+} dB", s.peak)).size(14),
                    slider(-12..=12, s.peak, move |peak| Msg::Set(Settings {
                        peak,
                        ..s
                    }))
                ]
                .align_y(Center)
                .spacing(15)
            )
            .padding([10, 14])
            .style(panel),
            row![
                text_input(t("Name your preset", "Nombre de tu perfil"), &self.name)
                    .on_input(Msg::Name)
                    .padding(10),
                tooltip(
                    button(text(if updating {
                        t("Update preset", "Actualizar perfil")
                    } else {
                        t("Save as preset", "Guardar como perfil")
                    }).size(14))
                    .style(move |theme, status| profile_button_style(theme, status, can_save))
                    .padding([8, 10])
                    .on_press_maybe(can_save.then_some(Msg::Store)),
                    text(if updating {
                        t("Replace the named personal preset with these adjustments.", "Reemplaza el perfil personal indicado con estos ajustes.")
                    } else {
                        t("Enter a new name to save these adjustments as a reusable preset.", "Escribe un nombre nuevo para guardar estos ajustes como perfil.")
                    }).size(12),
                    tooltip::Position::Top
                ).style(container::rounded_box),
                tooltip(
                    button(text(t("Remember on launch", "Recordar al iniciar")).size(14))
                        .style(move |theme, status| profile_button_style(theme, status, can_remember && !can_save))
                        .padding([8, 10])
                        .on_press_maybe(can_remember.then_some(Msg::Save)),
                    text(t(
                        "Use these settings next time you open SoundAven, without replacing a preset.",
                        "Usa estos ajustes al volver a abrir SoundAven, sin reemplazar un perfil."
                    )).size(12),
                    tooltip::Position::Top
                ).style(container::rounded_box),
                tooltip(
                    button(text(t("Undo changes", "Deshacer cambios")).size(14))
                        .style(|theme, status| profile_button_style(theme, status, false))
                        .padding([8, 10])
                        .on_press_maybe(has_edits.then_some(Msg::UndoEdits)),
                    text(t("Return to the last selected or saved settings.", "Vuelve a los últimos ajustes seleccionados o guardados.")).size(12),
                    tooltip::Position::Top
                ).style(container::rounded_box),
                checkbox(s.bypass)
                    .label("Bypass")
                    .on_toggle(move |bypass| Msg::Set(Settings { bypass, ..s }))
            ]
            .align_y(Center)
            .spacing(12),
            row![
                text(edit_status).size(12).color(if has_edits {
                    self.palette().primary
                } else {
                    self.palette().text.scale_alpha(0.75)
                }),
                Space::new().width(Fill),
                text(&self.status).size(12)
            ].align_y(Center).spacing(8).height(17)
        ]
        .height(Fill)
        .spacing(if compact { 6 } else { 10 })
        .padding([10, 16])
        .into()
    }
}
// All built-in palettes use lightweight, static previews. No canvas or live
// spectrum is instantiated inside the scrollable gallery.
fn palette_tile(
    name: &'static str,
    bg: iced::Color,
    fg: iced::Color,
    accent: iced::Color,
    selected: bool,
) -> Button<'static, Msg> {
    // Use native quads and paragraph caching instead of a canvas per tile.
    // The software renderer can scroll these without replaying vector paths.
    let mut swatches = Row::new().spacing(4);
    for color in [accent, fg, accent.scale_alpha(0.45)] {
        swatches = swatches.push(container(Space::new()).width(Fill).height(6).style(
            move |_: &Theme| container::Style {
                background: Some(color.into()),
                border: iced::Border::default().rounded(3),
                ..Default::default()
            },
        ));
    }
    let sample = container(column![
        row![
            text("SoundAven").size(12).color(fg),
            Space::new().width(Fill),
            text("EQ").size(11).color(accent)
        ]
        .height(18)
        .align_y(Center),
        Space::new().height(18),
        swatches
    ])
    .padding([8, 10])
    .width(Fill)
    .height(64)
    .style(move |_: &Theme| container::Style {
        background: Some(bg.into()),
        border: iced::Border::default().rounded(7),
        ..Default::default()
    });
    button(
        column![
            sample,
            row![
                text(name).size(13).wrapping(text::Wrapping::None),
                Space::new().width(Fill),
                selected.then(|| text("✓").size(13)),
            ]
            .align_y(Center),
        ]
        .spacing(5),
    )
    .padding(4)
    .width(Fill)
    .height(94)
    .style(move |theme, status| {
        let palette = theme.palette();
        button::Style {
            background: (status == button::Status::Hovered)
                .then(|| palette.text.scale_alpha(0.035).into()),
            text_color: palette.text,
            border: iced::Border::default()
                .rounded(9)
                .width(if selected { 1.6 } else { 1. })
                .color(if selected {
                    palette.primary
                } else if status == button::Status::Hovered {
                    palette.primary.scale_alpha(0.45)
                } else {
                    palette.text.scale_alpha(0.08)
                }),
            ..Default::default()
        }
    })
}

// A compact miniature of the mixer, not a second running spectrum.
fn theme_preview<'a>(colors: &[&str; 3]) -> Element<'a, Msg> {
    let bg = look::hex(colors[0]).unwrap_or(iced::Color::BLACK);
    let fg = look::hex(colors[1]).unwrap_or(iced::Color::WHITE);
    let accent = look::hex(colors[2]).unwrap_or(fg);
    let mut bars = Row::new().spacing(5).align_y(iced::Bottom);
    for height in [11, 20, 15, 31, 24, 17, 27, 12] {
        bars = bars.push(
            container(Space::new())
                .width(Fill)
                .height(height)
                .style(move |_| container::Style {
                    background: Some(accent.into()),
                    border: iced::Border::default().rounded(3),
                    ..Default::default()
                }),
        );
    }
    container(
        column![
            row![
                canvas(brand::Mark(Some(accent))).width(18).height(18),
                text("SoundAven").color(fg).size(12),
                Space::new().width(Fill),
                text("●").color(accent).size(11)
            ]
            .align_y(Center)
            .spacing(5),
            container(bars).height(32)
        ]
        .spacing(6),
    )
    .width(Fill)
    .padding(8)
    .style(move |_| container::Style {
        background: Some(bg.into()),
        border: iced::Border::default()
            .rounded(7)
            .width(1.)
            .color(fg.scale_alpha(0.18)),
        ..Default::default()
    })
    .into()
}

fn recent_signal(seen: Instant, now: Instant) -> bool {
    now.saturating_duration_since(seen) < Duration::from_millis(750)
}

fn main() -> iced::Result {
    let mut args = std::env::args().skip(1);
    let mode = args.next();
    #[cfg(target_os = "windows")]
    if matches!(
        mode.as_deref(),
        Some(
            "--devices"
                | "--windows-endpoints"
                | "--service"
                | "--register-autostart"
                | "--unregister-autostart"
        )
    ) {
        // The graphical/login launch must never open a console. Preserve
        // inherited pipes for diagnostics, or attach the invoking terminal.
        use windows_sys::Win32::System::Console::{
            ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE,
        };
        unsafe {
            let stdout = GetStdHandle(STD_OUTPUT_HANDLE);
            if stdout.is_null() || stdout == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
                let _ = AttachConsole(ATTACH_PARENT_PROCESS);
            }
        }
    }
    match mode.as_deref() {
        Some("--service") => {
            if let Err(e) = service::serve(args.next()) {
                eprintln!("{e}");
                std::process::exit(1)
            }
            return Ok(());
        }
        #[cfg(target_os = "windows")]
        Some("--windows-endpoints") => {
            match audio::endpoint_report() {
                Ok(list) => {
                    for e in list {
                        println!("{e}");
                    }
                }
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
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
        Some("--register-autostart" | "--unregister-autostart") => {
            if let Err(e) = autostart::set(mode.as_deref() == Some("--register-autostart")) {
                eprintln!("{e}");
                std::process::exit(1);
            }
            return Ok(());
        }
        None | Some("--settings" | "--background") => {}
        _ => {
            eprintln!(
                "timbryx [--settings | --background | --register-autostart | --unregister-autostart | --devices | --service [NODE]]"
            );
            std::process::exit(2)
        }
    }
    let background = mode.as_deref() == Some("--background");
    let activation = if background {
        None
    } else if mode.as_deref() == Some("--settings") {
        Some(instance::Request::Settings)
    } else {
        Some(instance::Request::Show)
    };
    let primary = match instance::acquire(path().parent().unwrap(), activation) {
        Ok(Some(primary)) => primary,
        Ok(None) => return Ok(()),
        Err(error) => {
            eprintln!("SoundAven: {error}");
            std::process::exit(1);
        }
    };
    if !background && let Err(error) = autostart::initialize() {
        eprintln!("SoundAven startup registration: {error}");
    }
    let request = primary.request.clone();
    iced::daemon(
        move || App::boot(background, request.clone()),
        App::dispatch,
        App::view,
    )
    .title("SoundAven")
    .theme(|a: &App, _: window::Id| a.theme().clone())
    .subscription(|app: &App| {
        // Let static menus and theme previews sleep. The audio engine
        // consumes settings independently of the window and meter.
        let meter = if app.worker.is_some() {
            iced::time::every(Duration::from_millis(if app.showing_meter() {
                if app.levels.signal_seen.is_some() {
                    40
                } else {
                    80
                }
            } else {
                500
            }))
            .map(|_| Msg::Tick)
        } else if app.startup_pending
            || (app.window.is_some()
                && !app.minimized
                && app.draft.is_none()
                && !app.menu_open
                && app.profile_picker.is_none())
        {
            iced::time::every(Duration::from_secs(3)).map(|_| Msg::Scan)
        } else {
            iced::Subscription::none()
        };
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        let media = iced::Subscription::batch([
            media::subscription(),
            // Iced changes the hovered slider without a pointer release for these inputs.
            if app.showing_meter() && app.player.is_some() {
                iced::event::listen_with(|event, status, _| {
                    use iced::Event::{Keyboard, Mouse};
                    use iced::keyboard::{Event::KeyPressed, Key, key::Named};
                    (status == iced::event::Status::Captured
                        && matches!(
                            event,
                            Mouse(iced::mouse::Event::WheelScrolled { .. })
                                | Keyboard(KeyPressed {
                                    key: Key::Named(Named::ArrowUp | Named::ArrowDown),
                                    ..
                                })
                        ))
                    .then_some(())
                })
                .with(app.media_generation)
                .map(|(generation, ())| Msg::Seek(generation))
            } else {
                iced::Subscription::none()
            },
            // Audio ticks already refresh the timeline while the engine is running.
            if app.worker.is_none()
                && app.showing_meter()
                && app.player.as_ref().is_some_and(|p| p.advancing())
            {
                iced::time::every(Duration::from_millis(500)).map(|_| Msg::MediaClock)
            } else {
                iced::Subscription::none()
            },
        ]);
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        let media = iced::Subscription::none();
        iced::Subscription::batch([
            meter,
            media,
            iced::time::every(Duration::from_secs(1)).map(|_| Msg::SessionPoll),
            window::events().filter_map(|(id, event)| match event {
                window::Event::Resized(size) => Some(Msg::Resized(size.height)),
                window::Event::Focused => Some(Msg::Focused(id)),
                window::Event::CloseRequested => Some(Msg::Window(Win::Close)),
                _ => None,
            }),
        ])
    })
    .run()
}

#[cfg(test)]
mod ui_perf;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_silence_does_not_flash_the_no_audio_state() {
        let start = Instant::now();
        assert!(recent_signal(start, start + Duration::from_millis(60)));
        assert!(recent_signal(start, start + Duration::from_millis(749)));
        assert!(!recent_signal(start, start + Duration::from_millis(750)));
    }

    #[test]
    fn menu_and_settings_suspend_visuals_only() {
        let mut app = App::default();
        app.window = Some(window::Id::unique());
        app.bank = profiles::factory();
        let (tx, mut rx) = audio::controls(app.s);
        app.worker = Some((tx, thread::spawn(|| Ok(()))));
        app.update(Msg::Menu(true));
        assert!(!app.showing_meter());
        app.update(Msg::Select("Electronic".into()));
        assert!(app.showing_meter());
        assert_eq!(rx.take().unwrap().unwrap(), app.bank["Electronic"]);
        app.update(Msg::Open);
        let old = app.theme().palette();
        app.update(Msg::CustomTheme);
        app.update(Msg::Color(2, "#44E0C7".into()));
        assert_ne!(app.theme().palette(), old);
        assert!(!app.showing_meter());
        app.update(Msg::Cancel);
        assert_eq!(app.theme().palette(), old);
        app.update(Msg::Cancel);
        assert!(app.showing_meter());
        for n in [31, 15, 10, 15, 31] {
            app.update(Msg::Bands(n));
            assert_eq!(rx.take().unwrap().unwrap().gain.len(), n);
            app.update(Msg::Bands(n));
            assert!(rx.take() == Some(None));
        }
    }
    #[test]
    fn theme_gallery_preserves_custom_palette_without_touching_audio() {
        let mut app = App::default();
        let audio = app.s;
        let saved = [
            "#171614".to_string(),
            "#FAF9F5".to_string(),
            "#44E0C7".to_string(),
        ];
        app.look.personal = Some(saved.clone());
        app.update(Msg::Open);
        app.update(Msg::CustomTheme);
        assert_eq!(app.draft.as_ref().unwrap().colors, saved);
        app.update(Msg::Color(2, "#66AAFF".into()));
        app.update(Msg::ResetCustom);
        assert_eq!(
            app.draft.as_ref().unwrap().colors,
            STYLES[0].1.map(String::from)
        );
        app.update(Msg::ThemeGallery);
        assert!(app.all_themes);
        app.update(Msg::AllThemes);
        assert!(!app.all_themes);
        app.update(Msg::AllThemes);
        app.update(Msg::SettingsSection(settings_ui::Section::General));
        assert_eq!(app.settings_section, settings_ui::Section::General);
        app.update(Msg::SettingsSection(settings_ui::Section::Themes));
        app.update(Msg::CustomTheme);
        assert_eq!(app.draft.as_ref().unwrap().colors, saved);
        app.update(Msg::Cancel);
        assert_eq!(app.look.personal.as_ref(), Some(&saved));
        assert_eq!(app.s, audio);
    }
    #[test]
    fn closing_only_prompts_for_unsaved_audio_edits() {
        let mut app = App::default();
        app.bank = profiles::factory();
        app.window = Some(window::Id::unique());
        app.tray_ready = true;
        app.update(Msg::Select("Rock".into()));
        assert_eq!(app.saved_s, app.s);
        let saved = app.s;
        app.update(Msg::Set(Settings { pre: 4, ..saved }));
        let edited = app.s;
        let _ = app.dispatch(Msg::Window(Win::Close));
        assert_eq!(app.pending_close, Some(CloseIntent::Hide));
        assert!(app.window.is_some());
        let _ = app.dispatch(Msg::Set(saved));
        assert_eq!(app.s, edited);
        let _ = app.decide_close(CloseChoice::Cancel);
        assert!(app.pending_close.is_none() && app.window.is_some());
        assert_eq!(app.s, edited);
        let _ = app.request_close(CloseIntent::Hide);
        let _ = app.decide_close(CloseChoice::Discard);
        assert_eq!(app.s, saved);
        assert!(app.pending_close.is_none() && app.window.is_none());
    }

    #[test]
    fn searchable_profile_list_keeps_personal_and_all_factory_names() {
        let mut bank = profiles::factory();
        for i in 0..50 {
            bank.insert(format!("Personal Mix {i:02}"), Settings::default());
        }
        let entries = profile_choices(&bank);
        assert_eq!(entries.len(), 62);
        assert!(entries[..50].iter().all(|entry| entry.personal));
        assert!(entries[50..].iter().all(|entry| !entry.personal));
        assert!(entries.iter().any(|e| e.name == "Electronic"));
        assert_eq!(entries[0].to_string(), "★ Personal Mix 00");
        assert_eq!(matching_profiles(&entries, "eLECTR")[0].name, "Electronic");
        assert_eq!(
            matching_profiles(&entries, "MIX 42")[0].name,
            "Personal Mix 42"
        );
        assert!(matching_profiles(&entries, "not present").is_empty());
        let mut app = App::default();
        app.bank = bank;
        let initial = app.s;
        app.update(Msg::OpenProfilePicker);
        app.update(Msg::ProfileSearch("electr".into()));
        assert_eq!(app.s, initial);
        app.update(Msg::ProfileSearchSubmit);
        assert_eq!(app.selected.as_deref(), Some("Electronic"));
        assert!(app.profile_picker.is_none());
        app.update(Msg::OpenProfilePicker);
        app.update(Msg::ProfileSearch("personal mix".into()));
        app.update(Msg::ProfileSearchSubmit);
        assert!(app.profile_picker.is_some());
        app.update(Msg::CloseProfilePicker);
        assert!(app.profile_picker.is_none());
    }

    #[test]
    fn profile_actions_follow_actual_edits_and_selected_baseline() {
        let mut a = App::default();
        a.bank = profiles::factory();
        assert!(!a.has_audio_edits());
        assert!(!a.can_remember_session());
        assert!(!a.can_store_profile());
        a.update(Msg::Select("Rock".into()));
        let selected = a.s;
        assert!(!a.has_audio_edits());
        assert_eq!(a.can_remember_session(), selected != a.session_s);
        a.update(Msg::Set(Settings {
            pre: -11,
            ..selected
        }));
        assert!(a.has_audio_edits() && a.can_remember_session());
        assert!(!a.can_store_profile());
        a.update(Msg::Name("My Rock".into()));
        assert!(a.can_store_profile());
        a.update(Msg::UndoEdits);
        assert_eq!(a.s, selected);
        assert!(!a.has_audio_edits());
        a.bank.insert("My Rock".into(), selected);
        a.update(Msg::Select("My Rock".into()));
        assert!(!a.can_store_profile());
        a.update(Msg::Set(Settings {
            pre: -11,
            ..selected
        }));
        assert!(a.can_store_profile());
        a.update(Msg::UndoEdits);
        assert!(!a.can_store_profile());
        assert_eq!(a.s, selected);
        a.update(Msg::Name("Rock".into()));
        assert!(!a.can_store_profile());
    }

    #[test]
    fn returning_to_saved_settings_needs_no_exit_prompt() {
        let mut a = App::default();
        let previous = a.s;
        a.update(Msg::Set(Settings { pre: 6, ..previous }));
        a.update(Msg::Set(previous));
        let _ = a.request_close(CloseIntent::Quit);
        assert!(a.pending_close.is_none());
    }
    #[test]
    fn device_profiles_follow_route_events_without_discarding_edits() {
        let (tx, rx) = mpsc::channel();
        let mut a = App::default();
        a.bank = profiles::factory();
        a.device_profiles = device_profiles::Bindings::from([
            ("headphones".into(), "Music".into()),
            ("speakers".into(), "Flat".into()),
            ("missing".into(), "Deleted profile".into()),
        ]);
        a.route_events = Some(rx);
        tx.send(routing::Event::Output(Some("headphones".into())))
            .unwrap();
        a.update(Msg::Tick);
        assert_eq!(a.selected.as_deref(), Some("Music"));
        assert_eq!(a.s, a.saved_s);
        a.update(Msg::Set(Settings { pre: -10, ..a.s }));
        tx.send(routing::Event::Output(Some("speakers".into())))
            .unwrap();
        a.update(Msg::Tick);
        assert_eq!(a.routed.as_deref(), Some("speakers"));
        assert_eq!(a.s.pre, -10);
        assert_ne!(a.s, a.saved_s);
        assert!(
            a.status
                .contains(if a.look.es { "sin guardar" } else { "unsaved" })
        );
        a.update(Msg::Select("Rock".into()));
        tx.send(routing::Event::Output(Some("speakers".into())))
            .unwrap();
        a.update(Msg::Tick);
        assert_eq!(a.selected.as_deref(), Some("Rock"));
        tx.send(routing::Event::Output(Some("missing".into())))
            .unwrap();
        a.update(Msg::Tick);
        assert_eq!(a.selected.as_deref(), Some("Rock"));
        tx.send(routing::Event::Output(Some("speakers".into())))
            .unwrap();
        a.update(Msg::Tick);
        assert_eq!(a.selected.as_deref(), Some("Flat"));
    }

    #[test]
    fn remembered_eq_wins_over_association_on_start_and_power_cycles() {
        let mut a = App::default();
        a.bank = profiles::factory();
        a.device_profiles = device_profiles::Bindings::from([
            ("speakers".into(), "Flat".into()),
            ("headphones".into(), "Music".into()),
        ]);
        let mut remembered = Settings::default();
        remembered.gain = remembered.gain.resized(31);
        remembered.gain[12] = 7;
        remembered.fx = [18, 62, 35, 41, 26];
        remembered.pre = -3;
        a.s = remembered;
        a.saved_s = remembered;
        a.session_s = remembered;
        a.restore_saved_on_first_route = true;
        a.observe_routed_output(Some("speakers".into()));
        assert_eq!(a.s, remembered);
        a.observe_routed_output(None);
        a.observe_routed_output(Some("speakers".into()));
        assert_eq!(a.s, remembered);
        a.manual_output = Some("speakers".into());
        let (controls, _pending) = audio::controls(a.s);
        a.worker = Some((controls, thread::spawn(|| Ok(()))));
        a.stop();
        assert_eq!(a.device.as_deref(), Some("speakers"));
        assert_eq!(a.manual_output.as_deref(), Some("speakers"));
        assert_eq!(a.routed, None);
        a.observe_routed_output(Some("speakers".into()));
        assert_eq!(a.s, remembered);
        a.observe_routed_output(Some("headphones".into()));
        assert_eq!(a.selected.as_deref(), Some("Music"));
        a.observe_routed_output(Some("speakers".into()));
        assert_eq!(a.selected.as_deref(), Some("Flat"));
    }

    #[test]
    fn startup_waits_for_a_real_output_and_only_consumes_once() {
        let mut app = App::default();
        app.startup_pending = true;
        let profile = Settings {
            pre: -3,
            ..Default::default()
        };
        app.update(Msg::Set(profile));
        app.update(Msg::Outputs(Err("offline".into())));
        assert_eq!(app.take_startup_device(), None);
        assert!(app.startup_pending);
        app.update(Msg::Outputs(Ok(vec!["physical".into()])));
        assert_eq!(app.take_startup_device(), Some("physical".into()));
        assert_eq!(app.s, profile);
        assert_eq!(app.take_startup_device(), None);
        app.update(Msg::Outputs(Ok(vec!["another".into()])));
        assert_eq!(app.take_startup_device(), None);
    }
    #[test]
    fn power_button_passes_dry_audio_without_restarting_or_changing_profile() {
        let mut app = App::default();
        app.s.pre = -6;
        app.saved_s = app.s;
        app.session_s = app.s;
        app.routed = Some("physical".into());
        let (controls, mut pending) = audio::controls(app.s);
        app.worker = Some((controls, thread::spawn(|| Ok(()))));
        let worker = app.worker.as_ref().unwrap().1.thread().id();
        assert!(!pending.take().unwrap().unwrap().bypass);
        app.update(Msg::Toggle);
        assert!(!app.effects_active());
        assert!(pending.take().unwrap().unwrap().bypass);
        assert!(!app.has_audio_edits());
        assert_eq!(app.routed.as_deref(), Some("physical"));
        assert_eq!(app.worker.as_ref().unwrap().1.thread().id(), worker);
        app.update(Msg::Set(Settings { pre: 5, ..app.s }));
        let dry = pending.take().unwrap().unwrap();
        assert!(dry.bypass);
        assert_eq!(dry.pre, 5);
        app.update(Msg::Toggle);
        assert!(app.effects_active());
        assert!(!pending.take().unwrap().unwrap().bypass);
        assert_eq!(app.s.pre, 5);
        assert_eq!(app.worker.as_ref().unwrap().1.thread().id(), worker);
        app.update(Msg::Set(Settings {
            bypass: true,
            ..app.s
        }));
        app.update(Msg::Toggle);
        app.update(Msg::Toggle);
        assert!(pending.take().unwrap().unwrap().bypass);
    }
    #[test]
    fn manual_power_off_cancels_pending_startup() {
        let mut app = App::default();
        app.startup_pending = true;
        app.update(Msg::Toggle);
        assert!(!app.startup_pending);
        app.update(Msg::Outputs(Ok(vec!["physical".into()])));
        assert_eq!(app.take_startup_device(), None);
    }
    #[test]
    fn idle_outputs_refresh_without_overriding_selection() {
        let mut app = App::default();
        app.update(Msg::Outputs(Ok(vec!["analog".into(), "usb".into()])));
        app.update(Msg::Device("usb".into()));
        app.update(Msg::Outputs(Ok(vec!["hdmi".into(), "usb".into()])));
        assert_eq!(app.device.as_deref(), Some("usb"));
        app.update(Msg::Outputs(Ok(vec!["hdmi".into()])));
        assert_eq!(app.device.as_deref(), Some("hdmi"));
        app.update(Msg::Outputs(Err("offline".into())));
        assert!(app.device.is_none());
        app.update(Msg::Outputs(Ok(vec!["analog".into()])));
        assert!(app.status.is_empty());
        assert_eq!(app.device.as_deref(), Some("analog"));
    }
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
        let first_launch = App::new();
        assert_eq!(first_launch.theme().palette().primary, brand::orange());
        drop(first_launch);

        let mut a = App::default();
        a.bank = profiles::read().unwrap();
        assert_eq!(a.bank.len(), 12);
        assert!(a.bank.values().all(Settings::valid));
        a.update(Msg::Select("Music".into()));
        let mut edited = a.s;
        edited.gain[3] = 9;
        a.update(Msg::Set(edited));
        a.update(Msg::Name("Mi música".into()));
        a.update(Msg::Store);
        assert_eq!(profiles::read().unwrap()["Mi música"], edited);
        assert_eq!(a.saved_s, edited);
        assert_eq!(a.session_s, edited);
        let mut restarted = App::default();
        restarted.bank = profiles::read().unwrap();
        restarted.device_profiles =
            device_profiles::Bindings::from([("speakers".into(), "Flat".into())]);
        restarted.update(Msg::Load);
        restarted.observe_routed_output(Some("speakers".into()));
        assert_eq!(restarted.s, edited);
        assert_eq!(restarted.selected.as_deref(), Some("Mi música"));
        assert!(!a.can_remember_session());
        assert!(!a.can_store_profile());
        assert!(profiles::save("Music", edited).is_err());
        edited.fx[2] = 75;
        a.update(Msg::Set(edited));
        a.update(Msg::Store);
        a.update(Msg::Select("Flat".into()));
        a.update(Msg::Select("Mi música".into()));
        assert_eq!(a.s, edited);
        assert_eq!(profiles::read().unwrap()["Mi música"], edited);
        for n in [10, 15, 31] {
            let name = format!("Bandas {n}");
            edited.gain = edited.gain.resized(n);
            edited.gain[n - 1] = -7;
            a.update(Msg::Set(edited));
            a.update(Msg::Name(name.clone()));
            a.update(Msg::Store);
            a.bank = profiles::read().unwrap();
            a.update(Msg::Select("Flat".into()));
            a.update(Msg::Select(name));
            assert_eq!(a.s, edited);
            assert_eq!(a.s.gain.len(), n);
        }
        // Saving via the dialog is atomic: an I/O failure neither closes
        // the window nor marks the edited profile as saved.
        a.window = Some(window::Id::unique());
        a.tray_ready = true;
        let updated = Settings { pre: 7, ..a.s };
        a.update(Msg::Set(updated));
        let _ = a.request_close(CloseIntent::Hide);
        let temporary = path().with_extension("tmp");
        std::fs::create_dir(&temporary).unwrap();
        let _ = a.decide_close(CloseChoice::Save);
        assert!(a.pending_close.is_some() && a.close_error.is_some() && a.window.is_some());
        assert_ne!(a.saved_s, updated);
        std::fs::remove_dir(&temporary).unwrap();
        let _ = a.decide_close(CloseChoice::Save);
        assert!(a.pending_close.is_none() && a.window.is_none());
        assert_eq!(a.saved_s, updated);
        assert_eq!(
            serde_json::from_slice::<Settings>(&std::fs::read(path()).unwrap()).unwrap(),
            updated
        );
        let shared = path().with_file_name("shared-profile.json");
        assert!(matches!(
            profiles::export_file(&shared, "Rock".into(), edited).unwrap(),
            profiles::Transfer::Exported
        ));
        let profiles::Transfer::Imported(name, bank) = profiles::import_file(&shared).unwrap()
        else {
            panic!("import failed");
        };
        assert_eq!(name, "Rock (2)");
        assert_eq!(bank[&name], edited);
        let profiles::Transfer::Imported(name, _) = profiles::import_file(&shared).unwrap() else {
            panic!("second import failed");
        };
        assert_eq!(name, "Rock (3)");
        assert!(profiles::delete("Rock").is_err());
        let bank = profiles::delete("Rock (3)").unwrap();
        assert!(!bank.contains_key("Rock (3)"));
        assert!(bank.contains_key("Rock") && bank.contains_key("Rock (2)"));
        std::fs::write(&shared, b"{\"format\":\"other\"}").unwrap();
        assert!(profiles::import_file(&shared).is_err());
        std::fs::write(&shared, vec![b' '; 65537]).unwrap();
        assert!(profiles::import_file(&shared).is_err());
        assert!(serde_json::from_str::<timbryx_dsp::Gains>("[1,2]").is_err());
        a.update(Msg::Open);
        a.update(Msg::Style(3));
        assert_eq!(Look::load().colors, STYLES[3].1.map(String::from));
        a.update(Msg::CustomTheme);
        a.update(Msg::Color(2, "#66AAFF".into()));
        let original_language = a.look.es;
        a.update(Msg::Language(!original_language));
        assert_eq!(Look::load().es, !original_language);
        assert_eq!(a.draft.as_ref().unwrap().es, !original_language);
        // Applying language does not save the draft palette.
        assert_eq!(Look::load().colors, a.look.colors);
        a.update(Msg::Automatic(false));
        a.update(Msg::Apply);
        assert!(!a.custom_theme);
        assert_eq!(a.draft.as_ref(), Some(&a.look));
        assert!(a.look.manual);
        let reopened = App::new();
        assert_ne!(reopened.theme().palette().primary, brand::orange());
        assert_eq!(reopened.look, a.look);
        let personal = a.look.personal.clone();
        a.update(Msg::Style(2));
        assert_eq!(Look::load().colors, STYLES[2].1.map(String::from));
        assert_eq!(Look::load().personal, personal);
        a.update(Msg::CustomTheme);
        a.update(Msg::ResetCustom);
        a.update(Msg::Cancel);
        assert_eq!(Look::load(), a.look);
        assert_eq!(a.look.personal, personal);
        a.update(Msg::Cancel);
        assert!(a.draft.is_none());
    }
}
