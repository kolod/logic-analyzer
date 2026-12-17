//! The vector icons of the interface, drawn with the canvas, so that no icon font or image is
//! needed and the icons follow the theme.

use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
use iced::{Element, Point, Rectangle, Renderer, Size, Theme, mouse};

use crate::app::Message;

/// The side of the square an icon is drawn in.
pub const SIZE: f32 = 20.0;

/// The icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    /// A ring with a dot: the settings of the capture.
    Capture,
    /// Three stacked boxes: the decoders.
    Decoders,
    /// A flag: the markers.
    Markers,
    /// A waste bin: remove.
    Trash,
    /// A pentagon arrow pointing down: a single marker.
    SingleMarker,
    /// Two squares on two lines: a pair marker.
    PairMarker,
    /// A cog: the settings.
    Settings,
    /// An arrow that points right: a collapsed block.
    ChevronRight,
    /// An arrow that points down: an expanded block.
    ChevronDown,
    /// Two arrows that point right: keep the capture in a tab of its own.
    Keep,
    /// A crosshair: pick a lane in the signal view.
    Pick,
}

/// What an icon draws: the strokes and fills of one icon, in the unit square `0..SIZE`.
#[derive(Debug, Clone, Copy)]
struct IconView {
    icon: Icon,
    active: bool,
    dimmed: bool,
}

/// The icon as a widget, in a square of [`SIZE`] pixels; `active` draws it in the accent colour.
pub fn icon<'a>(icon: Icon, active: bool) -> Element<'a, Message> {
    canvas::Canvas::new(IconView {
        icon,
        active,
        dimmed: false,
    })
    .width(SIZE)
    .height(SIZE)
    .into()
}

/// The icon in the colour of the text, faint when `dimmed` (the control is disabled).
pub fn plain_icon<'a>(icon: Icon, dimmed: bool) -> Element<'a, Message> {
    canvas::Canvas::new(IconView {
        icon,
        active: false,
        dimmed,
    })
    .width(SIZE)
    .height(SIZE)
    .into()
}

/// The paths of an icon, in the square `0..SIZE`: `(path, filled)`. Exposed for the tests, which
/// check that every icon stays inside its square.
fn paths(icon: Icon) -> Vec<(Path, bool)> {
    match icon {
        Icon::Capture => vec![
            (Path::circle(Point::new(10.0, 10.0), 7.5), false),
            (Path::circle(Point::new(10.0, 10.0), 3.2), true),
        ],
        Icon::Decoders => (0..3)
            .map(|i: u8| {
                let y = 2.0 + f32::from(i) * 6.0;
                (
                    Path::rounded_rectangle(
                        Point::new(2.5, y),
                        Size::new(15.0, 4.5),
                        iced::border::Radius::from(1.5),
                    ),
                    i == 1,
                )
            })
            .collect(),
        Icon::Markers => {
            let pole = Path::line(Point::new(5.0, 2.0), Point::new(5.0, 18.0));
            let flag = Path::new(|b| {
                b.move_to(Point::new(5.0, 3.0));
                b.line_to(Point::new(16.0, 7.0));
                b.line_to(Point::new(5.0, 10.0));
                b.close();
            });
            vec![(pole, false), (flag, true)]
        }
        Icon::SingleMarker => {
            let line = Path::line(Point::new(10.0, 12.0), Point::new(10.0, 19.0));
            let arrow = Path::new(|b| {
                b.move_to(Point::new(4.0, 2.0));
                b.line_to(Point::new(16.0, 2.0));
                b.line_to(Point::new(16.0, 8.0));
                b.line_to(Point::new(10.0, 13.0));
                b.line_to(Point::new(4.0, 8.0));
                b.close();
            });
            vec![(line, false), (arrow, true)]
        }
        Icon::PairMarker => vec![
            (
                Path::line(Point::new(7.0, 2.0), Point::new(7.0, 19.0)),
                false,
            ),
            (
                Path::line(Point::new(13.0, 2.0), Point::new(13.0, 19.0)),
                false,
            ),
            (
                Path::rectangle(Point::new(2.0, 2.0), Size::new(5.0, 5.0)),
                true,
            ),
            (
                Path::rectangle(Point::new(13.0, 2.0), Size::new(5.0, 5.0)),
                true,
            ),
        ],
        Icon::Trash => {
            let line = |x0: f32, y0: f32, x1: f32, y1: f32| {
                (Path::line(Point::new(x0, y0), Point::new(x1, y1)), false)
            };
            let handle = Path::new(|b| {
                b.move_to(Point::new(7.0, 5.0));
                b.line_to(Point::new(7.0, 3.0));
                b.line_to(Point::new(13.0, 3.0));
                b.line_to(Point::new(13.0, 5.0));
            });
            let body = Path::new(|b| {
                b.move_to(Point::new(5.0, 5.0));
                b.line_to(Point::new(6.0, 17.0));
                b.line_to(Point::new(14.0, 17.0));
                b.line_to(Point::new(15.0, 5.0));
            });
            vec![
                line(3.0, 5.0, 17.0, 5.0),
                (handle, false),
                (body, false),
                line(8.0, 8.0, 8.0, 15.0),
                line(12.0, 8.0, 12.0, 15.0),
            ]
        }
        Icon::Settings => {
            let mut parts = vec![
                (Path::circle(Point::new(10.0, 10.0), 6.0), false),
                (Path::circle(Point::new(10.0, 10.0), 2.4), false),
            ];
            // Eight teeth: short strokes outward from the ring.
            for tooth in 0..8_u8 {
                let angle = f32::from(tooth) * std::f32::consts::FRAC_PI_4;
                let (sin, cos) = angle.sin_cos();
                parts.push((
                    Path::line(
                        Point::new(10.0 + 6.0 * cos, 10.0 + 6.0 * sin),
                        Point::new(10.0 + 8.6 * cos, 10.0 + 8.6 * sin),
                    ),
                    false,
                ));
            }
            parts
        }
        Icon::ChevronRight => vec![(chevron([(7.0, 4.0), (13.0, 10.0), (7.0, 16.0)]), false)],
        Icon::ChevronDown => vec![(chevron([(4.0, 7.0), (10.0, 13.0), (16.0, 7.0)]), false)],
        Icon::Keep => vec![
            (chevron([(4.0, 5.0), (9.0, 10.0), (4.0, 15.0)]), false),
            (chevron([(11.0, 5.0), (16.0, 10.0), (11.0, 15.0)]), false),
        ],
        Icon::Pick => {
            let line = |x0: f32, y0: f32, x1: f32, y1: f32| {
                (Path::line(Point::new(x0, y0), Point::new(x1, y1)), false)
            };
            vec![
                (Path::circle(Point::new(10.0, 10.0), 5.5), false),
                line(10.0, 1.0, 10.0, 6.0),
                line(10.0, 14.0, 10.0, 19.0),
                line(1.0, 10.0, 6.0, 10.0),
                line(14.0, 10.0, 19.0, 10.0),
            ]
        }
    }
}

