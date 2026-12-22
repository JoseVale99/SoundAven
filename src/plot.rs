use super::{Msg, Settings};
use iced::{
    Point, Rectangle, Renderer, Theme, mouse,
    widget::{
        Action,
        canvas::{self, Event, Frame, Path, Stroke},
    },
};
pub struct Curve(pub Settings);
#[derive(Default)]
pub struct CurveState {
    drag: Option<usize>,
    geometry: canvas::Cache,
    key: std::cell::Cell<Option<(timbryx_dsp::Gains, iced::theme::Palette)>>,
}
fn gain(y: f32, h: f32) -> i16 {
    (((h / 2. - y) * 24. / (h - 60.)).round() as i16).clamp(-12, 12)
}
impl canvas::Program<Msg> for Curve {
    type State = CurveState;
    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        b: Rectangle,
        c: mouse::Cursor,
    ) -> Option<Action<Msg>> {
        let drag = &mut state.drag;
        use mouse::{Button, Event::*};
        let Event::Mouse(e) = event else { return None };
        match e {
            ButtonReleased(Button::Left) => {
                *drag = None;
                None
            }
            ButtonPressed(Button::Left | Button::Right) | CursorMoved { .. } => {
                let reset = matches!(e, ButtonPressed(Button::Right));
                let i = if matches!(e, ButtonPressed(_)) {
                    let p = c.position_in(b)?;
                    let i = ((p.x / b.width * self.0.gain.len() as f32) as usize)
                        .min(self.0.gain.len() - 1);
                    if !reset {
                        *drag = Some(i)
                    }
                    i
                } else {
                    (*drag)?
                };
                let mut s = self.0;
                if i >= s.gain.len() {
                    *drag = None;
                    return None;
                }
                s.gain[i] = if reset {
                    0
                } else {
                    gain(c.position()?.y - b.y, b.height)
                };
                Some(Action::publish(Msg::Set(s)).and_capture())
            }
            _ => None,
        }
    }
    fn mouse_interaction(
        &self,
        _: &Self::State,
        b: Rectangle,
        c: mouse::Cursor,
    ) -> mouse::Interaction {
        if c.is_over(b) {
            mouse::Interaction::ResizingVertically
        } else {
            mouse::Interaction::default()
        }
    }
    fn draw(
        &self,
        state: &Self::State,
        r: &Renderer,
        t: &Theme,
        b: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let p = t.palette();
        let key = Some((self.0.gain, p));
        if state.key.replace(key) != key {
            state.geometry.clear();
        }
        vec![state.geometry.draw(r, b.size(), |f| {
            let h = b.height;
            let n = self.0.gain.len();
            let point = |i: usize| {
                Point::new(
                    (i as f32 + 0.5) * b.width / n as f32,
                    h / 2. - self.0.gain[i] as f32 * (h - 60.) / 24.,
                )
            };
            let line = |a, b| Path::line(a, b);
            let grid = Stroke::default().with_color(p.text.scale_alpha(0.13));
            f.stroke(
                &line(Point::new(0., h / 2.), Point::new(b.width, h / 2.)),
                grid,
            );
            for (i, hz) in self.0.gain.hz().iter().enumerate() {
                let a = point(i);
                f.stroke(&line(Point::new(a.x, 25.), Point::new(a.x, h - 26.)), grid);
                if i > 0 {
                    for (w, alpha) in [(9., 0.07), (2., 0.92)] {
                        f.stroke(
                            &line(point(i - 1), a),
                            Stroke::default()
                                .with_width(w)
                                .with_color(p.primary.scale_alpha(alpha)),
                        )
                    }
                }
                let label = if *hz >= 1000 {
                    format!("{}k", *hz as f32 / 1000.)
                } else {
                    hz.to_string()
                };
                for (content, y) in [
                    (label, h - if n == 31 && i % 2 == 1 { 7. } else { 20. }),
                    (format!("{:+}", self.0.gain[i]), a.y - 16.),
                ] {
                    f.fill_text(canvas::Text {
                        content,
                        position: Point::new(a.x, y),
                        color: p.text,
                        size: if n == 31 { 10.into() } else { 12.into() },
                        align_x: iced::alignment::Horizontal::Center.into(),
                        align_y: iced::alignment::Vertical::Center,
                        ..Default::default()
                    });
                }
            }
            for i in 0..n {
                for (rad, color) in [
                    (11., p.primary.scale_alpha(0.12)),
                    (6., p.primary),
                    (3., p.background),
                ] {
                    f.fill(&Path::circle(point(i), rad), color)
                }
            }
        })]
    }
}
#[test]
fn endpoints() {
    assert_eq!(
        [gain(30., 200.), gain(100., 200.), gain(170., 200.)],
        [12, 0, -12]
    );
}

