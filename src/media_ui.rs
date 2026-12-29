//! Shared desktop media UI. The platform modules own transport and seeking.
use crate::{Msg, media::Action};
use canvas::{Frame, Path};
use iced::{
    Element,
    Length::Fill,
    Point, Rectangle, Renderer, Theme, mouse,
    widget::{button, canvas, container, keyed_column, progress_bar, row, slider, text, tooltip},
};

#[derive(Clone, Copy)]
enum Glyph {
    Previous,
    Play,
    Pause,
    Next,
    Music,
}
struct Icon {
    glyph: Glyph,
    prominent: bool,
    enabled: bool,
}
impl canvas::Program<Msg> for Icon {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let color = if self.prominent {
            crate::look::action(theme, button::Status::Active).text_color
        } else if matches!(self.glyph, Glyph::Music) {
            theme.palette().primary
        } else {
            theme.palette().text
        };
        let color = color.scale_alpha(if self.enabled { 1.0 } else { 0.35 });
        let rect = |x, y, w, h| Path::rectangle(Point::new(x, y), iced::Size::new(w, h));
        let triangle = |a: Point, b: Point, c: Point| {
            Path::new(|p| {
                p.move_to(a);
                p.line_to(b);
                p.line_to(c);
                p.close();
            })
        };
        match self.glyph {
            Glyph::Previous => {
                frame.fill(&rect(2.5, 3., 2., 10.), color);
                frame.fill(
                    &triangle(
                        Point::new(13., 3.),
                        Point::new(5.5, 8.),
                        Point::new(13., 13.),
                    ),
                    color,
                );
            }
            Glyph::Next => {
                frame.fill(&rect(11.5, 3., 2., 10.), color);
                frame.fill(
                    &triangle(
                        Point::new(3., 3.),
                        Point::new(10.5, 8.),
                        Point::new(3., 13.),
                    ),
                    color,
                );
            }
            Glyph::Play => {
                frame.fill(
                    &triangle(
                        Point::new(5., 2.5),
                        Point::new(14., 8.),
                        Point::new(5., 13.5),
                    ),
                    color,
                );
            }
            Glyph::Pause => {
                frame.fill(&rect(4.5, 3., 2.5, 10.), color);
                frame.fill(&rect(9., 3., 2.5, 10.), color);
            }
            Glyph::Music => {
                frame.fill(&Path::circle(Point::new(5., 12.), 2.5), color);
                frame.fill(&rect(6.3, 3., 1.7, 9.), color);
                frame.fill(&rect(7., 3., 5., 2.), color);
            }
        }
        vec![frame.into_geometry()]
    }
}
fn control(
    glyph: Glyph,
    tip: &'static str,
    enabled: bool,
    action: Action,
) -> Element<'static, Msg> {
    let prominent = enabled && matches!(action, Action::Toggle);
    tooltip(
        button(
            canvas(Icon {
                glyph,
                prominent,
                enabled,
            })
            .width(16)
            .height(16),
        )
        .width(30)
        .height(28)
        .padding(6)
        .style(if prominent {
            crate::look::action
        } else {
            crate::look::soft
        })
        .on_press_maybe(enabled.then_some(Msg::MediaAction(action))),
        text(tip).size(12),
        tooltip::Position::Bottom,
    )
    .style(container::rounded_box)
    .into()
}
pub(crate) struct Transport<'a> {
    pub title: &'a str,
    pub playing: bool,
    pub previous: bool,
    pub toggle: bool,
    pub next: bool,
}
impl<'a> Transport<'a> {
    pub fn view(self, es: bool, timeline: Option<Element<'a, Msg>>) -> Element<'a, Msg> {
        let t = |en, sp| if es { sp } else { en };
        let (icon, tip) = if self.playing {
            (Glyph::Pause, t("Pause", "Pausar"))
        } else {
            (Glyph::Play, t("Play", "Reproducir"))
        };
        let title = container(
            text(self.title)
                .size(14)
                .width(Fill)
                .wrapping(text::Wrapping::None)
                .shaping(text::Shaping::Advanced),
        )
        .width(Fill)
        .clip(true);
        row![
            control(
                Glyph::Previous,
                t("Previous", "Anterior"),
                self.previous,
                Action::Previous
            ),
            control(icon, tip, self.toggle, Action::Toggle),
            control(Glyph::Next, t("Next", "Siguiente"), self.next, Action::Next),
            canvas(Icon {
                glyph: Glyph::Music,
                prominent: false,
                enabled: true
            })
            .width(16)
            .height(16),
            tooltip(
                title,
                text(self.title)
                    .size(13)
                    .width(320)
                    .shaping(text::Shaping::Advanced),
                tooltip::Position::Bottom,
            )
            .style(container::rounded_box),
            timeline,
        ]
        .align_y(iced::Center)
        .spacing(7)
        .width(Fill)
        .into()
    }
}
pub(crate) fn clock(seconds: f64) -> String {
    let s = seconds.max(0.) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}
pub(crate) fn timeline(
    duration: f64,
    elapsed: f64,
    seekable: bool,
    generation: u64,
) -> Element<'static, Msg> {
    let bar: Element<'_, Msg> = if seekable {
        let line = slider(0.0..=duration, elapsed, move |s| Msg::Scrub(generation, s))
            .step(0.1)
            .on_release(Msg::Seek(generation))
            .height(20)
            .style(|theme: &Theme, state| {
                let mut style = slider::default(theme, state).with_circular_handle(5.);
                let accent = theme.palette().primary;
                style.handle.background = accent.into();
                style.handle.border_width = 0.;
                style.rail.width = 4.;
                style.rail.backgrounds = (accent.into(), accent.scale_alpha(0.25).into());
                style
            });
        // Reset the drag when the track generation changes.
        keyed_column([(generation, line.into())]).width(Fill).into()
    } else {
        progress_bar(0.0..=1.0, (elapsed / duration) as f32)
            .girth(4)
            .into()
    };
    row![
        text(clock(elapsed)).size(12).width(60).align_x(iced::Right),
        bar,
        text(clock(duration)).size(12).width(60),
    ]
    .spacing(9)
    .align_y(iced::Center)
    .width(Fill)
    .into()
}
