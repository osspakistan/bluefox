//! The PDF view: every page in one scrolling column, rendered as it comes into view.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use gpui::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, ScrollHandle,
    StatefulInteractiveElement as _, Styled as _, Window, div, img, point, px, rgb,
};

use super::Reader;
use crate::page_look::PageLook;
use crate::reader_formats::{self, PdfPage};

const EDGE: f32 = 16.0;
const GAP: f32 = 12.0;
/// Room kept beside a page that fills the window.
const SIDES: f32 = 40.0;
/// PDF points to screen pixels, so that 100% is the size a Word page has.
const PIXELS_PER_POINT: f32 = 96.0 / 72.0;
/// Rendered pages kept on each side of the ones in view.
const KEPT: usize = 4;
const RENDERS_AT_ONCE: usize = 2;

pub(super) struct PdfView {
    pub bytes: Arc<[u8]>,
    pub pages: usize,
    /// Page sizes in points.
    pub sizes: Vec<(f32, f32)>,
    pub text: Vec<String>,
    pub show_text: bool,
    /// The page under the upper part of the window.
    pub current: usize,
    /// `None` is 100%, narrowed to fit a small window.
    pub zoom: Option<f32>,
    pub scroll: ScrollHandle,
    pub rendered: HashMap<usize, PdfPage>,
    pub rendering: HashSet<usize>,
    pub failed: HashSet<usize>,
    /// The colors the rendered pages have.
    pub look: PageLook,
    /// The pane's width, 0 before the first layout.
    pub width: f32,
}

impl PdfView {
    pub(super) fn new(pdf: reader_formats::Pdf) -> Self {
        Self {
            bytes: pdf.bytes,
            pages: pdf.pages,
            sizes: pdf.sizes,
            text: pdf.text,
            show_text: false,
            current: 0,
            zoom: None,
            scroll: ScrollHandle::new(),
            rendered: HashMap::from([(0, pdf.first)]),
            rendering: HashSet::new(),
            failed: HashSet::new(),
            look: PageLook::White,
            width: 0.0,
        }
    }

    fn size_of(&self, page: usize) -> (f32, f32) {
        self.sizes.get(page).copied().unwrap_or((612.0, 792.0))
    }

    /// The widest page, in pixels at 100%.
    fn natural_width(&self) -> f32 {
        (0..self.pages)
            .map(|page| self.size_of(page).0)
            .fold(1.0, f32::max)
            * PIXELS_PER_POINT
    }

    fn room(&self, window: &Window) -> f32 {
        let width = if self.width > 0.0 {
            self.width
        } else {
            f32::from(window.viewport_size().width)
        };
        (width - SIDES).max(100.0)
    }

    /// Screen pixels for each pixel at 100%.
    pub(super) fn scale(&self, window: &Window) -> f32 {
        self.zoom
            .unwrap_or_else(|| (self.room(window) / self.natural_width()).min(1.0))
    }

    pub(super) fn fit_width(&mut self, window: &Window) {
        let to = self.room(window) / self.natural_width();
        self.zoom_to(to, window);
    }

    /// Zooms and keeps the same part of the document in view.
    pub(super) fn zoom_to(&mut self, zoom: f32, window: &Window) {
        let zoom = zoom.clamp(0.35, 3.0);
        let factor = zoom / self.scale(window);
        let offset = self.scroll.offset();
        self.scroll
            .set_offset(point(offset.x * factor, offset.y * factor));
        self.zoom = Some(zoom);
    }

    fn page_height(&self, page: usize, scale: f32) -> f32 {
        self.size_of(page).1 * PIXELS_PER_POINT * scale
    }

    fn page_top(&self, page: usize, scale: f32) -> f32 {
        (0..page).fold(EDGE, |top, before| {
            top + self.page_height(before, scale) + GAP
        })
    }

    pub(super) fn scroll_y(&self) -> f32 {
        -f32::from(self.scroll.offset().y)
    }

    pub(super) fn scroll_by(&self, delta: f32) {
        let offset = self.scroll.offset();
        self.scroll
            .set_offset(point(offset.x, (offset.y - px(delta)).min(px(0.0))));
    }

    pub(super) fn jump(&mut self, page: usize, window: &Window) {
        let page = page.min(self.pages.saturating_sub(1));
        let top = self.page_top(page, self.scale(window)) - EDGE / 2.0;
        self.scroll
            .set_offset(point(self.scroll.offset().x, px(-top.max(0.0))));
        self.current = page;
    }

