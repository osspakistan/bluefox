//! Presentation mode: page-anchored markup over a read-only document.
//!
//! The bar has five buttons: Text, Draw, Hide, Point and Screenshot. Marks are edited directly: type on the page, drag a mark to move it, drag its
//! handles to resize it, press Delete to remove it. Options appear only when the
//! current tool or selection can use them.

use std::io::Write as _;
use std::{
    cell::Cell,
    collections::BTreeMap,
    io::Cursor,
    rc::Rc,
    sync::{Arc, Mutex},
    time::Duration,
};

use anyhow::{Context as _, Result};
use gpui::{
    AppContext as _, Bounds, Context, CursorStyle, Entity, EventEmitter, FocusHandle,
    Focusable as _, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, ParentElement as _, Pixels, Point as Position, Render, RenderImage,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window, canvas,
    div, img, px, rgba,
};
#[cfg(not(target_os = "linux"))]
use gpui::{ClipboardItem, Image, ImageFormat};
use gpui_base::Disableable as _;
use gpui_component::{
    button::{Button, ButtonVariants as _},
    input::{Input, InputEvent, InputState},
};
use image::{DynamicImage, Frame, ImageFormat as Format, RgbaImage, imageops};

use crate::{
    annotation_scene::{Compositor, Mark, Point, crop_box},
    chrome::icons::Icon,
    i18n::{Arg, MessageKey as M},
    language::{say, say_with},
    page_look::PageLook,
    presentation_overlay, reader_formats,
    theme::ChromeTheme,
};

#[derive(Clone)]
pub(crate) enum Source {
    Word(Arc<[u8]>, bluefox_fonts::FontDb),
    Pdf(Arc<[u8]>, usize),
}

