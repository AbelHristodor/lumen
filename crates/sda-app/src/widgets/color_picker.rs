//! The drag surface of the color picker: a saturation and value square with
//! a hue strip under it. It holds no color itself. The caller passes the
//! hue, saturation and value to show and gets every change as a message.

use crate::ui_theme;
use iced::mouse;
use iced::widget::canvas::{self, Canvas, Event, Frame, Geometry, Path, Stroke, gradient};
use iced::{Color, Element, Point, Rectangle, Renderer, Size, Theme};

pub const WIDTH: f32 = 240.0;
const SV_H: f32 = 150.0;
const GAP: f32 = 10.0;
const HUE_H: f32 = 14.0;
const HEIGHT: f32 = SV_H + GAP + HUE_H;
const RADIUS: f32 = 4.0;

/// Hue in degrees from 0 to 360, saturation and value from 0 to 1.
pub type Hsv = (f32, f32, f32);

/// Which part a held mouse button is dragging.
#[derive(Default, Clone, Copy, PartialEq)]
enum Drag {
    #[default]
    None,
    Square,
    Hue,
}

struct Surface<'a, M> {
    hsv: Hsv,
    on_change: Box<dyn Fn(Hsv) -> M + 'a>,
}

/// The fully saturated color of a hue.
fn pure(hue: f32) -> Color {
    let c = sda_core::theme::Rgba::from_hsv(hue, 1.0, 1.0);
    Color::from_rgb8(c.r, c.g, c.b)
}

impl<M> canvas::Program<M> for Surface<'_, M> {
    type State = Drag;

    fn update(
        &self,
        drag: &mut Drag,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<M>> {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                // A new press ends any drag whose release was lost, for
                // example when the window lost focus with the button held.
                *drag = Drag::None;
                let p = cursor.position_in(bounds)?;
                *drag = if p.y <= SV_H {
                    Drag::Square
                } else if p.y >= SV_H + GAP {
                    Drag::Hue
                } else {
                    return None;
                };
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                *drag = Drag::None;
                return None;
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if *drag != Drag::None => {}
            _ => return None,
        }
        // A drag keeps going outside the surface and sticks to its edge.
        let p = cursor.position()?;
        let x = ((p.x - bounds.x) / bounds.width).clamp(0.0, 1.0);
        let y = ((p.y - bounds.y) / SV_H).clamp(0.0, 1.0);
        let (h, s, v) = self.hsv;
        let hsv = match drag {
            Drag::Square => (h, x, 1.0 - y),
            Drag::Hue => (x * 360.0, s, v),
            Drag::None => return None,
        };
        Some(canvas::Action::publish((self.on_change)(hsv)).and_capture())
    }

    fn draw(
        &self,
        _drag: &Drag,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let (h, s, v) = self.hsv;

        // White to the pure hue from left to right, then black rising from
        // the bottom over it.
        // ponytail: the renderer blends gradient stops in its own color
        // space, so the square is a close guide and not exact. The swatch
        // beside the hex field shows the true color. Draw a cell grid if it
        // ever matters.
        let square = Path::rounded_rectangle(Point::ORIGIN, Size::new(w, SV_H), RADIUS.into());
        frame.fill(
            &square,
            gradient::Linear::new(Point::ORIGIN, Point::new(w, 0.0))
                .add_stop(0.0, Color::WHITE)
                .add_stop(1.0, pure(h)),
        );
        frame.fill(
            &square,
            gradient::Linear::new(Point::ORIGIN, Point::new(0.0, SV_H))
                .add_stop(0.0, Color::TRANSPARENT)
                .add_stop(1.0, Color::BLACK),
        );

        let top = SV_H + GAP;
        let strip =
            Path::rounded_rectangle(Point::new(0.0, top), Size::new(w, HUE_H), RADIUS.into());
        let mut hues = gradient::Linear::new(Point::new(0.0, top), Point::new(w, top));
        for i in 0..=6 {
            hues = hues.add_stop(i as f32 / 6.0, pure(i as f32 * 60.0));
        }
        frame.fill(&strip, hues);

        // Both handles are a white ring inside a dark ring so they show on
        // any color.
        let ring = |frame: &mut Frame, path: &Path, outer: &Path| {
            let dark = Color::from_rgba(0.0, 0.0, 0.0, 0.55);
            frame.stroke(outer, Stroke::default().with_color(dark).with_width(1.0));
            frame.stroke(
                path,
                Stroke::default().with_color(Color::WHITE).with_width(2.0),
            );
        };
        let at = Point::new(s * w, (1.0 - v) * SV_H);
        ring(&mut frame, &Path::circle(at, 6.0), &Path::circle(at, 7.5));
        let x = (h / 360.0 * w).clamp(3.0, w - 3.0);
        ring(
            &mut frame,
            &Path::rounded_rectangle(
                Point::new(x - 3.0, top - 2.0),
                Size::new(6.0, HUE_H + 4.0),
                2.0.into(),
            ),
            &Path::rounded_rectangle(
                Point::new(x - 4.5, top - 3.5),
                Size::new(9.0, HUE_H + 7.0),
                3.0.into(),
            ),
        );

        let edge = Stroke::default()
            .with_color(ui_theme::palette().muted)
            .with_width(1.0);
        frame.stroke(&square, edge);
        frame.stroke(&strip, edge);
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        drag: &Drag,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if *drag != Drag::None || cursor.is_over(bounds) {
            mouse::Interaction::Crosshair
        } else {
            mouse::Interaction::default()
        }
    }
}

/// The square and the strip showing `hsv`. `on_change` gets the new values
/// on every press and drag.
pub fn surface<'a, M: 'a>(hsv: Hsv, on_change: impl Fn(Hsv) -> M + 'a) -> Element<'a, M> {
    Canvas::new(Surface {
        hsv,
        on_change: Box::new(on_change),
    })
    .width(WIDTH)
    .height(HEIGHT)
    .into()
}