/// Two strokes that meet in a point.
fn chevron(points: [(f32, f32); 3]) -> Path {
    Path::new(|b| {
        let [(x0, y0), (x1, y1), (x2, y2)] = points;
        b.move_to(Point::new(x0, y0));
        b.line_to(Point::new(x1, y1));
        b.line_to(Point::new(x2, y2));
    })
}

impl canvas::Program<Message> for IconView {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let palette = theme.palette();
        let colour = if self.active {
            palette.primary
        } else if self.dimmed {
            palette.text.scale_alpha(0.4)
        } else {
            palette.text
        };
        let mut frame = Frame::new(renderer, bounds.size());
        // The icon is centred in the space it is given.
        // On whole pixels, so that the edges of the shapes fall between pixels and stay sharp.
        let dx = ((bounds.width - SIZE) / 2.0).max(0.0).round();
        let dy = ((bounds.height - SIZE) / 2.0).max(0.0).round();
        frame.translate(iced::Vector::new(dx, dy));
        for (path, filled) in paths(self.icon) {
            if filled {
                frame.fill(&path, colour);
            } else {
                frame.stroke(&path, Stroke::default().with_color(colour).with_width(2.0));
            }
        }
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_draws_inside_its_square_and_draws_something() {
        for icon in [
            Icon::Capture,
            Icon::Decoders,
            Icon::Markers,
            Icon::Trash,
            Icon::SingleMarker,
            Icon::PairMarker,
            Icon::Settings,
            Icon::ChevronRight,
            Icon::ChevronDown,
            Icon::Keep,
            Icon::Pick,
        ] {
            let list = paths(icon);
            assert!(!list.is_empty(), "{icon:?}");
            for (path, _) in list {
                // The control points of the path stay within 0..SIZE.
                let b = path_bounds(&path);
                assert!(
                    b.0 >= 0.0 && b.1 >= 0.0 && b.2 <= SIZE && b.3 <= SIZE,
                    "{icon:?}: {b:?}"
                );
            }
        }
    }

    /// `(min x, min y, max x, max y)` of the points of a path.
    fn path_bounds(path: &Path) -> (f32, f32, f32, f32) {
        use iced::widget::canvas::path::lyon_path::PathEvent;
        let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        let mut take = |p: iced::widget::canvas::path::lyon_path::math::Point| {
            b = (b.0.min(p.x), b.1.min(p.y), b.2.max(p.x), b.3.max(p.y));
        };
        for event in path.raw().iter() {
            match event {
                PathEvent::Begin { at } => take(at),
                PathEvent::Line { to, .. } => take(to),
                PathEvent::Quadratic { ctrl, to, .. } => {
                    take(ctrl);
                    take(to);
                }
                PathEvent::Cubic {
                    ctrl1, ctrl2, to, ..
                } => {
                    take(ctrl1);
                    take(ctrl2);
                    take(to);
                }
                PathEvent::End { .. } => {}
            }
        }
        b
    }
}
