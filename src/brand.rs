use crate::Msg;
use iced::{
    Point, Rectangle, Renderer, Theme, mouse,
    widget::canvas::{self, LineCap, LineJoin, Path, Stroke},
};
const POINTS: [(f32, f32); 7] = [
    (15., 46.),
    (27., 46.),
    (37., 26.),
    (53., 69.),
    (66., 36.),
    (72., 46.),
    (81., 46.),
];
const BG: [u8; 3] = [23, 22, 20];
const FG: [u8; 3] = [255, 102, 51];

pub fn orange() -> iced::Color {
    iced::Color::from_rgb8(FG[0], FG[1], FG[2])
}

/// In-app mark only. Cache per accent and size; the native icon remains fixed.
pub struct Mark(pub Option<iced::Color>);
impl canvas::Program<Msg> for Mark {
    type State = crate::plot::PlotCache<iced::Color>;
    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let color = self.0.unwrap_or_else(|| theme.palette().primary);
        state.draw(color, renderer, bounds, |f| {
            let scale = bounds.width.min(bounds.height) / 96.;
            let x = (bounds.width - scale * 96.) / 2.;
            let y = (bounds.height - scale * 96.) / 2.;
            let path = Path::new(|b| {
                for (i, (px, py)) in POINTS.into_iter().enumerate() {
                    let p = Point::new(x + px * scale, y + py * scale);
                    if i == 0 {
                        b.move_to(p);
                    } else {
                        b.line_to(p);
                    }
                }
            });
            f.stroke(
                &path,
                Stroke::default()
                    .with_width(8. * scale)
                    .with_color(color)
                    .with_line_cap(LineCap::Round)
                    .with_line_join(LineJoin::Round),
            );
        })
    }
}

// Supersample the same polyline for the tray and native window icon.
pub fn rgba(size: u32) -> Vec<u8> {
    let mut bytes = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let mut sum = [0u32; 4];
            for sy in 0..4 {
                for sx in 0..4 {
                    let px = (x as f32 + (sx as f32 + 0.5) / 4.) * 96. / size as f32;
                    let py = (y as f32 + (sy as f32 + 0.5) / 4.) * 96. / size as f32;
                    let dx = (px - 26.).clamp(0., 44.);
                    let dy = (py - 26.).clamp(0., 44.);
                    let inside = (px - (26. + dx)).powi(2) + (py - (26. + dy)).powi(2) <= 24. * 24.;
                    if !inside {
                        continue;
                    }
                    let lit = POINTS.windows(2).any(|p| {
                        let (ax, ay) = p[0];
                        let (bx, by) = p[1];
                        let (vx, vy) = (bx - ax, by - ay);
                        let t = ((px - ax) * vx + (py - ay) * vy) / (vx * vx + vy * vy);
                        let t = t.clamp(0., 1.);
                        (px - ax - vx * t).powi(2) + (py - ay - vy * t).powi(2) <= 16.
                    });
                    let color = if lit { FG } else { BG };
                    for i in 0..3 {
                        sum[i] += u32::from(color[i]);
                    }
                    sum[3] += 255;
                }
            }
            let covered = sum[3] / 255;
            for value in &sum[..3] {
                bytes.push(value.checked_div(covered).unwrap_or(0) as u8);
            }
            bytes.push((sum[3] / 16) as u8);
        }
    }
    bytes
}
#[test]
fn icon_is_valid_and_contains_brand_colors() {
    let data = rgba(32);
    assert_eq!(data.len(), 32 * 32 * 4);
    assert!(data.as_chunks::<4>().0.iter().any(|p| p[..3] == FG));
    assert!(data.as_chunks::<4>().0.iter().any(|p| p[3] == 0));
}

#[test]
fn in_app_mark_recolors_without_replacing_the_native_icon() {
    use iced::{Font, Pixels, Size, widget::canvas};
    use iced_core::renderer::{Headless, Style};
    use iced_runtime::{UserInterface, user_interface::Cache};

    let mut renderer = Renderer::new(Font::DEFAULT, Pixels(16.));
    let mut cache = Cache::new();
    let size = Size::new(96., 96.);
    let mut last = None;
    for index in [0, 1, 2, 0] {
        let look = crate::look::Look {
            colors: crate::look::STYLES[index].1.map(String::from),
            ..Default::default()
        };
        let theme = look.theme().unwrap();
        let palette = theme.palette();
        let expected = palette.primary.into_rgba8();
        let mut ui = UserInterface::build(
            canvas(Mark(None)).width(96).height(96),
            size,
            cache,
            &mut renderer,
        );
        ui.draw(
            &mut renderer,
            &theme,
            &Style {
                text_color: palette.text,
            },
            mouse::Cursor::Unavailable,
        );
        let pixels = Headless::screenshot(&mut renderer, Size::new(96, 96), 1., palette.background);
        assert!(pixels.as_chunks::<4>().0.contains(&expected));
        if let Some(previous) = last {
            assert!(!pixels.as_chunks::<4>().0.contains(&previous));
        }
        last = Some(expected);
        cache = ui.into_cache();
    }
    assert!(
        rgba(32)
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[..3] == FG)
    );
}
