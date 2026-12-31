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
    parametric: PlotCache<(usize, u16, u16, i16, iced::theme::Palette)>,
    grid: PlotCache<(usize, iced::theme::Palette)>,
    analyzer: PlotCache<(iced::Color, iced::Color, [u16; crate::spectrum::BANDS])>,
    key: std::cell::Cell<Option<(timbryx_dsp::Gains, iced::theme::Palette)>>,
}
fn gain(y: f32, h: f32) -> i16 {
    (((h / 2. - y) * 24. / (h - 60.).max(1.)).round() as i16).clamp(-12, 12)
}
fn plot_left(width: f32) -> f32 {
    34.0_f32.min(width * 0.12)
}
fn plot_width(width: f32) -> f32 {
    (width - plot_left(width) - 8.).max(1.)
}
fn analyzer_height(amplitude: f32, height: f32) -> u16 {
    if !amplitude.is_finite() || amplitude <= 0.0001 {
        return 0;
    }
    let strength = (1. + amplitude.log10() / 4.).clamp(0., 1.);
    ((strength * height / 2.).round() * 2.) as u16
}
#[test]
fn analyzer_ignores_subpixel_noise_and_invalid_values() {
    assert_eq!(analyzer_height(f32::NAN, 200.), 0);
    assert_eq!(analyzer_height(0.00009, 200.), 0);
    assert_eq!(analyzer_height(0.1, 200.), 150);
    assert_eq!(analyzer_height(0.1001, 200.), 150);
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
                let index = band_at(
                    p.x - plot_left(b.width),
                    plot_width(b.width),
                    self.0.gain.len(),
                );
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
                    band_at(
                        p.x - b.x - plot_left(b.width),
                        plot_width(b.width),
                        self.0.gain.len(),
                    ),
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
        let left = plot_left(b.width);
        let width = plot_width(b.width);
        let top = 30.;
        let height = (b.height - 60.).max(1.);
        let bottom = top + height;
        // Cache the analyzer by its visible pixel heights, just like the
        // static controls. Batch the rounded bars into a single path/fill.
        let heights = self.1.map(|amp| analyzer_height(amp, height));
        let mut layers = state
            .analyzer
            .draw((p.background, p.primary, heights), r, b, |f| {
                f.fill(
                    &Path::rounded_rectangle(
                        Point::new(left, top),
                        iced::Size::new(width, height),
                        8.0.into(),
                    ),
                    p.background.scale_alpha(0.45),
                );
                let step = width / heights.len() as f32;
                let bars = Path::new(|path| {
                    for (index, h) in heights.into_iter().enumerate() {
                        let h = (h as f32).min(height);
                        if h > 1. {
                            let size = iced::Size::new(step * 0.58, h);
                            let position =
                                Point::new(left + (index as f32 + 0.21) * step, bottom - h);
                            path.rounded_rectangle(
                                position,
                                size,
                                (size.width / 2.).min(3.).min(h / 2.).into(),
                            );
                        }
                    }
                });
                f.fill(
                    &bars,
                    canvas::gradient::Linear::new(Point::new(left, top), Point::new(left, bottom))
                        .add_stop(0., p.primary.scale_alpha(0.33))
                        .add_stop(1., p.primary.scale_alpha(0.11)),
                );
            });
        let n = self.0.gain.len();
        let center = top + height / 2.;
        let x_at = |i: usize| left + (i as f32 + 0.5) * width / n as f32;
        let point = |i: usize| Point::new(x_at(i), center - self.0.gain[i] as f32 * height / 24.);
        layers.extend(state.grid.draw((n, p), r, b, |f| {
            let line = |a, b| Path::line(a, b);
            for db in [-12., -6., 0., 6., 12.] {
                let y = center - db * height / 24.;
                let color = p.text.scale_alpha(if db == 0. { 0.28 } else { 0.08 });
                f.stroke(
                    &line(Point::new(left, y), Point::new(left + width, y)),
                    Stroke::default().with_color(color),
                );
                f.fill_text(canvas::Text {
                    content: if db == 0. {
                        "0".into()
                    } else {
                        format!("{db:+.0}")
                    },
                    position: Point::new(left - 8., y),
                    color: p.text.scale_alpha(0.62),
                    size: 10.into(),
                    align_x: iced::alignment::Horizontal::Right.into(),
                    align_y: iced::alignment::Vertical::Center,
                    ..Default::default()
                });
            }
            // Thin guides behind a continuous, gently rounded response line.
            for i in 0..n {
                let x = x_at(i);
                f.stroke(
                    &line(Point::new(x, top), Point::new(x, bottom)),
                    Stroke::default().with_color(p.text.scale_alpha(0.06)),
                );
            }
            for (i, hz) in self.0.gain.hz().iter().enumerate() {
                let label = if *hz >= 1000 {
                    format!("{}k", *hz as f32 / 1000.)
                } else {
                    hz.to_string()
                };
                // Stagger frequency labels for 31-band view rather than shrinking all text.
                f.fill_text(canvas::Text {
                    content: label,
                    position: Point::new(
                        x_at(i),
                        bottom + if n == 31 && i % 2 == 1 { 21. } else { 10. },
                    ),
                    color: p.text.scale_alpha(0.75),
                    size: if n == 31 { 9.into() } else { 11.into() },
                    align_x: iced::alignment::Horizontal::Center.into(),
                    align_y: iced::alignment::Vertical::Center,
                    ..Default::default()
                });
            }
        }));
        layers.push(state.geometry.draw(r, b.size(), |f| {
            let trace = |path: &mut canvas::path::Builder| {
                path.move_to(Point::new(left, point(0).y));
                path.line_to(point(0));
                for i in 1..n {
                    let a = point(i - 1);
                    let b = point(i);
                    let mid = (a.x + b.x) / 2.;
                    path.bezier_curve_to(Point::new(mid, a.y), Point::new(mid, b.y), b);
                }
                path.line_to(Point::new(left + width, point(n - 1).y));
            };
            let fill = Path::new(|path| {
                trace(path);
                path.line_to(Point::new(left + width, bottom));
                path.line_to(Point::new(left, bottom));
                path.close();
            });
            f.fill(
                &fill,
                canvas::gradient::Linear::new(Point::new(left, top), Point::new(left, bottom))
                    .add_stop(0., p.primary.scale_alpha(0.19))
                    .add_stop(1., p.primary.scale_alpha(0.015)),
            );
            f.stroke(
                &Path::new(trace),
                Stroke::default().with_width(2.1).with_color(p.primary),
            );
            let cell = width / n as f32;
            let radius = (cell * 0.23).clamp(2.5, 4.5);
            for i in 0..n {
                let a = point(i);
                if n != 31 || self.0.gain[i] != 0 {
                    let y = if a.y - 14. < top {
                        a.y + 14.
                    } else {
                        a.y - 13.
                    };
                    f.fill_text(canvas::Text {
                        content: format!("{:+}", self.0.gain[i]),
                        position: Point::new(a.x, y),
                        color: p.text,
                        size: if n == 31 { 9.into() } else { 11.into() },
                        align_x: iced::alignment::Horizontal::Center.into(),
                        align_y: iced::alignment::Vertical::Center,
                        ..Default::default()
                    });
                }
                f.fill(&Path::circle(a, radius + 1.5), p.background);
                f.fill(&Path::circle(a, radius), p.primary);
            }
        }));
        // Draw the parametric response independently of the draggable band
        // handles. Cache by frequency, Q and gain; audio/spectrum frames do
        // not invalidate this layer.
        if self.0.peak != 0 {
            let hz = self.0.gain.hz();
            let freq_at = |pos: f32| {
                let cell = pos * n as f32 - 0.5;
                let i = (cell.floor() as isize).clamp(0, n as isize - 2) as usize;
                let t = cell - i as f32;
                let low = f64::from(hz[i]);
                (low * (f64::from(hz[i + 1]) / low).powf(f64::from(t))).clamp(20., 20000.)
            };
            layers.extend(state.parametric.draw(
                (n, self.0.freq, self.0.q, self.0.peak, p),
                r,
                b,
                |f| {
                    let response = |x: f32| {
                        let db = timbryx_dsp::parametric_response_db(
                            freq_at(x),
                            self.0.freq,
                            self.0.q,
                            self.0.peak,
                        );
                        Point::new(left + width * x, center - db as f32 * height / 24.)
                    };
                    let mut lo = 0.;
                    let mut hi = 1.;
                    for _ in 0..24 {
                        let mid = (lo + hi) / 2.;
                        if freq_at(mid) < f64::from(self.0.freq) {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    let marker = Point::new(
                        left + width * (lo + hi) / 2.,
                        center - f32::from(self.0.peak) * height / 24.,
                    );
                    let path = Path::new(|path| {
                        for i in (0..192).step_by(4) {
                            path.move_to(response(i as f32 / 192.));
                            path.line_to(response((i + 2) as f32 / 192.));
                        }
                    });
                    f.stroke(
                        &path,
                        Stroke::default()
                            .with_width(1.7)
                            .with_color(p.text.scale_alpha(0.82)),
                    );
                    f.stroke(
                        &Path::circle(marker, 3.),
                        Stroke::default().with_width(1.4).with_color(p.text),
                    );
                },
            ));
        }
        layers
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
    pub(crate) fn draw(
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
            (((1. + value.max(1e-4).log10() / 4.).clamp(0., 1.) * b.height).max(2.) / 2.).round()
                as u32
                * 2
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

// Portable icon drawn from paths, independent of system emoji fonts.
pub struct TrashIcon;
impl canvas::Program<Msg> for TrashIcon {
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
        let path = Path::new(|p| {
            p.move_to(Point::new(2., 4.));
            p.line_to(Point::new(15., 4.));
            p.move_to(Point::new(5., 4.));
            p.line_to(Point::new(6., 2.));
            p.line_to(Point::new(11., 2.));
            p.line_to(Point::new(12., 4.));
            p.move_to(Point::new(4., 4.));
            p.line_to(Point::new(5., 15.));
            p.line_to(Point::new(12., 15.));
            p.line_to(Point::new(13., 4.));
            for x in [7., 10.] {
                p.move_to(Point::new(x, 7.));
                p.line_to(Point::new(x, 12.));
            }
        });
        f.stroke(
            &path,
            Stroke::default()
                .with_width(1.5)
                .with_color(theme.palette().text.scale_alpha(0.78)),
        );
        vec![f.into_geometry()]
    }
}