impl Source {
    fn render(&self, page: usize) -> Result<(RgbaImage, usize)> {
        match self {
            Self::Pdf(bytes, count) => Ok((
                image::load_from_memory(&reader_formats::pdf_png(bytes, page)?)?.into_rgba8(),
                *count,
            )),
            Self::Word(bytes, fonts) => {
                let document =
                    bluefox::Document::open(bytes, fonts, &bluefox::Options::default())?.value;
                let page = document.page(page).context("This page is unavailable")?;
                let bitmap = bluefox_raster::render_page(page, document.fonts(), 132)?.value;
                let (width, height) = (bitmap.width(), bitmap.height());
                let image = RgbaImage::from_raw(width, height, bitmap.into_data())
                    .context("The Word page did not produce a complete image")?;
                Ok((image, document.page_count()))
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    /// No tool picked: click a mark to select it, drag to move it.
    Select,
    Text,
    Pen,
    Highlight,
    Arrow,
    Eraser,
    Hide,
    Point,
    Snip,
}

impl Tool {
    fn draws(self) -> bool {
        matches!(
            self,
            Self::Pen | Self::Highlight | Self::Arrow | Self::Eraser
        )
    }
}

const COLORS: &[([u8; 3], &str)] = &[
    ([166, 124, 82], "Tan"),
    ([251, 192, 45], "Yellow"),
    ([181, 74, 53], "Red"),
    ([255, 255, 255], "White"),
];

const TEXT_SIZES: [f32; 4] = [0.018, 0.023, 0.030, 0.040];
/// How close, in pixels, a press must be to a handle to resize.
const BLUR: f32 = 0.014;
const HANDLE_REACH: f32 = 10.0;

#[derive(Clone, Copy)]
enum DragKind {
    Move,
    /// The end that stays put while the other follows the pointer.
    Resize(Point),
}

enum Gesture {
    Draw(Mark),
    /// Rubbing marks off the page. One undo restores the whole stroke.
    Erase {
        recorded: bool,
    },
    /// Changes an existing mark. It leaves the page bitmap while it moves and
    /// is drawn live instead.
    Drag {
        index: usize,
        kind: DragKind,
        start: Point,
        original: Mark,
        live: Mark,
    },
    Area(Point, Point),
}

impl Gesture {
    fn lifted(&self) -> Option<usize> {
        match self {
            Self::Drag {
                index,
                original,
                live,
                ..
            } if original != live => Some(*index),
            _ => None,
        }
    }
}

/// A label being typed on the page.
struct Editing {
    at: Point,
    /// The mark being retyped, or `None` for a new label.
    index: Option<usize>,
}

#[derive(Default)]
struct PageMarks {
    marks: Vec<Mark>,
    undo: Vec<Vec<Mark>>,
    redo: Vec<Vec<Mark>>,
}

impl PageMarks {
    fn remember(&mut self) {
        if self.undo.len() >= 48 {
            self.undo.remove(0);
        }
        self.undo.push(self.marks.clone());
        self.redo.clear();
    }
}

/// The presenter pressed Done.
pub(crate) struct Done;

impl EventEmitter<Done> for Presentation {}

pub(crate) struct Presentation {
    source: Source,
    current: usize,
    count: usize,
    page: Option<Arc<RgbaImage>>,
    preview: Option<Arc<RenderImage>>,
    /// The colors the page was rendered in.
    look: PageLook,
    preview_revision: u64,
    preview_in_flight: bool,
    pending_marks: Vec<(u64, Mark)>,
    page_bounds: Rc<Cell<Bounds<Pixels>>>,
    marks: BTreeMap<usize, PageMarks>,
    compositor: Arc<Mutex<Compositor>>,
    gesture: Option<Gesture>,
    selected: Option<usize>,
    editing: Option<Editing>,
    tool: Tool,
    color: [u8; 3],
    text_size: f32,
    /// The pen, highlighter or eraser that Draw opens with.
    draw: Tool,
    /// Hide with a solid box instead of a blur.
    solid: bool,
    /// Point with a spotlight instead of a laser.
    spotlight: bool,
    laser: Vec<Point>,
    laser_alpha: f32,
    fade: Option<Task<()>>,
    hover: CursorStyle,
    input: Entity<InputState>,
    _input_events: Subscription,
    save_input: Entity<InputState>,
    _save_events: Subscription,
    save_bytes: Option<Vec<u8>>,
    area: Option<(Point, Point)>,
    zoom: f32,
    loading: bool,
    render_id: u64,
    status: Option<String>,
    focus: FocusHandle,
}

impl Presentation {
    pub(crate) fn new(
        source: Source,
        current: usize,
        count: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(say(M::ReaderTypeNote)));
        let events =
            cx.subscribe_in(
                &input,
                window,
                |this: &mut Self, _, event, window, cx| match event {
                    InputEvent::PressEnter { .. } => {
                        this.commit_text(cx);
                        window.focus(&this.focus, cx);
                    }
                    InputEvent::Blur => this.commit_text(cx),
                    _ => {}
                },
            );
        let save_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(say(M::ReaderPngPath)));
        let save_events = cx.subscribe_in(
            &save_input,
            window,
            |this: &mut Self, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.save_png(window, cx);
                }
            },
        );
        let compositor: Arc<Mutex<Compositor>> = Arc::default();
        let fonts = compositor.clone();
        cx.background_executor()
            .spawn(async move { fonts.lock().unwrap().warm_up() })
            .detach();
        let mut view = Self {
            source,
            current,
            count,
            input,
            _input_events: events,
            save_input,
            _save_events: save_events,
            save_bytes: None,
            page: None,
            preview: None,
            look: crate::theme::page_look(cx),
            preview_revision: 0,
            preview_in_flight: false,
            pending_marks: Vec::new(),
            page_bounds: Rc::default(),
            marks: BTreeMap::new(),
            compositor,
            gesture: None,
            selected: None,
            editing: None,
            tool: Tool::Select,
            color: COLORS[0].0,
            text_size: TEXT_SIZES[1],
            draw: Tool::Pen,
            solid: false,
            spotlight: false,
            laser: Vec::new(),
            laser_alpha: 0.0,
            fade: None,
            hover: CursorStyle::Arrow,
            area: None,
            zoom: 1.0,
            loading: false,
            render_id: 0,
            status: None,
            focus: cx.focus_handle(),
        };
        view.go(current, window, cx);
        window.focus(&view.focus, cx);
        view
    }

    pub(crate) fn page(&self) -> usize {
        self.current
    }

    fn go(&mut self, index: usize, window: &Window, cx: &mut Context<Self>) {
        if index >= self.count.max(1) || self.loading {
            return;
        }
        self.commit_text(cx);
        self.loading = true;
        self.status = Some("Rendering page…".into());
        self.render_id += 1;
        let request = self.render_id;
        let source = self.source.clone();
        let look = crate::theme::page_look(cx);
        self.look = look;
        let render = cx.background_executor().spawn(async move {
            source.render(index).map(|(mut page, count)| {
                look.recolor(page.as_mut(), false);
                (page, count)
            })
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = render.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.render_id != request {
                    return;
                }
                this.loading = false;
                match result {
                    Ok((page, count)) => {
                        this.current = index;
                        this.count = count;
                        this.page = Some(Arc::new(page));
                        if let Some(retired) = this.preview.take() {
                            cx.drop_image(retired, Some(window));
                        }
                        this.gesture = None;
                        this.laser.clear();
                        this.save_bytes = None;
                        this.selected = None;
                        this.editing = None;
                        this.area = None;
                        this.status = None;
                        this.refresh(cx);
                    }
                    Err(error) => this.status = Some(format!("Could not render the page: {error}")),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn point(bounds: Bounds<Pixels>, position: Position<Pixels>) -> Option<Point> {
        let w = f32::from(bounds.size.width);
        let h = f32::from(bounds.size.height);
        (w > 0.0 && h > 0.0).then(|| {
            Point(
                f32::from(position.x - bounds.origin.x) / w,
                f32::from(position.y - bounds.origin.y) / h,
            )
        })
    }

    fn position(&self, position: Position<Pixels>) -> Option<Point> {
        Self::point(self.page_bounds.get(), position)
            .map(|p| Point(p.0.clamp(0.0, 1.0), p.1.clamp(0.0, 1.0)))
    }

    fn page_marks(&self) -> &[Mark] {
        self.marks
            .get(&self.current)
            .map_or(&[], |page| page.marks.as_slice())
    }

    fn selection(&self) -> Option<&Mark> {
        self.selected.and_then(|index| self.page_marks().get(index))
    }

    /// Which resize handle of the selection is under the pointer.
    fn handle_at(&self, p: Point) -> Option<usize> {
        let size = self.page_bounds.get().size;
        let (w, h) = (f32::from(size.width), f32::from(size.height));
        self.selection()?
            .handles()
            .iter()
            .position(|at| ((at.0 - p.0) * w).hypot((at.1 - p.1) * h) <= HANDLE_REACH)
    }

    /// The mark that a press at `p` would pick up, if the tool allows it.
    fn grab_at(&self, p: Point) -> Option<(usize, DragKind)> {
        // Drawing tools draw across other marks.
        if matches!(
            self.tool,
            Tool::Pen | Tool::Highlight | Tool::Eraser | Tool::Point | Tool::Snip
        ) {
            return None;
        }
        if let (Some(index), Some(handle)) = (self.selected, self.handle_at(p)) {
            let handles = self.selection()?.handles();
            // The opposite corner, or the other end of an arrow.
            let anchor = handles[(handle + handles.len() / 2) % handles.len()];
            return Some((index, DragKind::Resize(anchor)));
        }
        let marks = self.page_marks();
        let on_selection = self
            .selected
            .filter(|&index| marks.get(index).is_some_and(|mark| mark.hit(p)));
        let index = match self.tool {
            Tool::Select => on_selection.or_else(|| marks.iter().rposition(|mark| mark.hit(p))),
            // Text tool: a label under the pointer is picked up, not typed over.
            Tool::Text => on_selection.or_else(|| {
                marks
                    .iter()
                    .rposition(|mark| matches!(mark, Mark::Text { .. }) && mark.hit(p))
            }),
            _ => on_selection,
        }?;
        Some((index, DragKind::Move))
    }

    /// Records the page for undo, changes it, and recomposes.
    fn edit(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Vec<Mark>)) {
        let page = self.marks.entry(self.current).or_default();
        page.remember();
        change(&mut page.marks);
        self.refresh(cx);
    }

    fn add(&mut self, mark: Mark, cx: &mut Context<Self>) {
        let page = self.marks.entry(self.current).or_default();
        page.remember();
        page.marks.push(mark.clone());
        // Drawn by the overlay until the bitmap that contains it arrives.
        self.pending_marks.push((self.preview_revision + 1, mark));
        self.selected =
            (!matches!(self.tool, Tool::Pen | Tool::Highlight)).then(|| page.marks.len() - 1);
        self.update_preview(cx);
    }

    fn history(&mut self, redo: bool, cx: &mut Context<Self>) {
        let Some(page) = self.marks.get_mut(&self.current) else {
            return;
        };
        let (from, to) = if redo {
            (&mut page.redo, &mut page.undo)
        } else {
            (&mut page.undo, &mut page.redo)
        };
        if let Some(marks) = from.pop() {
            to.push(std::mem::replace(&mut page.marks, marks));
            self.selected = None;
            self.refresh(cx);
        }
    }

    fn delete_selected(&mut self, cx: &mut Context<Self>) {
        let Some(index) = self.selected.take() else {
            return;
        };
        self.edit(cx, |marks| {
            if index < marks.len() {
                marks.remove(index);
            }
        });
    }

    fn clear(&mut self, cx: &mut Context<Self>) {
        self.selected = None;
        self.gesture = None;
        self.edit(cx, Vec::clear);
    }

    fn set_tool(&mut self, tool: Tool, cx: &mut Context<Self>) {
        self.commit_text(cx);
        if tool != Tool::Point {
            self.laser.clear();
            self.fade = None;
        }
        self.tool = tool;
        self.selected = None;
        if tool.draws() {
            self.draw = tool;
        }
        self.area = None;
        self.gesture = None;
        self.status = None;
        self.hover = self.idle_cursor();
        cx.notify();
    }

    fn set_color(&mut self, color: [u8; 3], cx: &mut Context<Self>) {
        self.color = color;
        if let Some(index) = self.selected {
            self.edit(cx, |marks| {
                if let Some(mark) = marks.get_mut(index) {
                    mark.set_color(color);
                }
            });
        }
        cx.notify();
    }

    fn step_text_size(&mut self, up: bool, cx: &mut Context<Self>) {
        let now = TEXT_SIZES
            .iter()
            .position(|size| *size >= self.text_size)
            .unwrap_or(1);
        let next = if up {
            (now + 1).min(TEXT_SIZES.len() - 1)
        } else {
            now.saturating_sub(1)
        };
        self.text_size = TEXT_SIZES[next];
        let Some(index) = self.selected else {
            cx.notify();
            return;
        };
        let new_size = self.text_size;
        let Some(dimensions) = self.page.as_ref().map(|page| page.dimensions()) else {
            return;
        };
        let compositor = self.compositor.clone();
        self.edit(cx, |marks| {
            if let Some(Mark::Text {
                at,
                text,
                size,
                extent,
                ..
            }) = marks.get_mut(index)
            {
                *size = new_size;
                *extent = compositor
                    .lock()
                    .unwrap()
                    .measure(dimensions, *at, text, new_size);
            }
        });
    }

    fn start_text(
        &mut self,
        at: Point,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let value = match index.and_then(|index| self.page_marks().get(index)) {
            Some(Mark::Text { text, .. }) => text.clone(),
            _ => String::new(),
        };
        self.editing = Some(Editing { at, index });
        self.selected = None;
        self.input
            .update(cx, |input, cx| input.set_value(value, window, cx));
        let input = self.input.clone();
        window.on_next_frame(move |window, cx| {
            window.focus(&input.read(cx).focus_handle(cx), cx);
        });
        cx.notify();
    }

    /// Puts the typed label on the page. Empty text removes a label.
    fn commit_text(&mut self, cx: &mut Context<Self>) {
        let Some(Editing { at, index }) = self.editing.take() else {
            return;
        };
        cx.notify();
        let typed: String = self
            .input
            .read(cx)
            .value()
            .trim()
            .chars()
            .take(240)
            .collect();
        let Some(dimensions) = self.page.as_ref().map(|page| page.dimensions()) else {
            return;
        };
        if typed.is_empty() {
            if let Some(index) = index {
                self.selected = Some(index);
                self.delete_selected(cx);
            }
            return;
        }
        let measure = |at, size| {
            self.compositor
                .lock()
                .unwrap()
                .measure(dimensions, at, &typed, size)
        };
        match index.and_then(|index| Some((index, self.page_marks().get(index)?.clone()))) {
            Some((index, mut mark)) => {
                if let Mark::Text {
                    text, size, extent, ..
                } = &mut mark
                {
                    *extent = measure(at, *size);
                    text.clone_from(&typed);
                }
                self.selected = Some(index);
                self.edit(cx, |marks| {
                    if let Some(old) = marks.get_mut(index) {
                        *old = mark;
                    }
                });
            }
            None => {
                let extent = measure(at, self.text_size);
                self.add(
                    Mark::Text {
                        at,
                        text: typed,
                        color: self.color,
                        size: self.text_size,
                        extent,
                    },
                    cx,
                );
            }
        }
    }

    /// Removes the topmost mark under the eraser.
    fn erase_at(&mut self, p: Point, recorded: &mut bool, cx: &mut Context<Self>) {
        let Some(index) = self.page_marks().iter().rposition(|mark| mark.hit(p)) else {
            return;
        };
        let page = self.marks.entry(self.current).or_default();
        if !*recorded {
            page.remember();
            *recorded = true;
        }
        page.marks.remove(index);
        self.refresh(cx);
    }

    fn begin(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        let Some(p) = self.position(event.position) else {
            return;
        };
        window.focus(&self.focus, cx);
        // A click away from the text box only finishes the label.
        if self.editing.is_some() {
            self.commit_text(cx);
            return;
        }
        if self.tool == Tool::Point && !self.spotlight {
            self.laser_at(p, window, cx);
            return;
        }
        if let Some((index, kind)) = self.grab_at(p) {
            let Some(mark) = self.page_marks().get(index).cloned() else {
                return;
            };
            self.selected = Some(index);
            if let Mark::Text { at, size, .. } = &mark {
                self.text_size = *size;
                if event.click_count > 1 {
                    self.start_text(*at, Some(index), window, cx);
                    return;
                }
            }
            self.gesture = Some(Gesture::Drag {
                index,
                kind,
                start: p,
                original: mark.clone(),
                live: mark,
            });
            cx.notify();
            return;
        }
        // A press on empty page first lets go of the selection.
        let had_selection = self.selected.take().is_some();
        self.gesture = match self.tool {
            Tool::Pen | Tool::Highlight => Some(Gesture::Draw(Mark::Ink {
                points: vec![p],
                color: self.color,
                highlighter: self.tool == Tool::Highlight,
            })),
            Tool::Arrow => Some(Gesture::Draw(Mark::Arrow(p, p, self.color))),
            Tool::Point => Some(Gesture::Draw(Mark::Spotlight(p, p))),
            Tool::Eraser => {
                let mut recorded = false;
                self.erase_at(p, &mut recorded, cx);
                Some(Gesture::Erase { recorded })
            }
            Tool::Hide if self.solid => Some(Gesture::Draw(Mark::Cover(p, p))),
            Tool::Hide => Some(Gesture::Draw(Mark::Blur(p, p, BLUR))),
            Tool::Snip => Some(Gesture::Area(p, p)),
            Tool::Text if !had_selection => {
                self.start_text(p, None, window, cx);
                None
            }
            Tool::Text | Tool::Select => None,
        };
        cx.notify();
    }

    fn follow(
        &mut self,
        at: Position<Pixels>,
        pressed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.loading {
            return;
        }
        let Some(p) = self.position(at) else { return };
        if self.tool == Tool::Point && !self.spotlight {
            self.laser_at(p, window, cx);
            return;
        }
        if !pressed {
            let cursor = match self.grab_at(p) {
                Some((_, DragKind::Resize(_))) => CursorStyle::PointingHand,
                Some((_, DragKind::Move)) => CursorStyle::OpenHand,
                None => self.idle_cursor(),
            };
            if cursor != self.hover {
                self.hover = cursor;
                cx.notify();
            }
            return;
        }
        if let Some(Gesture::Erase { mut recorded }) = self.gesture {
            self.erase_at(p, &mut recorded, cx);
            self.gesture = Some(Gesture::Erase { recorded });
            return;
        }
        let was_lifted = self.gesture.as_ref().and_then(Gesture::lifted);
        match &mut self.gesture {
            Some(Gesture::Draw(Mark::Ink { points, .. })) => {
                if points.last().is_none_or(|last| last.distance(p) > 0.001) {
                    points.push(p);
                }
            }
            Some(Gesture::Draw(
                Mark::Arrow(_, end, _)
                | Mark::Spotlight(_, end)
                | Mark::Blur(_, end, _)
                | Mark::Cover(_, end),
            ))
            | Some(Gesture::Area(_, end)) => *end = p,
            Some(Gesture::Drag {
                kind,
                start,
                original,
                live,
                ..
            }) => {
                *live = original.clone();
                match *kind {
                    DragKind::Move => live.move_by(Point(p.0 - start.0, p.1 - start.1)),
                    DragKind::Resize(anchor) => match original {
                        // Keep the direction of an arrow when its tail is dragged.
                        Mark::Arrow(tail, ..) if *tail != anchor => live.set_ends(p, anchor),
                        _ => live.set_ends(anchor, p),
                    },
                }
                self.hover = CursorStyle::ClosedHand;
            }
            _ => return,
        }
        if self.gesture.as_ref().and_then(Gesture::lifted) != was_lifted {
            self.refresh(cx);
        }
        cx.notify();
    }

    fn finish(&mut self, at: Position<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if self.gesture.is_none() {
            return;
        }
        self.follow(at, true, window, cx);
        let lifted = self.gesture.as_ref().and_then(Gesture::lifted);
        match self.gesture.take() {
            Some(Gesture::Draw(mark)) => {
                let (a, b) = mark.bounds();
                if matches!(mark, Mark::Ink { .. }) || a.distance(b) >= 0.006 {
                    self.add(mark, cx);
                }
            }
            Some(Gesture::Area(a, b)) => {
                self.area = (a.distance(b) >= 0.006).then_some((a, b));
            }
            Some(Gesture::Drag { index, live, .. }) => {
                if lifted.is_some() {
                    self.pending_marks
                        .push((self.preview_revision + 1, live.clone()));
                    let page = self.marks.entry(self.current).or_default();
                    page.remember();
                    if let Some(mark) = page.marks.get_mut(index) {
                        *mark = live;
                    }
                    self.update_preview(cx);
                }
                self.hover = CursorStyle::OpenHand;
            }
            Some(Gesture::Erase { .. }) | None => {}
        }
        cx.notify();
    }

    fn idle_cursor(&self) -> CursorStyle {
        match self.tool {
            Tool::Select => CursorStyle::Arrow,
            Tool::Text => CursorStyle::IBeam,
            _ => CursorStyle::Crosshair,
        }
    }

    fn laser_at(&mut self, p: Point, window: &mut Window, cx: &mut Context<Self>) {
        if self.laser.last().is_none_or(|last| last.distance(p) > 0.12) {
            self.laser.clear();
        }
        self.laser.push(p);
        if self.laser.len() > 14 {
            self.laser.remove(0);
        }
        self.laser_alpha = 1.0;
        self.fade = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(330))
                .await;
            for alpha in [0.75, 0.5, 0.25, 0.0] {
                if this
                    .update_in(cx, |this, _, cx| {
                        this.laser_alpha = alpha;
                        if alpha == 0.0 {
                            this.laser.clear();
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(55))
                    .await;
            }
        }));
        cx.notify();
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.pending_marks.clear();
        self.update_preview(cx);
    }

    fn update_preview(&mut self, cx: &mut Context<Self>) {
        self.preview_revision += 1;
        self.render_preview(cx);
        cx.notify();
    }

    fn render_preview(&mut self, cx: &mut Context<Self>) {
        if self.preview_in_flight {
            return;
        }
        let Some(base) = self.page.clone() else {
            return;
        };
        let revision = self.preview_revision;
        let mut marks = self.page_marks().to_vec();
        if let Some(index) = self.gesture.as_ref().and_then(Gesture::lifted)
            && index < marks.len()
        {
            marks.remove(index);
        }
        let compositor = self.compositor.clone();
        let page = base.clone();
        self.preview_in_flight = true;
        let render = cx.background_executor().spawn(async move {
            let mut image = compositor.lock().unwrap().compose(&base, &marks, &[], 0.0);
            // GPUI expects BGRA pixels for uploaded frame data.
            for pixel in image.as_mut().chunks_exact_mut(4) {
                pixel.swap(0, 2);
            }
            Arc::new(RenderImage::new([Frame::new(image)]))
        });
        cx.spawn(async move |this, cx| {
            let preview = render.await;
            let _ = this.update(cx, |this, cx| {
                this.preview_in_flight = false;
                if this
                    .page
                    .as_ref()
                    .is_some_and(|base| Arc::ptr_eq(base, &page))
                {
                    if let Some(retired) = this.preview.replace(preview) {
                        cx.drop_image(retired, None);
                    }
                    this.pending_marks.retain(|(added, _)| *added > revision);
                    cx.notify();
                }
                if this.preview_revision != revision {
                    this.render_preview(cx);
                }
            });
        })
        .detach();
    }

    /// The page, or the snipped area, as PNG bytes.
    fn capture_image(&mut self) -> Result<Vec<u8>> {
        let base = self.page.as_ref().context("There is no page to capture")?;
        let mut image = self.compositor.lock().unwrap().compose(
            base,
            self.page_marks(),
            &self.laser,
            self.laser_alpha,
        );
        if let Some((a, b)) = self.area {
            let (x, y, w, h) = crop_box(a, b, image.width(), image.height())
                .context("No document pixels in this area")?;
            image = imageops::crop_imm(&image, x, y, w, h).to_image();
        }
        let mut bytes = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(image).write_to(&mut bytes, Format::Png)?;
        Ok(bytes.into_inner())
    }

    fn screenshot(&mut self, save: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        let bytes = match self.capture_image() {
            Ok(bytes) => bytes,
            Err(error) => {
                self.status = Some(error.to_string());
                cx.notify();
                return;
            }
        };
        if save {
            let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
                .map(std::path::PathBuf::from)
                .unwrap_or_else(std::env::temp_dir);
            let downloads = home.join("Downloads");
            let folder = if downloads.is_dir() { downloads } else { home };
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |time| time.as_secs());
            let path = folder.join(format!("bluefox-{stamp}.png"));
            self.save_input.update(cx, |input, cx| {
                input.set_value(path.to_string_lossy().into_owned(), window, cx);
            });
            self.status = None;
            self.save_bytes = Some(bytes);
            let input = self.save_input.clone();
            window.on_next_frame(move |window, cx| {
                window.focus(&input.read(cx).focus_handle(cx), cx);
            });
            cx.notify();
        } else {
            self.copy_png(bytes, cx);
        }
    }

    #[cfg(target_os = "linux")]
    fn copy_png(&mut self, bytes: Vec<u8>, cx: &mut Context<Self>) {
        // GPUI's Linux clipboard only publishes text targets. Hand the PNG
        // to the session's clipboard owner so other apps can paste the image.
        let copied = cx.background_executor().spawn(async move {
            use std::process::{Command, Stdio};

            let (program, args, package): (_, &[_], _) =
                if std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty()) {
                    ("wl-copy", &["--type", "image/png"], "wl-clipboard")
                } else {
                    (
                        "xclip",
                        &["-selection", "clipboard", "-t", "image/png", "-i"],
                        "xclip",
                    )
                };
            let mut child = Command::new(program)
                .args(args)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .with_context(|| {
                    format!("Could not start {program}. Install {package} to copy PNGs.")
                })?;
            let written = child.stdin.take().expect("piped stdin").write_all(&bytes);
            let status = child.wait()?;
            written.context("Could not send the PNG to the clipboard")?;
            anyhow::ensure!(status.success(), "{program} could not copy the PNG");
            Ok::<(), anyhow::Error>(())
        });
        cx.spawn(async move |presentation, cx| {
            let status = match copied.await {
                Ok(()) => say(M::ReaderCopied).to_string().into(),
                Err(error) => error.to_string().into(),
            };
            let _ = presentation.update(cx, |presentation, cx| {
                presentation.status = Some(status);
                cx.notify();
            });
        })
        .detach();
    }

    #[cfg(not(target_os = "linux"))]
    fn copy_png(&mut self, bytes: Vec<u8>, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_image(&Image::from_bytes(
            ImageFormat::Png,
            bytes,
        )));
        self.status = Some(say(M::ReaderCopied).to_string());
        cx.notify();
    }

    fn save_png(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bytes) = &self.save_bytes else {
            return;
        };
        let value = self.save_input.read(cx).value();
        let path = std::path::Path::new(value.trim());
        if !path.is_absolute()
            || !path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
        {
            self.status = Some("Enter a full path ending in .png".into());
        } else {
            let result = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .and_then(|mut file| {
                    if let Err(error) = file.write_all(bytes) {
                        drop(file);
                        let _ = std::fs::remove_file(path);
                        return Err(error);
                    }
                    Ok(())
                });
            match result {
                Ok(()) => {
                    self.status = Some(
                        say_with(
                            M::ReaderSaved,
                            &[("path", Arg::Str(&path.display().to_string()))],
                        )
                        .to_string(),
                    );
                    self.save_bytes = None;
                    window.focus(&self.focus, cx);
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    self.status = Some("That file already exists. Choose a different name.".into());
                }
                Err(error) => self.status = Some(format!("Could not save the PNG: {error}")),
            }
        }
        cx.notify();
    }

    fn keys(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let modifiers = &event.keystroke.modifiers;
        let typing = self.input.read(cx).focus_handle(cx).is_focused(window)
            || self.save_input.read(cx).focus_handle(cx).is_focused(window);
        if typing {
            if key == "escape" {
                self.editing = None;
                self.save_bytes = None;
                window.focus(&self.focus, cx);
                cx.stop_propagation();
                cx.notify();
            }
            return;
        }
        if modifiers.control || modifiers.platform {
            match key {
                "z" => self.history(modifiers.shift, cx),
                "y" => self.history(true, cx),
                "c" => self.screenshot(false, window, cx),
                _ => return,
            }
        } else {
            match key {
                "delete" | "backspace" => self.delete_selected(cx),
                "escape" => self.step_back(window, cx),
                "t" => self.set_tool(Tool::Text, cx),
                "d" => self.set_tool(self.draw, cx),
                "b" => self.set_tool(Tool::Hide, cx),
                "l" => self.set_tool(Tool::Point, cx),
                "s" => self.set_tool(Tool::Snip, cx),
                _ => return,
            }
        }
        cx.stop_propagation();
    }

    /// One press of Esc undoes one layer, and the last one leaves Present.
    fn step_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.save_bytes.take().is_some() || self.gesture.take().is_some() {
            self.refresh(cx);
        } else if self.selected.take().is_some() || self.area.take().is_some() {
        } else if self.tool != Tool::Select {
            self.set_tool(Tool::Select, cx);
        } else if window.is_fullscreen() {
            window.toggle_fullscreen();
        } else {
            cx.emit(Done);
        }
        cx.notify();
    }

    /// The floating bar of tools.
    fn toolbar(&self, cx: &mut Context<Self>) -> gpui::Div {
        let page = self.marks.get(&self.current);
        let can_undo = page.is_some_and(|page| !page.undo.is_empty());
        let can_redo = page.is_some_and(|page| !page.redo.is_empty());
        let tool_button = |id: &'static str, icon: Icon, label: SharedString, on: bool| {
            let button = Button::new(id).icon(icon.kit_icon()).label(label);
            if on { button.primary() } else { button.ghost() }
        };
        // Pressing the active tool again puts it down.
        let toggle = |tool: Tool, on: bool| if on { Tool::Select } else { tool };
        let point = self.tool == Tool::Point;
        let (text, draw, hide, snip) = (
            self.tool == Tool::Text,
            self.tool.draws(),
            self.tool == Tool::Hide,
            self.tool == Tool::Snip,
        );
        let draw_with = self.draw;
        pill(cx)
            .child(
                tool_button("tool-text", Icon::Text, say(M::EditorLinkTextLabel), text).on_click(
                    cx.listener(move |this, _, _, cx| this.set_tool(toggle(Tool::Text, text), cx)),
                ),
            )
            .child(
                tool_button("tool-draw", Icon::Pen, say(M::ReaderDraw), draw).on_click(
                    cx.listener(move |this, _, _, cx| this.set_tool(toggle(draw_with, draw), cx)),
                ),
            )
            .child(
                tool_button("tool-hide", Icon::Hide, say(M::ReaderHide), hide).on_click(
                    cx.listener(move |this, _, _, cx| this.set_tool(toggle(Tool::Hide, hide), cx)),
                ),
            )
            .child(
                tool_button("tool-point", Icon::Target, say(M::ReaderPoint), point).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.set_tool(toggle(Tool::Point, point), cx)
                    }),
                ),
            )
            .child(
                tool_button("tool-snip", Icon::Snip, say(M::ReaderScreenshot), snip).on_click(
                    cx.listener(move |this, _, _, cx| this.set_tool(toggle(Tool::Snip, snip), cx)),
                ),
            )
            .child(divider(cx))
            .child(
                Button::new("annotation-undo")
                    .icon(Icon::Undo.kit_icon())
                    .tooltip(say(M::ReaderUndo))
                    .ghost()
                    .disabled(!can_undo)
                    .on_click(cx.listener(|this, _, _, cx| this.history(false, cx))),
            )
            .child(
                Button::new("annotation-redo")
                    .icon(Icon::Redo.kit_icon())
                    .tooltip(say(M::AppRedoTitle))
                    .ghost()
                    .disabled(!can_redo)
                    .on_click(cx.listener(|this, _, _, cx| this.history(true, cx))),
            )
    }

    /// The options of the current tool or selection, if it has any.
    fn options(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let palette = ChromeTheme::palette(cx);
        let selected = self.selection();
        let tool = self.tool;
        let colored = matches!(tool, Tool::Text | Tool::Pen | Tool::Highlight)
            || tool == Tool::Arrow
            || matches!(
                selected,
                Some(Mark::Ink { .. } | Mark::Arrow(..) | Mark::Text { .. })
            );
        let sized = tool == Tool::Text || matches!(selected, Some(Mark::Text { .. }));
        let can_clear = tool == Tool::Select && selected.is_none() && !self.page_marks().is_empty();
        if !(colored
            || selected.is_some()
            || can_clear
            || tool.draws()
            || matches!(tool, Tool::Hide | Tool::Point | Tool::Snip))
        {
            return None;
        }
        let mut bar = pill(cx);
        if tool.draws() {
            bar = bar.children(
                [
                    (Tool::Pen, Icon::Pen, "pen", M::ReaderPen),
                    (
                        Tool::Highlight,
                        Icon::Highlighter,
                        "highlighter",
                        M::ReaderHighlighter,
                    ),
                    (Tool::Arrow, Icon::Arrow, "arrow", M::ReaderArrow),
                    (Tool::Eraser, Icon::Eraser, "eraser", M::ReaderEraser),
                ]
                .map(|(value, icon, id, name)| {
                    let button = Button::new(id).icon(icon.kit_icon()).tooltip(say(name));
                    let button = if tool == value {
                        button.primary()
                    } else {
                        button.ghost()
                    };
                    button.on_click(cx.listener(move |this, _, _, cx| this.set_tool(value, cx)))
                }),
            );
            if tool != Tool::Eraser {
                bar = bar.child(divider(cx));
            }
        }
        let choice = |id: &'static str, label: SharedString, on: bool| {
            let button = Button::new(id).label(label);
            if on { button.primary() } else { button.ghost() }
        };
        if tool == Tool::Hide {
            bar = bar
                .child(
                    choice("hide-blur", say(M::ReaderBlur), !self.solid).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.solid = false;
                            cx.notify();
                        },
                    )),
                )
                .child(
                    choice("hide-solid", say(M::EditorBorderStyleSolid), self.solid).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.solid = true;
                            cx.notify();
                        }),
                    ),
                );
        }
        if tool == Tool::Point {
            bar = bar
                .child(
                    choice("point-laser", say(M::ReaderLaser), !self.spotlight).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.spotlight = false;
                            this.selected = None;
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    choice("point-spotlight", say(M::ReaderSpotlight), self.spotlight).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.spotlight = true;
                            this.laser.clear();
                            cx.notify();
                        }),
                    ),
                );
        }
        if colored {
            let current = match selected {
                Some(Mark::Ink { color, .. } | Mark::Text { color, .. }) => *color,
                Some(Mark::Arrow(_, _, color)) => *color,
                _ => self.color,
            };
            bar = bar.children(COLORS.iter().map(|&(color, name)| {
                let [r, g, b] = color;
                Button::new(name)
                    .tooltip(say(match name {
                        "Tan" => M::ReaderTan,
                        "Yellow" => M::ReaderYellow,
                        "Red" => M::ReaderRed,
                        _ => M::ReaderWhite,
                    }))
                    .ghost()
                    .size(px(28.0))
                    .p_1()
                    .child(
                        div()
                            .size(px(15.0))
                            .rounded_full()
                            .border_2()
                            .border_color(if current == color {
                                palette.foreground.hsla()
                            } else {
                                palette.border.hsla()
                            })
                            .bg(rgba(u32::from_be_bytes([r, g, b, 255]))),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.set_color(color, cx)))
            }));
        }
        if sized {
            bar = bar
                .child(
                    Button::new("text-smaller")
                        .label("A−")
                        .tooltip(say(M::ReaderSmallerText))
                        .ghost()
                        .on_click(cx.listener(|this, _, _, cx| this.step_text_size(false, cx))),
                )
                .child(
                    Button::new("text-larger")
                        .label("A+")
                        .tooltip(say(M::ReaderLargerText))
                        .ghost()
                        .on_click(cx.listener(|this, _, _, cx| this.step_text_size(true, cx))),
                );
        }
        if tool == Tool::Snip {
            let what = if self.area.is_some() {
                say(M::ReaderSelectedArea)
            } else {
                say(M::ReaderDragArea)
            };
            bar = bar
                .child(div().px_2().text_sm().child(what))
                .child(
                    Button::new("copy-shot")
                        .icon(Icon::Copy.kit_icon())
                        .label(say(M::CommonCopy))
                        .ghost()
                        .on_click(
                            cx.listener(|this, _, window, cx| this.screenshot(false, window, cx)),
                        ),
                )
                .child(
                    Button::new("save-shot")
                        .icon(Icon::Save.kit_icon())
                        .label(say(M::ReaderSavePng))
                        .ghost()
                        .on_click(
                            cx.listener(|this, _, window, cx| this.screenshot(true, window, cx)),
                        ),
                );
        }
        if selected.is_some() {
            bar = bar.child(
                Button::new("delete-mark")
                    .icon(Icon::Trash.kit_icon())
                    .tooltip(say(M::ReaderDelete))
                    .ghost()
                    .on_click(cx.listener(|this, _, _, cx| this.delete_selected(cx))),
            );
        }
        if can_clear {
            bar = bar.child(
                Button::new("clear-page")
                    .label(say(M::ReaderClearPage))
                    .ghost()
                    .on_click(cx.listener(|this, _, _, cx| this.clear(cx))),
            );
        }
        Some(bar)
    }
}

