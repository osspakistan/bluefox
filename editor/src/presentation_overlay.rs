//! Live vector feedback drawn over the composited page.
//!
//! The page bitmap is recomposed on a background thread only after a mark is
//! committed. Strokes in progress, the laser, and marks still waiting for that
//! bitmap are painted here as GPU paths, so they follow the pointer each frame.

use gpui::{
    BorderStyle, Bounds, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, Point as Position,
    Rgba, StrokeOptions, Window, fill, outline, point, px, rgba,
};

use crate::annotation_scene::{Mark, Point};

#[derive(Clone, Copy)]
pub(crate) struct Layer(pub(crate) Bounds<Pixels>);

impl Layer {
    fn at(self, p: Point) -> Position<Pixels> {
        point(
            self.0.origin.x + self.0.size.width * p.0,
            self.0.origin.y + self.0.size.height * p.1,
        )
    }

    fn rect(self, a: Point, b: Point) -> Bounds<Pixels> {
        Bounds::from_corners(
            self.at(Point(a.0.min(b.0), a.1.min(b.1))),
            self.at(Point(a.0.max(b.0), a.1.max(b.1))),
        )
    }

    /// Line and dot sizes are fractions of the page width, as in the compositor.
    fn width(self, fraction: f32) -> Pixels {
        self.0.size.width * fraction
    }

