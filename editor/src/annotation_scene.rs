//! Page-relative annotations and the shared screen/export compositor.

use cosmic_text::{Attrs, Buffer, Color, FontSystem, Metrics, Shaping, SwashCache};
use image::{Rgba, RgbaImage, imageops};
use tiny_skia::{
    FillRule, LineCap, LineJoin, Paint, PathBuilder, PixmapMut, Rect, Stroke, Transform,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Point(pub f32, pub f32);

impl Point {
    pub(crate) fn distance(self, other: Self) -> f32 {
        (self.0 - other.0).hypot(self.1 - other.1)
    }

    fn offset(&mut self, by: Self) {
        self.0 += by.0;
        self.1 += by.1;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Mark {
    Ink {
        points: Vec<Point>,
        color: [u8; 3],
        highlighter: bool,
    },
    Arrow(Point, Point, [u8; 3]),
    Spotlight(Point, Point),
    Blur(Point, Point, f32),
    Cover(Point, Point),
    Text {
        at: Point,
        text: String,
        color: [u8; 3],
        size: f32,
        /// Width and height of the label, as fractions of the page.
        extent: Point,
    },
}

impl Mark {
    pub(crate) fn hit(&self, p: Point) -> bool {
        let near_segment = |a: Point, b: Point, radius| {
            let dx = b.0 - a.0;
            let dy = b.1 - a.1;
            let span = dx * dx + dy * dy;
            let fraction = if span <= f32::EPSILON {
                0.0
            } else {
                ((p.0 - a.0) * dx + (p.1 - a.1) * dy) / span
            };
            let t = fraction.clamp(0.0, 1.0);
            p.distance(Point(a.0 + t * dx, a.1 + t * dy)) < radius
        };
        match self {
            Self::Ink {
                points,
                highlighter,
                ..
            } => {
                let radius = if *highlighter { 0.025 } else { 0.015 };
                points.iter().any(|at| p.distance(*at) < radius)
                    || points.windows(2).any(|pair| match pair {
                        [a, b] => near_segment(*a, *b, radius),
                        _ => false,
                    })
            }
            Self::Arrow(a, b, _) => near_segment(*a, *b, 0.018),
            Self::Spotlight(a, b) | Self::Blur(a, b, _) | Self::Cover(a, b) => {
                let pad = 0.008;
                (a.0.min(b.0) - pad..=a.0.max(b.0) + pad).contains(&p.0)
                    && (a.1.min(b.1) - pad..=a.1.max(b.1) + pad).contains(&p.1)
            }
            Self::Text { .. } => {
                let (a, b) = self.bounds();
                (a.0..=b.0).contains(&p.0) && (a.1..=b.1).contains(&p.1)
            }
        }
    }

    /// Top left and bottom right corners, as page fractions.
    pub(crate) fn bounds(&self) -> (Point, Point) {
        let around = |points: &[Point]| {
            points.iter().fold(
                (Point(f32::MAX, f32::MAX), Point(f32::MIN, f32::MIN)),
                |(a, b), p| {
                    (
                        Point(a.0.min(p.0), a.1.min(p.1)),
                        Point(b.0.max(p.0), b.1.max(p.1)),
                    )
                },
            )
        };
        match self {
            Self::Ink { points, .. } => around(points),
            Self::Arrow(a, b, _)
            | Self::Spotlight(a, b)
            | Self::Blur(a, b, _)
            | Self::Cover(a, b) => around(&[*a, *b]),
            Self::Text { at, extent, .. } => (*at, Point(at.0 + extent.0, at.1 + extent.1)),
        }
    }

    /// The points that resize this mark: both ends of an arrow, or the corners of a box.
    pub(crate) fn handles(&self) -> Vec<Point> {
        match self {
            Self::Arrow(a, b, _) => vec![*a, *b],
            Self::Spotlight(..) | Self::Blur(..) | Self::Cover(..) => {
                let (a, b) = self.bounds();
                vec![a, Point(b.0, a.1), b, Point(a.0, b.1)]
            }
            Self::Ink { .. } | Self::Text { .. } => Vec::new(),
        }
    }

    pub(crate) fn set_ends(&mut self, from: Point, to: Point) {
        if let Self::Arrow(a, b, _)
        | Self::Spotlight(a, b)
        | Self::Blur(a, b, _)
        | Self::Cover(a, b) = self
        {
            (*a, *b) = (from, to);
        }
    }

    pub(crate) fn set_color(&mut self, to: [u8; 3]) {
        if let Self::Ink { color, .. } | Self::Arrow(_, _, color) | Self::Text { color, .. } = self
        {
            *color = to;
        }
    }

    pub(crate) fn move_by(&mut self, by: Point) {
        match self {
            Self::Ink { points, .. } => points.iter_mut().for_each(|p| p.offset(by)),
            Self::Text { at, .. } => at.offset(by),
            Self::Arrow(a, b, _)
            | Self::Spotlight(a, b)
            | Self::Blur(a, b, _)
            | Self::Cover(a, b) => {
                a.offset(by);
                b.offset(by);
            }
        }
    }
}

pub(crate) fn crop_box(
    a: Point,
    b: Point,
    width: u32,
    height: u32,
) -> Option<(u32, u32, u32, u32)> {
    if a.0.max(b.0) <= 0.0 || a.0.min(b.0) >= 1.0 || a.1.max(b.1) <= 0.0 || a.1.min(b.1) >= 1.0 {
        return None;
    }
    let x = |v: f32| v.clamp(0.0, 1.0) * width as f32;
    let y = |v: f32| v.clamp(0.0, 1.0) * height as f32;
    let left = x(a.0.min(b.0)).floor() as u32;
    let right = x(a.0.max(b.0)).ceil() as u32;
    let top = y(a.1.min(b.1)).floor() as u32;
    let bottom = y(a.1.max(b.1)).ceil() as u32;
    (right > left && bottom > top).then_some((left, top, right - left, bottom - top))
}

#[derive(Default)]
pub(crate) struct Compositor {
    text: Option<(FontSystem, SwashCache)>,
}

impl Compositor {
    pub(crate) fn compose(
        &mut self,
        base: &RgbaImage,
        marks: impl IntoIterator<Item = impl std::borrow::Borrow<Mark>>,
        laser: &[Point],
        opacity: f32,
    ) -> RgbaImage {
        let mut image = base.clone();
        for mark in marks {
            self.paint(&mut image, mark.borrow());
        }
        if opacity > 0.0 {
            let alpha = (opacity * 255.0) as u8;
            let width = image.width() as f32;
            for (index, pair) in laser.windows(2).enumerate() {
                if let [a, b] = pair {
                    let fade = (index + 1) as f32 / laser.len() as f32;
                    stroke(
                        &mut image,
                        &[*a, *b],
                        [255, 65, 85, (alpha as f32 * fade * 0.7) as u8],
                        width * 0.005,
                    );
                }
            }
            if let Some(tip) = laser.last().copied() {
                stroke(&mut image, &[tip], [255, 65, 85, alpha / 4], width * 0.027);
                stroke(&mut image, &[tip], [255, 65, 85, alpha], width * 0.013);
                stroke(&mut image, &[tip], [255, 222, 224, alpha], width * 0.006);
            }
        }
        image
    }

    fn paint(&mut self, image: &mut RgbaImage, mark: &Mark) {
        let w = image.width() as f32;
        let h = image.height() as f32;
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
                stroke(image, points, [*r, *g, *b, alpha], w * size);
            }
            Mark::Arrow(a, b, [r, g, blue]) => {
                let dx = (b.0 - a.0) * w;
                let dy = (b.1 - a.1) * h;
                let len = dx.hypot(dy);
                let color = [*r, *g, *blue, 255];
                stroke(image, &[*a, *b], color, w * 0.0045);
                if len > 2.0 {
                    let head = (w * 0.026).min(len * 0.5);
                    for side in [-1.0, 1.0] {
                        let from = Point(
                            b.0 - (dx + side * dy * 0.55) / len * head / w,
                            b.1 - (dy - side * dx * 0.55) / len * head / h,
                        );
                        stroke(image, &[from, *b], color, w * 0.0045);
                    }
                }
            }
            Mark::Blur(a, b, strength) => {
                if let Some((x, y, width, height)) = crop_box(*a, *b, image.width(), image.height())
                {
                    let region = imageops::crop_imm(image, x, y, width, height).to_image();
                    let blurred = imageops::blur(&region, w * strength);
                    imageops::replace(image, &blurred, i64::from(x), i64::from(y));
                }
            }
            Mark::Cover(a, b) => {
                if let Some((x, y, width, height)) = crop_box(*a, *b, image.width(), image.height())
                {
                    // Write opaque pixels instead of antialiasing, including at the cover edges.
                    for yy in y..y + height {
                        for xx in x..x + width {
                            image.put_pixel(xx, yy, Rgba([26, 26, 26, 255]));
                        }
                    }
                }
            }
            Mark::Spotlight(a, b) => {
                if let Some((x, y, width, height)) = crop_box(*a, *b, image.width(), image.height())
                {
                    let Some(page) = Rect::from_xywh(0.0, 0.0, w, h) else {
                        return;
                    };
                    let Some(opening) =
                        Rect::from_xywh(x as f32, y as f32, width as f32, height as f32)
                    else {
                        return;
                    };
                    let mut path = PathBuilder::new();
                    path.push_rect(page);
                    path.push_oval(opening);
                    if let (Some(mut pixmap), Some(path)) = (pixmap(image), path.finish()) {
                        pixmap.fill_path(
                            &path,
                            &paint([9, 13, 27, 154]),
                            FillRule::EvenOdd,
                            Transform::identity(),
                            None,
                        );
                    }
                }
            }
            Mark::Text {
                at,
                text,
                color,
                size,
                ..
            } => {
                let (mut buffer, text_width, text_height, padding) =
                    self.layout(w, *at, text, *size);
                let x = at.0 * w;
                let y = at.1 * h;
                fill(
                    image,
                    x,
                    y,
                    text_width + padding * 2.0,
                    text_height + padding,
                    [252, 253, 255, 248],
                );
                fill(
                    image,
                    x,
                    y,
                    padding * 0.32,
                    text_height + padding,
                    [color[0], color[1], color[2], 255],
                );
                let Some((fonts, cache)) = self.text.as_mut() else {
                    return;
                };
                buffer.draw(
                    fonts,
                    cache,
                    Color::rgb(26, 26, 26),
                    |sx, sy, cw, ch, color| {
                        let (r, g, b, a) = color.as_rgba_tuple();
                        for yy in 0..ch {
                            for xx in 0..cw {
                                let dx = sx + (x + padding) as i32 + xx as i32;
                                let dy = sy + (y + padding * 0.4) as i32 + yy as i32;
                                if let Some(pixel) =
                                    image.get_pixel_mut_checked(dx as u32, dy as u32)
                                {
                                    let opacity = u32::from(a);
                                    for (channel, src) in pixel.0.iter_mut().zip([r, g, b]) {
                                        *channel = ((u32::from(*channel) * (255 - opacity)
                                            + u32::from(src) * opacity)
                                            / 255)
                                            as u8;
                                    }
                                }
                            }
                        }
                    },
                );
            }
        }
    }

    /// Loads the system fonts, which takes a moment the first time.
    pub(crate) fn warm_up(&mut self) {
        self.text
            .get_or_insert_with(|| (FontSystem::new(), SwashCache::new()));
    }

    /// The size a label will take, as fractions of a page of this size.
    pub(crate) fn measure(
        &mut self,
        (width, height): (u32, u32),
        at: Point,
        text: &str,
        size: f32,
    ) -> Point {
        let (w, h) = (width.max(1) as f32, height.max(1) as f32);
        let (_, text_width, text_height, padding) = self.layout(w, at, text, size);
        Point(
            (text_width + padding * 2.0) / w,
            (text_height + padding) / h,
        )
    }

    fn layout(
        &mut self,
        page_width: f32,
        at: Point,
        text: &str,
        size: f32,
    ) -> (Buffer, f32, f32, f32) {
        let (fonts, _) = self
            .text
            .get_or_insert_with(|| (FontSystem::new(), SwashCache::new()));
        let font_size = page_width * size;
        let padding = font_size * 0.4;
        let max_width = (page_width * 0.55)
            .min((1.0 - at.0) * page_width - padding * 2.0)
            .max(font_size * 3.0);
        let mut buffer = Buffer::new(fonts, Metrics::new(font_size, font_size * 1.36));
        buffer.set_size(Some(max_width), None);
        buffer.set_text(
            text,
            &Attrs::new().weight(cosmic_text::Weight::SEMIBOLD),
            Shaping::Advanced,
            None,
        );
        buffer.shape_until_scroll(fonts, false);
        let (width, height) =
            buffer
                .layout_runs()
                .fold((0.0_f32, font_size), |(width, height), run| {
                    (
                        width.max(run.line_w),
                        height.max(run.line_top + run.line_height),
                    )
                });
        (buffer, width, height, padding)
    }
}

fn pixmap(image: &mut RgbaImage) -> Option<PixmapMut<'_>> {
    let (width, height) = image.dimensions();
    PixmapMut::from_bytes(image.as_mut(), width, height)
}