fn pill(cx: &mut Context<Presentation>) -> gpui::Div {
    let palette = ChromeTheme::palette(cx);
    div()
        .flex()
        .items_center()
        .gap_1()
        .p_1()
        .rounded(px(crate::theme::READER_RADIUS))
        .border_1()
        .border_color(palette.border.hsla())
        .bg(palette.card.hsla())
        .shadow_md()
        // Clicks on a bar never draw on the page under it.
        .occlude()
}

fn divider(cx: &mut Context<Presentation>) -> gpui::Div {
    let palette = ChromeTheme::palette(cx);
    div()
        .w(px(1.0))
        .h(px(18.0))
        .mx_1()
        .bg(palette.border.hsla())
}

impl Render for Presentation {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.look != crate::theme::page_look(cx) && !self.loading {
            self.go(self.current, window, cx);
        }
        let palette = ChromeTheme::palette(cx);
        let current = self.current;
        let width =
            (f32::from(window.viewport_size().width) - 44.0).clamp(150.0, 930.0) * self.zoom;
        let draft = match &self.gesture {
            Some(Gesture::Draw(mark)) => Some(mark.clone()),
            _ => None,
        };
        let area = match self.gesture {
            Some(Gesture::Area(a, b)) => Some((a, b)),
            _ => self.area,
        };
        let lifted = match &self.gesture {
            Some(gesture @ Gesture::Drag { live, .. }) if gesture.lifted().is_some() => {
                Some(live.clone())
            }
            _ => None,
        };
        let selected = lifted.clone().or_else(|| self.selection().cloned());
        let pending: Vec<_> = self
            .pending_marks
            .iter()
            .map(|(_, mark)| mark.clone())
            .collect();
        let laser = self.laser.clone();
        let laser_alpha = self.laser_alpha;
        let cursor = self.hover;