    fn stroke(self, points: &[Point], color: Rgba, width: Pixels, window: &mut Window) {
        match points {
            [] => {}
            [only] => self.dot(*only, color, width, window),
            [first, rest @ ..] => {
                let mut path =
                    PathBuilder::stroke(width).with_style(PathStyle::Stroke(StrokeOptions {
                        line_width: f32::from(width),
                        line_cap: LineCap::Round,
                        line_join: LineJoin::Round,
                        ..StrokeOptions::default()
                    }));
                path.move_to(self.at(*first));
                for p in rest {
                    path.line_to(self.at(*p));
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            }
        }
    }

    fn dot(self, at: Point, color: Rgba, size: Pixels, window: &mut Window) {
        let center = self.at(at);
        let half = size / 2.0;
        let bounds = Bounds::from_corners(
            point(center.x - half, center.y - half),
            point(center.x + half, center.y + half),
        );
        window.paint_quad(fill(bounds, color).corner_radii(half));
    }

    /// Dims the page outside the ellipse that fits the dragged box.
    fn spotlight(self, a: Point, b: Point, window: &mut Window) {
        let hole = self.rect(a, b);
        let (rx, ry) = (hole.size.width / 2.0, hole.size.height / 2.0);
        if rx <= px(0.0) || ry <= px(0.0) {
            return;
        }
        let (cx, cy) = (hole.origin.x + rx, hole.origin.y + ry);
        // Control point distance that makes four cubics match an ellipse.
        let (kx, ky) = (rx * 0.5523, ry * 0.5523);
        let page = self.0;
        let right = page.origin.x + page.size.width;
        let bottom = page.origin.y + page.size.height;

        let mut path = PathBuilder::fill();
        path.move_to(page.origin);
        path.line_to(point(right, page.origin.y));
        path.line_to(point(right, bottom));
        path.line_to(point(page.origin.x, bottom));
        path.close();
        path.move_to(point(cx + rx, cy));
        path.cubic_bezier_to(
            point(cx, cy + ry),
            point(cx + rx, cy + ky),
            point(cx + kx, cy + ry),
        );
        path.cubic_bezier_to(
            point(cx - rx, cy),
            point(cx - kx, cy + ry),
            point(cx - rx, cy + ky),
        );
        path.cubic_bezier_to(
            point(cx, cy - ry),
            point(cx - rx, cy - ky),
            point(cx - kx, cy - ry),
        );
        path.cubic_bezier_to(
            point(cx + rx, cy),
            point(cx + kx, cy - ry),
            point(cx + rx, cy - ky),
        );
        path.close();
        if let Ok(path) = path.build() {
            window.paint_path(path, rgba(0x090d1b9a));
        }
    }

    pub(crate) fn mark(self, mark: &Mark, window: &mut Window) {
        match mark {
            Mark::Ink {
                points,
                color: [r, g, b],
                highlighter,
            } => {
                let (alpha, size) = if *highlighter {
                    (82, 0.025)
                } else {
                    (255, 0.005)
                };
                let color = rgba(u32::from_be_bytes([*r, *g, *b, alpha]));
                self.stroke(points, color, self.width(size), window);
            }
            Mark::Arrow(a, b, [r, g, blue]) => {
                let color = rgba(u32::from_be_bytes([*r, *g, *blue, 255]));
                let width = self.width(0.0045);
                self.stroke(&[*a, *b], color, width, window);
                let w = f32::from(self.0.size.width);
                let h = f32::from(self.0.size.height);
                let (dx, dy) = ((b.0 - a.0) * w, (b.1 - a.1) * h);
                let len = dx.hypot(dy);
                if len > 2.0 {
                    let head = (w * 0.026).min(len * 0.5);
                    for side in [-1.0, 1.0] {
                        let from = Point(
                            b.0 - (dx + side * dy * 0.55) / len * head / w,
                            b.1 - (dy - side * dx * 0.55) / len * head / h,
                        );
                        self.stroke(&[from, *b], color, width, window);
                    }
                }
            }
            Mark::Spotlight(a, b) => self.spotlight(*a, *b, window),
            // A real blur needs the page pixels. Until the bitmap arrives the
            // area is frosted, so covered content does not flash into view.
            Mark::Blur(a, b, _) => {
                window.paint_quad(fill(self.rect(*a, *b), rgba(0xd9dde6ee)));
            }
            Mark::Cover(a, b) => {
                window.paint_quad(fill(self.rect(*a, *b), rgba(0x1a1a1aff)));
            }
            // Text appears with the composited bitmap.
            Mark::Text { .. } => {}
        }
    }

    pub(crate) fn outline(self, a: Point, b: Point, window: &mut Window) {
        window.paint_quad(outline(
            self.rect(a, b),
            rgba(0xa67c52ff),
            BorderStyle::Dashed,
        ));
    }

    /// The box and drag handles of the selected mark.
    pub(crate) fn selection(self, mark: &Mark, window: &mut Window) {
        let blue = rgba(0xa67c52ff);
        // An arrow is selected by its ends alone; a box around it would mislead.
        if !matches!(mark, Mark::Arrow(..)) {
            let (a, b) = mark.bounds();
            let pad = px(3.0);
            let mut bounds = self.rect(a, b);
            bounds.origin.x -= pad;
            bounds.origin.y -= pad;
            bounds.size.width += pad * 2.0;
            bounds.size.height += pad * 2.0;
            window.paint_quad(outline(bounds, blue, BorderStyle::Solid));
        }
        for at in mark.handles() {
            self.dot(at, blue, px(11.0), window);
            self.dot(at, rgba(0xffffffff), px(6.0), window);
        }
    }

    pub(crate) fn laser(self, trail: &[Point], opacity: f32, window: &mut Window) {
        if opacity <= 0.0 {
            return;
        }
        let red = |alpha: f32| Rgba {
            r: 1.0,
            g: 65.0 / 255.0,
            b: 85.0 / 255.0,
            a: alpha * opacity,
        };
        for (index, pair) in trail.windows(2).enumerate() {
            let fade = (index + 1) as f32 / trail.len() as f32;
            self.stroke(pair, red(fade * 0.7), self.width(0.005), window);
        }
        if let Some(tip) = trail.last().copied() {
            self.dot(tip, red(0.25), self.width(0.027), window);
            self.dot(tip, red(1.0), self.width(0.013), window);
            self.dot(
                tip,
                Rgba {
                    r: 1.0,
                    g: 222.0 / 255.0,
                    b: 224.0 / 255.0,
                    a: opacity,
                },
                self.width(0.006),
                window,
            );
        }
    }
}