fn paint([r, g, b, alpha]: [u8; 4]) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(r, g, b, alpha);
    paint
}

fn fill(image: &mut RgbaImage, x: f32, y: f32, w: f32, h: f32, color: [u8; 4]) {
    if let (Some(mut pixmap), Some(rect)) = (pixmap(image), Rect::from_xywh(x, y, w, h)) {
        pixmap.fill_rect(rect, &paint(color), Transform::identity(), None);
    }
}

fn stroke(image: &mut RgbaImage, points: &[Point], color: [u8; 4], thickness: f32) {
    let Some(start) = points.first() else { return };
    let w = image.width() as f32;
    let h = image.height() as f32;
    let mut path = PathBuilder::new();
    if points.len() == 1 {
        if let Some(circle) = Rect::from_xywh(
            start.0 * w - thickness / 2.0,
            start.1 * h - thickness / 2.0,
            thickness,
            thickness,
        ) {
            path.push_oval(circle);
        }
        if let (Some(mut pixmap), Some(path)) = (pixmap(image), path.finish()) {
            pixmap.fill_path(
                &path,
                &paint(color),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
        return;
    }
    path.move_to(start.0 * w, start.1 * h);
    for point in points.iter().skip(1) {
        path.line_to(point.0 * w, point.1 * h);
    }
    if let (Some(mut pixmap), Some(path)) = (pixmap(image), path.finish()) {
        pixmap.stroke_path(
            &path,
            &paint(color),
            &Stroke {
                width: thickness,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default()
            },
            Transform::identity(),
            None,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> RgbaImage {
        RgbaImage::from_fn(128, 128, |x, _| {
            if x % 10 < 5 {
                Rgba([20, 35, 52, 255])
            } else {
                Rgba([255, 255, 255, 255])
            }
        })
    }

    #[test]
    fn solid_cover_replaces_every_pixel_in_the_selected_box() {
        let page = sample();
        let rendered = Compositor::default().compose(
            &page,
            [Mark::Cover(Point(0.25, 0.25), Point(0.75, 0.75))],
            &[],
            0.0,
        );
        assert!(
            imageops::crop_imm(&rendered, 32, 32, 64, 64)
                .to_image()
                .pixels()
                .all(|pixel| *pixel == Rgba([26, 26, 26, 255]))
        );
        assert_eq!(rendered.get_pixel(31, 32), page.get_pixel(31, 32));
        assert_ne!(rendered, page);
    }

    #[test]
    fn blur_only_changes_its_region() {
        let page = sample();
        let rendered = Compositor::default().compose(
            &page,
            [Mark::Blur(Point(0.25, 0.25), Point(0.75, 0.75), 0.03)],
            &[],
            0.0,
        );
        assert_ne!(rendered.get_pixel(55, 57), page.get_pixel(55, 57));
        assert_eq!(rendered.get_pixel(31, 57), page.get_pixel(31, 57));
    }

    #[test]
    fn screenshot_crop_clips_to_the_page_and_handles_reverse_drags() {
        assert_eq!(
            crop_box(Point(0.75, 0.75), Point(-0.2, 0.25), 200, 100),
            Some((0, 25, 150, 50))
        );
        assert_eq!(
            crop_box(Point(-0.2, 0.25), Point(-0.1, 0.5), 200, 100),
            None
        );
    }

    #[test]
    fn laser_vanishes_at_zero_opacity() {
        let page = sample();
        let trail = [Point(0.25, 0.25), Point(0.75, 0.75)];
        let mut compositor = Compositor::default();
        assert_ne!(
            compositor.compose(&page, std::iter::empty::<Mark>(), &trail, 1.0),
            page
        );
        assert_eq!(
            compositor.compose(&page, std::iter::empty::<Mark>(), &trail, 0.0),
            page
        );
    }
}
