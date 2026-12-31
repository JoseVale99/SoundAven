//! Shared settings navigation and page layout. Add a section to `Section::ALL`
//! and its page in `view` without changing the main mixer or platform backend.
use super::{App, Look, Msg, STYLES, action, look, palette_tile, soft, theme_preview};
use iced::widget::canvas::{self, Frame, Path, Stroke};
use iced::widget::column;
use iced::{Center, Element, Length::Fill, Theme, widget::*};
use iced::{Point, Rectangle, Renderer, mouse};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    #[default]
    Themes,
    General,
}
impl Section {
    const ALL: [Self; 2] = [Self::Themes, Self::General];
    fn label(self, es: bool) -> &'static str {
        match (self, es) {
            (Self::Themes, true) => "Temas",
            (Self::Themes, false) => "Themes",
            (Self::General, true) => "General",
            (Self::General, false) => "General",
        }
    }
}
struct NavIcon(Section);
impl canvas::Program<Msg> for NavIcon {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut f = Frame::new(renderer, bounds.size());
        let p = theme.palette();
        let stroke = Stroke::default().with_color(p.text).with_width(1.4);
        match self.0 {
            Section::Themes => {
                for (x, y) in [(2., 2.), (10., 2.), (2., 10.), (10., 10.)] {
                    f.stroke(
                        &Path::rounded_rectangle(
                            Point::new(x, y),
                            iced::Size::new(6., 6.),
                            1.5.into(),
                        ),
                        stroke,
                    );
                }
            }
            Section::General => {
                for (y, x) in [(4., 6.), (9., 12.), (14., 8.)] {
                    f.stroke(&Path::line(Point::new(2., y), Point::new(16., y)), stroke);
                    f.fill(&Path::circle(Point::new(x, y), 2.6), p.primary);
                }
            }
        }
        vec![f.into_geometry()]
    }
}
fn navigation(app: &App, es: bool) -> Element<'_, Msg> {
    let mut items = Column::new().spacing(6).push(
        text(if es { "Ajustes" } else { "Settings" })
            .size(13)
            .color(app.palette().text.scale_alpha(0.65)),
    );
    for section in Section::ALL {
        let selected = section == app.settings_section;
        items = items.push(
            button(
                row![
                    canvas(NavIcon(section)).width(18).height(18),
                    text(section.label(es)).size(15)
                ]
                .spacing(10)
                .align_y(Center),
            )
            .width(Fill)
            .padding([10, 12])
            .style(move |theme: &Theme, status| {
                let p = theme.palette();
                button::Style {
                    background: Some(
                        if selected {
                            p.primary.scale_alpha(0.13)
                        } else if status == button::Status::Hovered {
                            p.text.scale_alpha(0.07)
                        } else {
                            iced::Color::TRANSPARENT
                        }
                        .into(),
                    ),
                    text_color: if selected { p.primary } else { p.text },
                    border: iced::Border::default().rounded(8),
                    ..Default::default()
                }
            })
            .on_press(Msg::SettingsSection(section)),
        );
    }
    container(items)
        .padding([20, 12])
        .width(176)
        .height(Fill)
        .style(|t| container::background(t.palette().text.scale_alpha(0.028)))
        .into()
}
pub fn view<'a>(app: &'a App, d: &'a Look) -> Element<'a, Msg> {
    let page = match app.settings_section {
        Section::Themes => themes(app, d),
        Section::General => general(app, d),
    };
    row![
        navigation(app, d.es),
        rule::vertical(1),
        container(page).width(Fill).height(Fill)
    ]
    .height(Fill)
    .into()
}
// Narrow thumb and transparent track; the wider invisible gutter remains
// easy to grab with either a mouse or a touchpad.
fn page_scroll<'a>(content: impl Into<Element<'a, Msg>>) -> Scrollable<'a, Msg> {
    scrollable(content)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(10)
                .scroller_width(4)
                .margin(2)
                .spacing(0),
        ))
        .style(|theme, status| {
            let mut style = scrollable::default(theme, status);
            let palette = theme.palette();
            let color = match status {
                scrollable::Status::Dragged {
                    is_vertical_scrollbar_dragged: true,
                    ..
                } => palette.primary.scale_alpha(0.85),
                scrollable::Status::Hovered {
                    is_vertical_scrollbar_hovered: true,
                    ..
                } => palette.text.scale_alpha(0.56),
                _ => palette.text.scale_alpha(0.25),
            };
            style.vertical_rail.background = None;
            style.vertical_rail.border = iced::Border::default();
            style.vertical_rail.scroller.background = color.into();
            style.vertical_rail.scroller.border = iced::Border::default().rounded(3);
            style
        })
        .height(Fill)
}

