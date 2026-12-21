use super::{HZ, Msg, Settings};
use iced::{
    Point, Rectangle, Renderer, Theme, mouse,
    widget::{
        Action,
        canvas::{self, Event, Frame, Path, Stroke},
    },
};
pub struct Curve(pub Settings);
fn gain(y: f32, h: f32) -> i16 {
    (((h / 2. - y) * 24. / (h - 60.)).round() as i16).clamp(-12, 12)
}
impl canvas::Program<Msg> for Curve {
    type State = Option<usize>;
    fn update(
        &self,
        drag: &mut Self::State,
        event: &Event,
        b: Rectangle,
        c: mouse::Cursor,
    ) -> Option<Action<Msg>> {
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
                    let i = ((p.x / b.width * 10.) as usize).min(9);
                    if !reset {
                        *drag = Some(i)
                    }
                    i
                } else {
                    (*drag)?
                };
                let mut s = self.0;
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
        _: &Self::State,
        r: &Renderer,
        t: &Theme,
        b: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut f = Frame::new(r, b.size());
        let p = t.palette();
        let h = b.height;
        let point = |i: usize| {
            Point::new(
                (i as f32 + 0.5) * b.width / 10.,
                h / 2. - self.0.gain[i] as f32 * (h - 60.) / 24.,
            )
        };
        let line = |a, b| Path::line(a, b);
        let grid = Stroke::default().with_color(p.text.scale_alpha(0.13));
        f.stroke(
            &line(Point::new(0., h / 2.), Point::new(b.width, h / 2.)),
            grid,
        );
        for (i, hz) in HZ.iter().enumerate() {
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
                format!("{}k", hz / 1000)
            } else {
                hz.to_string()
            };
            for (content, y) in [
                (label, h - 12.),
                (format!("{:+}", self.0.gain[i]), a.y - 16.),
            ] {
                f.fill_text(canvas::Text {
                    content,
                    position: Point::new(a.x, y),
                    color: p.text,
                    size: 12.into(),
                    align_x: iced::alignment::Horizontal::Center.into(),
                    align_y: iced::alignment::Vertical::Center,
                    ..Default::default()
                });
            }
        }
        for i in 0..10 {
            for (rad, color) in [
                (11., p.primary.scale_alpha(0.12)),
                (6., p.primary),
                (3., p.background),
            ] {
                f.fill(&Path::circle(point(i), rad), color)
            }
        }
        vec![f.into_geometry()]
    }
}
#[test]
fn endpoints() {
    assert_eq!(
        [gain(30., 200.), gain(100., 200.), gain(170., 200.)],
        [12, 0, -12]
    );
}