        let sheet = self.preview.clone().map(|image| {
            let size = image.size(0);
            let height = width * size.height.0 as f32 / size.width.0 as f32;
            let page_bounds = self.page_bounds.clone();
            // A label in the hand is shown as a live box; its bitmap arrives on release.
            let moving_label = match &lifted {
                Some(Mark::Text {
                    at,
                    text,
                    color: [r, g, b],
                    size,
                    ..
                }) => Some(
                    div()
                        .absolute()
                        .left(px(at.0 * width))
                        .top(px(at.1 * height))
                        .max_w(px(width * 0.57))
                        .px(px(width * size * 0.4))
                        .border_l_2()
                        .border_color(rgba(u32::from_be_bytes([*r, *g, *b, 255])))
                        .bg(rgba(0xfcfdfff8))
                        .text_color(rgba(0x1a1a1aff))
                        .text_size(px(width * size))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(text.clone()),
                ),
                _ => None,
            };
            let [r, g, b] = self.color;
            let text_box = self.editing.as_ref().map(|editing| {
                // Looks like the label it will become.
                div()
                    .absolute()
                    .left(px((editing.at.0 * width).min(width - 240.0).max(0.0)))
                    .top(px(editing.at.1 * height))
                    .w(px(240.0))
                    .border_l_2()
                    .border_color(rgba(u32::from_be_bytes([r, g, b, 255])))
                    .bg(rgba(0xfcfdffff))
                    .text_color(rgba(0x1a1a1aff))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .shadow_md()
                    .occlude()
                    .child(Input::new(&self.input).appearance(false))
            });
            div()
                .id(("presentation-page", current))
                .size_full()
                .overflow_scroll()
                .child(
                    div()
                        .flex()
                        .justify_center()
                        .min_w(px(width + 40.0))
                        // Room for the floating bars above the top of the page.
                        .pt(px(104.0))
                        .pb_4()
                        .child(
                            div()
                                .id("annotation-canvas")
                                .relative()
                                .w(px(width))
                                .h(px(height))
                                .flex_none()
                                .cursor(cursor)
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, event: &MouseDownEvent, window, cx| {
                                        this.begin(event, window, cx)
                                    }),
                                )
                                .on_mouse_move(cx.listener(
                                    |this, event: &gpui::MouseMoveEvent, window, cx| {
                                        let pressed =
                                            event.pressed_button == Some(MouseButton::Left);
                                        this.follow(event.position, pressed, window, cx)
                                    },
                                ))
                                .on_mouse_up(
                                    MouseButton::Left,
                                    cx.listener(|this, event: &gpui::MouseUpEvent, window, cx| {
                                        this.finish(event.position, window, cx)
                                    }),
                                )
                                .on_mouse_up_out(
                                    MouseButton::Left,
                                    cx.listener(|this, event: &gpui::MouseUpEvent, window, cx| {
                                        this.finish(event.position, window, cx)
                                    }),
                                )
                                .child(img(image).size_full())
                                .child(
                                    canvas(
                                        move |bounds, _, _| page_bounds.set(bounds),
                                        move |bounds, _, window, _| {
                                            let layer = presentation_overlay::Layer(bounds);
                                            window.with_content_mask(
                                                Some(gpui::ContentMask { bounds }),
                                                |window| {
                                                    for mark in pending.iter().chain(&draft) {
                                                        layer.mark(mark, window);
                                                    }
                                                    if let Some(mark) = &lifted {
                                                        layer.mark(mark, window);
                                                    }
                                                    if let Some((a, b)) = area {
                                                        layer.outline(a, b, window);
                                                    }
                                                    layer.laser(&laser, laser_alpha, window);
                                                },
                                            );
                                            // Handles may sit on the page edge.
                                            if let Some(mark) = &selected {
                                                layer.selection(mark, window);
                                            }
                                        },
                                    )
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .size_full(),
                                )
                                .children(moving_label)
                                .children(text_box),
                        ),
                )
        });

        let save_bar = self.save_bytes.is_some().then(|| {
            pill(cx)
                .child(div().px_2().text_sm().child(say(M::ReaderSaveTo)))
                .child(div().w(px(420.0)).child(Input::new(&self.save_input)))
                .child(
                    Button::new("save-png-confirm")
                        .label(say(M::CommonSave))
                        .primary()
                        .on_click(cx.listener(|this, _, window, cx| this.save_png(window, cx))),
                )
                .child(
                    Button::new("save-png-cancel")
                        .label(say(M::CommonCancel))
                        .ghost()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.save_bytes = None;
                            window.focus(&this.focus, cx);
                            cx.notify();
                        })),
                )
        });
        let toolbar = self.toolbar(cx);
        let second = save_bar.or_else(|| self.options(cx));
        let bars = div()
            .absolute()
            .top_2()
            .left_0()
            .right_0()
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .child(toolbar)
            .children(second);

        let footer = div()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .gap_1()
            .px_3()
            .py_1()
            .bg(palette.card.hsla())
            .border_t_1()
            .border_color(palette.border.hsla())
            // Where Present was, so the same spot starts and ends it.
            .child(
                div()
                    .absolute()
                    .left_2()
                    .top_0()
                    .bottom_0()
                    .flex()
                    .items_center()
                    .child(
                        Button::new("present-done")
                            .label(say(M::CommonDone))
                            .ghost()
                            .h(px(22.0))
                            .px_2()
                            .text_xs()
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Done))),
                    ),
            )
            .child(
                Button::new("present-prev")
                    .icon(Icon::ChevronLeft.kit_icon())
                    .tooltip(say(M::EditorPillPreviousPage))
                    .ghost()
                    .disabled(current == 0 || self.loading)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.go(current.saturating_sub(1), window, cx)
                    })),
            )
            .child(format!(
                "{} / {}",
                (current + 1).min(self.count),
                self.count
            ))
            .child(
                Button::new("present-next")
                    .icon(Icon::ChevronRight.kit_icon())
                    .tooltip(say(M::EditorPillNextPage))
                    .ghost()
                    .disabled(current + 1 >= self.count || self.loading)
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.go(current + 1, window, cx)),
                    ),
            )
            .child(divider(cx))
            .child(
                Button::new("present-zoom-out")
                    .icon(Icon::Minus.kit_icon())
                    .tooltip(say(M::CommonZoomOut))
                    .ghost()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.zoom = (this.zoom - 0.15).max(0.4);
                        cx.notify();
                    })),
            )
            .child(format!("{:.0}%", self.zoom * 100.0))
            .child(
                Button::new("present-zoom-in")
                    .icon(Icon::Plus.kit_icon())
                    .tooltip(say(M::CommonZoomIn))
                    .ghost()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.zoom = (this.zoom + 0.15).min(3.0);
                        cx.notify();
                    })),
            )
            .child(divider(cx))
            .child(
                Button::new("present-fullscreen")
                    .label(if window.is_fullscreen() {
                        say(M::ReaderExitFullscreen)
                    } else {
                        say(M::ReaderFullscreen)
                    })
                    .ghost()
                    .on_click(|_, window, _| window.toggle_fullscreen()),
            )
            .children(
                self.status
                    .clone()
                    .map(|status| div().max_w(px(320.0)).truncate().text_sm().child(status)),
            );

        div()
            .id("bluefox-presentation")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::keys))
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .children(sheet)
                    .child(bars),
            )
            .child(footer)
    }
}