fn general<'a>(app: &'a App, d: &'a Look) -> Element<'a, Msg> {
    let t = |en, es| if d.es { es } else { en };
    #[cfg(target_os = "windows")]
    let windows_routing: Option<Element<'a, Msg>> = Some(
        column![
            text(t(
                "Choose CABLE Input (VB-Audio Virtual Cable) (not CABLE In 16ch) as the Windows output once, or only for a specific player. Then select your headphones or speakers in SoundAven. To hear audio without SoundAven, restore your physical Windows output.",
                "Elige CABLE Input (VB-Audio Virtual Cable) (no CABLE In 16ch) como salida de Windows una vez, o solo para un reproductor. Después elige tus auriculares o altavoces en SoundAven. Para escuchar sin SoundAven, restaura la salida física de Windows."
            ))
            .size(12),
            button(t("Open Windows sound settings", "Abrir configuración de sonido de Windows"))
                .on_press(Msg::OpenWindowsSoundSettings)
        ]
        .spacing(8)
        .into(),
    );
    #[cfg(not(target_os = "windows"))]
    let windows_routing: Option<Element<'a, Msg>> = None;
    page_scroll(
        column![
            text(t("General", "General")).size(27),
            container(
                row![
                    column![
                        text(t("Language", "Idioma")).size(16),
                        text(t(
                            "Changes are saved automatically.",
                            "Los cambios se guardan automáticamente."
                        ))
                        .size(12)
                    ]
                    .spacing(4)
                    .width(Fill),
                    pick_list(
                        ["Español", "English"],
                        Some(if d.es { "Español" } else { "English" }),
                        |value| Msg::Language(value == "Español")
                    )
                    .padding([8, 12])
                    .width(138)
                ]
                .align_y(Center)
            )
            .width(Fill)
            .padding(14)
            .style(container::rounded_box),
            container(
                column![
                    text(t("Audio routing", "Conexión de audio")).size(16),
                    checkbox(!d.manual)
                        .label(t(
                            "Connect players automatically",
                            "Conectar reproductores automáticamente"
                        ))
                        .on_toggle(Msg::Automatic),
                    windows_routing
                ]
                .spacing(10)
            )
            .width(Fill)
            .padding(14)
            .style(container::rounded_box),
            container(
                column![
                    text(t("Startup", "Inicio con el sistema")).size(16),
                    checkbox(app.autostart_enabled)
                        .label(t(
                            "Start SoundAven when I sign in",
                            "Iniciar SoundAven al iniciar sesión"
                        ))
                        .on_toggle(Msg::Autostart),
                    text(t(
                        "Start quietly in the system tray using the saved profile.",
                        "Inicia en la bandeja del sistema con el perfil guardado."
                    ))
                    .size(12)
                ]
                .spacing(10)
            )
            .width(Fill)
            .padding(14)
            .style(container::rounded_box),
            (!app.status.is_empty()).then(|| text(&app.status).size(13))
        ]
        .spacing(16)
        .padding([16, 22]),
    )
    .height(Fill)
    .into()
}
fn themes<'a>(app: &'a App, d: &'a Look) -> Element<'a, Msg> {
    let t = |en, es| if d.es { es } else { en };
    let valid = d.theme().is_some();
    let content: Element<'_, Msg> = if app.custom_theme {
        let mut fields = Column::new().spacing(14);
        for (i, label) in [
            t("Background", "Fondo"),
            t("Text", "Texto"),
            t("Accent", "Acento"),
        ]
        .into_iter()
        .enumerate()
        {
            let mut swatches = Row::new().spacing(9);
            for index in [0, 11, 24, 25, 26, 27] {
                let value = STYLES[index].1[i];
                let color = look::hex(value).unwrap();
                let selected = d.colors[i].eq_ignore_ascii_case(value);
                swatches = swatches.push(
                    button(Space::new().width(26).height(26))
                        .padding(3)
                        .style(move |theme: &Theme, status| button::Style {
                            background: Some(color.into()),
                            border: iced::Border::default()
                                .rounded(18)
                                .width(if selected || status == button::Status::Hovered {
                                    2.
                                } else {
                                    1.
                                })
                                .color(theme.palette().text.scale_alpha(if selected {
                                    0.95
                                } else {
                                    0.35
                                })),
                            ..Default::default()
                        })
                        .on_press(Msg::Color(i, value.into())),
                );
            }
            fields = fields.push(
                column![
                    text(label).size(15),
                    row![
                        swatches,
                        Space::new().width(Fill),
                        text_input("#RRGGBB", &d.colors[i])
                            .on_input(move |v| Msg::Color(i, v))
                            .padding(8)
                            .width(114)
                    ]
                    .align_y(Center)
                    .spacing(12)
                ]
                .spacing(5),
            );
        }
        column![
                    text(t("Make it yours", "Hazlo tuyo")).size(22),
                    text(t("Choose a color or enter its hex value. Your own palette stays saved when you switch themes.", "Elige un color o escribe su código. Tu paleta se conserva aunque cambies de tema.")).size(14),
                    theme_preview(&d.colors.each_ref().map(String::as_str)),
                    container(fields).width(Fill).padding(15).style(container::rounded_box),
                    text(if valid { t("Live preview", "Vista previa en vivo") } else { t("Check the colors and contrast", "Revisa los colores y el contraste") }).size(13)
                ].spacing(13).into()
    } else {
        let active = STYLES
            .iter()
            .position(|(_, colors)| d.colors.each_ref().map(String::as_str) == *colors);
        let mut indices = if app.all_themes {
            (0..STYLES.len()).collect::<Vec<_>>()
        } else {
            vec![0, 11, 24, 25, 26, 27]
        };
        if let Some(index) = active
            && !indices.contains(&index)
        {
            indices[5] = index;
        }
        let mut rows = Column::new().spacing(10);
        for group in indices.chunks(3) {
            let mut cards = Row::new().spacing(12);
            for &i in group {
                let (name, _) = STYLES[i];
                let selected = active == Some(i);
                let [bg, fg, accent] = look::preset_colors(i);
                cards = cards
                    .push(palette_tile(name, bg, fg, accent, selected).on_press(Msg::Style(i)));
            }
            for _ in group.len()..3 {
                cards = cards.push(Space::new().width(Fill));
            }
            rows = rows.push(cards);
        }
        column![
            row![
                text(t("Discover themes", "Descubre los temas")).size(22),
                Space::new().width(Fill),
                button(if app.all_themes {
                    t("Show featured", "Ver destacados")
                } else {
                    t("All themes", "Ver todos los temas")
                })
                .style(soft)
                .padding([7, 12])
                .on_press(Msg::AllThemes)
            ]
            .align_y(Center),
            rows,
            button(
                row![
                    text("＋").size(22),
                    column![
                        text(t("My theme", "Mi tema")).size(16),
                        text(if d.personal.is_some() {
                            t("Open your saved palette", "Abre tu paleta guardada")
                        } else {
                            t("Create a custom palette", "Crea tu propia paleta")
                        })
                        .size(12)
                    ]
                    .spacing(2),
                    Space::new().width(Fill),
                    text("›").size(22)
                ]
                .align_y(Center)
                .spacing(12)
            )
            .style(soft)
            .width(Fill)
            .padding([10, 14])
            .on_press(Msg::CustomTheme)
        ]
        .spacing(12)
        .into()
    };
    let body = page_scroll(
        column![
            text(t("Appearance", "Apariencia")).size(27),
            app.custom_theme
                .then(|| button(t("‹ Back to gallery", "‹ Volver a los temas"))
                    .style(soft)
                    .on_press(Msg::ThemeGallery)),
            content,
            (!app.status.is_empty()).then(|| text(&app.status).size(13))
        ]
        .spacing(14)
        .padding([16, 22]),
    )
    .height(Fill);
    if !app.custom_theme {
        return body.into();
    }
    column![
        body,
        rule::horizontal(1),
        row![
            button(t("Reset", "Restablecer"))
                .style(soft)
                .padding([9, 14])
                .on_press(Msg::ResetCustom),
            Space::new().width(Fill),
            button(t("Cancel", "Cancelar"))
                .style(soft)
                .padding([9, 14])
                .on_press(Msg::Cancel),
            button(t("Save changes", "Guardar cambios"))
                .style(action)
                .padding([9, 14])
                .on_press_maybe(valid.then_some(Msg::Apply))
        ]
        .spacing(9)
        .padding([10, 22])
    ]
    .height(Fill)
    .into()
}