    /// The first and last pages in view.
    fn in_view(&self, window: &Window) -> (usize, usize) {
        let scale = self.scale(window);
        let height = match f32::from(self.scroll.bounds().size.height) {
            height if height > 0.0 => height,
            _ => f32::from(window.viewport_size().height),
        };
        let from = self.scroll_y();
        let (mut first, mut last, mut current) = (None, 0, None);
        let mut top = EDGE;
        for page in 0..self.pages {
            let bottom = top + self.page_height(page, scale);
            if bottom > from && first.is_none() {
                first = Some(page);
            }
            if bottom > from + height / 3.0 && current.is_none() {
                current = Some(page);
            }
            if top > from + height {
                break;
            }
            last = page;
            top = bottom + GAP;
        }
        let first = first.unwrap_or(last);
        (first, last.max(first))
    }

    fn page_at_reading_line(&self, window: &Window) -> usize {
        let scale = self.scale(window);
        let line = self.scroll_y() + f32::from(self.scroll.bounds().size.height) / 3.0;
        let mut bottom = EDGE;
        for page in 0..self.pages {
            bottom += self.page_height(page, scale) + GAP;
            if bottom > line {
                return page;
            }
        }
        self.pages.saturating_sub(1)
    }
}

impl Reader {
    /// Follows the scroll position, and asks for the pages that came into view.
    pub(super) fn follow_pdf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let document = self.open_request;
        let look = crate::theme::page_look(cx);
        let Some(pdf) = self.pdf.as_mut() else { return };
        if pdf.look != look {
            pdf.look = look;
            for (_, old) in pdf.rendered.drain() {
                cx.drop_image(old.image, Some(window));
            }
            pdf.rendering.clear();
        }
        pdf.current = pdf.page_at_reading_line(window);
        let (first, last) = pdf.in_view(window);
        let near = first.saturating_sub(KEPT)..=last + KEPT;
        let dropped: Vec<usize> = pdf
            .rendered
            .keys()
            .filter(|page| !near.contains(page))
            .copied()
            .collect();
        for page in dropped {
            if let Some(old) = pdf.rendered.remove(&page) {
                cx.drop_image(old.image, Some(window));
            }
        }
        // Pages in view first, then one ahead and one behind.
        let wanted = (first..=last).chain([last + 1]).chain(first.checked_sub(1));
        for page in wanted {
            if pdf.rendering.len() >= RENDERS_AT_ONCE {
                break;
            }
            if page >= pdf.pages
                || pdf.rendered.contains_key(&page)
                || pdf.failed.contains(&page)
                || !pdf.rendering.insert(page)
            {
                continue;
            }
            let bytes = pdf.bytes.clone();
            let render = cx
                .background_executor()
                .spawn(async move { reader_formats::pdf_page(&bytes, page, look) });
            cx.spawn(async move |reader, cx| {
                let result = render.await;
                let _ = reader.update(cx, |reader, cx| {
                    if reader.open_request != document
                        || reader.pdf.as_ref().is_some_and(|pdf| pdf.look != look)
                    {
                        return;
                    }
                    let Some(pdf) = reader.pdf.as_mut() else {
                        return;
                    };
                    pdf.rendering.remove(&page);
                    match result {
                        Ok(image) => {
                            pdf.rendered.insert(page, image);
                        }
                        Err(error) => {
                            pdf.failed.insert(page);
                            reader.error = Some(format!("Page {}: {error:#}", page + 1).into());
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
    }

    pub(super) fn pdf_pages(pdf: &PdfView, window: &Window) -> impl IntoElement + use<> {
        let scale = pdf.scale(window);
        let widest = pdf.natural_width() * scale;
        let pages = (0..pdf.pages).map(|page| {
            let width = pdf.size_of(page).0 * PIXELS_PER_POINT * scale;
            let height = pdf.page_height(page, scale);
            div()
                .flex_none()
                .w(px(width))
                .h(px(height))
                .bg(rgb(pdf.look.paper()))
                .children(
                    pdf.rendered
                        .get(&page)
                        .map(|page| img(page.image.clone()).w(px(width)).h(px(height))),
                )
        });
        let column = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(GAP))
            .py(px(EDGE))
            .min_w_full()
            .children(pages);
        let view = div().id("pdf-scroll").size_full().track_scroll(&pdf.scroll);
        // A page that fits cannot be pushed sideways.
        if widest <= pdf.room(window) {
            view.overflow_y_scroll().child(column)
        } else {
            view.overflow_scroll().child(column.w(px(widest + SIDES)))
        }
    }
}
