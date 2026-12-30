use super::{Msg, Settings};
use iced::{
    Point, Rectangle, Renderer, Theme, mouse,
    widget::{
        Action,
        canvas::{self, Event, Frame, Path, Stroke},
    },
};
pub struct Curve(pub Settings, pub [f32; crate::spectrum::BANDS]);
#[derive(Default)]
pub struct CurveState {
    drag: Option<(usize, i16)>,
    geometry: canvas::Cache,
    key: std::cell::Cell<Option<(timbryx_dsp::Gains, iced::theme::Palette)>>,
}
fn gain(y: f32, h: f32) -> i16 {
    (((h / 2. - y) * 24. / (h - 60.).max(1.)).round() as i16).clamp(-12, 12)
}
fn band_at(x: f32, width: f32, count: usize) -> usize {
    ((x / width.max(1.) * count as f32) as usize).min(count - 1)
}
/// Interpolate missed cells during a quick horizontal stroke. Apply to the
/// latest settings, never a stale snapshot of all other bands.
pub fn apply_stroke(values: &mut [i16], from: Option<(usize, i16)>, (end, target): (usize, i16)) {
    if end >= values.len() {
        return;
    }
    if let Some((start, initial)) = from.filter(|(i, _)| *i < values.len() && *i != end) {
        for (idx, value) in values
            .iter_mut()
            .enumerate()
            .take(start.max(end) + 1)
            .skip(start.min(end))
        {
            let t = (idx as f32 - start as f32) / (end as f32 - start as f32);
            *value = (initial as f32 + t * (target - initial) as f32).round() as i16;
        }
    } else {
        values[end] = target;
    }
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
        use mouse::{Button, Event::*};
        let Event::Mouse(e) = event else { return None };
        match e {
            ButtonReleased(Button::Left) => {
                if state.drag.take().is_some() {
                    Some(Action::capture())
                } else {
                    None
                }
            }
            ButtonPressed(Button::Left | Button::Right) => {
                let p = c.position_in(b)?;
                let index = band_at(p.x, b.width, self.0.gain.len());
                let reset = matches!(e, ButtonPressed(Button::Right));
                let value = if reset { 0 } else { gain(p.y, b.height) };
                if !reset {
                    state.drag = Some((index, value));
                }
                Some(
                    Action::publish(Msg::BandStroke(self.0.gain.len(), None, (index, value)))
                        .and_capture(),
                )
            }
            CursorMoved { .. } => {
                let previous = state.drag?;
                let p = c.position()?;
                let next = (
                    band_at(p.x - b.x, b.width, self.0.gain.len()),
                    gain(p.y - b.y, b.height),
                );
                if previous == next {
                    return None;
                }
                state.drag = Some(next);
                Some(
                    Action::publish(Msg::BandStroke(self.0.gain.len(), Some(previous), next))
                        .and_capture(),
                )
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
        // Dynamic spectrum is a separate geometry, so every audio tick does
        // not invalidate the static controls and frequency-label cache.
        let mut spectrum = Frame::new(r, b.size());
        let plot_height = (b.height - 60.).max(1.);
        let step = b.width / self.1.len() as f32;
        for (index, &amplitude) in self.1.iter().enumerate() {
            let strength = (1. + amplitude.max(1e-4).log10() / 4.).clamp(0., 1.);
            let height = strength * plot_height;
            if height > 1. {
                spectrum.fill_rectangle(
                    Point::new((index as f32 + 0.18) * step, b.height - 30. - height),
                    iced::Size::new(step * 0.64, height),
                    p.primary.scale_alpha(0.18),
                );
            }
        }
        vec![
            spectrum.into_geometry(),
            state.geometry.draw(r, b.size(), |f| {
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
                for db in [-12., -6., 0., 6., 12.] {
                    let y = h / 2. - db * (h - 60.) / 24.;
                    f.stroke(&line(Point::new(0., y), Point::new(b.width, y)), grid);
                }
                let curve = Path::new(|path| {
                    path.move_to(point(0));
                    for i in 1..n {
                        let a = point(i - 1);
                        let b = point(i);
                        for step in 1..=8 {
                            let t = step as f32 / 8.;
                            let eased = t * t * (3. - 2. * t);
                            path.line_to(Point::new(
                                a.x + t * (b.x - a.x),
                                a.y + eased * (b.y - a.y),
                            ));
                        }
                    }
                });
                for (width, alpha) in [(9., 0.07), (2., 0.92)] {
                    f.stroke(
                        &curve,
                        Stroke::default()
                            .with_width(width)
                            .with_color(p.primary.scale_alpha(alpha)),
                    );
                }
                for (i, hz) in self.0.gain.hz().iter().enumerate() {
                    let a = point(i);
                    f.stroke(&line(Point::new(a.x, 25.), Point::new(a.x, h - 26.)), grid);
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
            }),
        ]
    }
}
#[test]
fn strokes_interpolate_skipped_bands_and_preserve_unedited_cells() {
    let mut values = [0; 10];
    values[8] = 4;
    apply_stroke(&mut values, Some((1, -6)), (4, 6));
    assert_eq!(&values[..6], &[0, -6, -2, 2, 6, 0]);
    apply_stroke(&mut values, Some((4, 6)), (2, 0));
    assert_eq!(&values[2..5], &[0, 3, 6]);
    assert_eq!(values[8], 4);
    assert_eq!(band_at(-10., 200., 10), 0);
    assert_eq!(band_at(210., 200., 10), 9);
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