pub struct PlotCache<K> {
    key: std::cell::Cell<Option<K>>,
    geometry: canvas::Cache,
}
impl<K> Default for PlotCache<K> {
    fn default() -> Self {
        Self {
            key: std::cell::Cell::new(None),
            geometry: canvas::Cache::default(),
        }
    }
}
impl<K: Copy + PartialEq> PlotCache<K> {
    fn draw(
        &self,
        key: K,
        r: &Renderer,
        b: Rectangle,
        paint: impl FnOnce(&mut Frame),
    ) -> Vec<canvas::Geometry> {
        if self.key.replace(Some(key)) != Some(key) {
            self.geometry.clear();
        }
        vec![self.geometry.draw(r, b.size(), paint)]
    }
}

pub struct Power(pub bool);
impl canvas::Program<Msg> for Power {
    type State = PlotCache<iced::Color>;
    fn draw(
        &self,
        state: &Self::State,
        r: &Renderer,
        t: &Theme,
        b: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let color = if self.0 {
            t.extended_palette().primary.base.text
        } else {
            t.palette().primary
        };
        state.draw(color, r, b, |f| {
            let path = Path::new(|p| {
                p.move_to(Point::new(12., 1.));
                p.line_to(Point::new(12., 12.));
                for i in 0..=40 {
                    let angle = 0.55 + i as f32 * (std::f32::consts::TAU - 1.1) / 40.;
                    let a = Point::new(12. + 9. * angle.sin(), 13. - 9. * angle.cos());
                    if i == 0 { p.move_to(a) } else { p.line_to(a) }
                }
            });
            f.stroke(&path, Stroke::default().with_width(2.3).with_color(color));
        })
    }
}

pub struct Spectrum(pub [f32; crate::spectrum::BANDS]);
impl canvas::Program<Msg> for Spectrum {
    type State = PlotCache<(iced::Color, bool, [u32; crate::spectrum::BANDS * 4])>;
    fn draw(
        &self,
        state: &Self::State,
        r: &Renderer,
        theme: &Theme,
        b: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let accent = theme
            .palette()
            .primary
            .scale_alpha(if self.0.iter().any(|x| *x > 0.0001) {
                0.95
            } else {
                0.24
            });
        // Ignore subpixel meter jitter, especially during silence.
        let heights = std::array::from_fn(|k| {
            let i = k / 4;
            let amp = self.0[i];
            let next = self.0.get(i + 1).copied().unwrap_or(amp);
            let value = amp + (next - amp) * (k % 4) as f32 / 4.;
            ((1. + value.max(1e-4).log10() / 4.).clamp(0., 1.) * b.height)
                .max(2.)
                .round() as u32
        });
        let palette = theme.palette();
        let orange = palette.primary == crate::brand::orange()
            && palette.background == iced::color!(0x171614);
        state.draw((accent, orange, heights), r, b, |frame| {
            let step = b.width / heights.len() as f32;
            let bars = Path::new(|path| {
                for (i, height) in heights.iter().enumerate() {
                    let height = *height as f32;
                    path.rectangle(
                        Point::new((i as f32 + 0.22) * step, (b.height - height) / 2.),
                        iced::Size::new(step * 0.56, height),
                    );
                }
            });
            if orange {
                let gradient =
                    canvas::gradient::Linear::new(Point::ORIGIN, Point::new(b.width, 0.))
                        .add_stop(0., iced::color!(0xFF9047).scale_alpha(accent.a))
                        .add_stop(0.45, accent)
                        .add_stop(0.75, iced::color!(0xFF5021).scale_alpha(accent.a))
                        .add_stop(1., iced::color!(0xFF9047).scale_alpha(accent.a));
                frame.fill(&bars, gradient);
            } else {
                frame.fill(&bars, accent);
            }
        })
    }
}
