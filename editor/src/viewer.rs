//! The desktop reader shell. The document is opened in memory with viewing access.

use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

use anyhow::Context as _;
use bluefox_fonts::FontDb;
use gpui::{
    AppContext as _, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable as _, Image,
    ImageFormat, InteractiveElement as _, KeyDownEvent, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, TitlebarOptions, Window, WindowBounds, WindowOptions, div, px, size,
};
use gpui_component::{
    TitleBar,
    button::{Button, ButtonVariants as _},
    input::{Input, InputEvent, InputState},
    text::TextView,
};

use crate::chrome::icons::IconAssets;

use crate::contract::{EditorCommand, FindQuery, ZoomLevel};
use crate::doc::load_native_system_fonts;
use crate::host::open_document;
use crate::i18n::{Arg, MessageKey as M};
use crate::language::{say, say_with};
use crate::page_look;
use crate::presentation::{Done, Presentation, Source};
use crate::reader_formats::{self, Document};
use crate::theme::ChromeTheme;
use crate::view::EditorView;

mod footer;
mod home;
mod pdf;
mod update;
mod workspace;

use footer::FooterMenu;
use workspace::Workspace;

use pdf::PdfView;

fn bluefox_mark(dark: bool) -> Arc<Image> {
    static LIGHT: LazyLock<Arc<Image>> = LazyLock::new(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Png,
            include_bytes!("../assets/bluefox-mark.png").to_vec(),
        ))
    });
    static DARK: LazyLock<Arc<Image>> = LazyLock::new(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Png,
            include_bytes!("../assets/bluefox-mark-dark.png").to_vec(),
        ))
    });
    if dark { DARK.clone() } else { LIGHT.clone() }
}

pub fn run(paths: Vec<PathBuf>) {
    log_to_stderr();
    page_look::load();
    crate::language::load();
    let (fonts, face_count) = load_native_system_fonts();
    let icon = image::load_from_memory(include_bytes!("../assets/bluefox-launcher.png"))
        .ok()
        .map(|image| Arc::new(image.into_rgba8()));
    gpui_platform::application()
        .with_assets(IconAssets)
        .run(move |cx| {
            gpui_component::init(cx);
            let options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("Bluefox Reader".into()),
                    ..TitleBar::title_bar_options()
                }),
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1100.0), px(780.0)),
                    cx,
                ))),
                app_id: Some("bluefox-reader".to_owned()),
                icon,
                window_min_size: Some(size(px(480.0), px(300.0))),
                #[cfg(target_os = "linux")]
                window_decorations: Some(gpui::WindowDecorations::Client),
                ..TitleBar::window_options()
            };
            let opened = cx.open_window(options, move |window, cx| {
                let space = cx.new(|cx| Workspace::new(fonts, face_count, paths, window, cx));
                space.update(cx, Workspace::start_updates);
                cx.new(|cx| gpui_component::Root::new(space, window, cx))
            });
            cx.spawn(async move |cx| match opened.await {
                Ok(_) => cx.update(|cx| cx.activate(true)),
                Err(error) => {
                    eprintln!("Bluefox could not open a window: {error:#}");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
        });
}

/// Prints warnings and errors, so that a start that fails says why. Set
/// `BLUEFOX_LOG=debug` for more.
fn log_to_stderr() {
    struct Stderr;
    impl log::Log for Stderr {
        fn enabled(&self, record: &log::Metadata<'_>) -> bool {
            record.level() <= log::max_level()
        }
        fn log(&self, record: &log::Record<'_>) {
            if self.enabled(record.metadata()) {
                eprintln!("{} {}: {}", record.level(), record.target(), record.args());
            }
        }
        fn flush(&self) {}
    }
    static LOGGER: Stderr = Stderr;
    if log::set_logger(&LOGGER).is_ok() {
        let level = std::env::var("BLUEFOX_LOG")
            .ok()
            .and_then(|name| name.parse().ok())
            .unwrap_or(log::LevelFilter::Warn);
        log::set_max_level(level);
    }
}

/// What a document tells the window.
pub(crate) enum ReaderEvent {
    Opened,
    Failed(SharedString),
}

impl EventEmitter<ReaderEvent> for Reader {}

struct Reader {
    /// The bars were scrolled away.
    hidden: bool,
    /// Wheel travel in one direction, positive downward.
    wheel: f32,
    /// The only pane shown, so its scrolling may hide the bars.
    solo: bool,
    /// The pane's width, 0 before the first layout.
    width: f32,
    /// The Word page was narrowed to fit a narrow pane.
    fitted: bool,
    /// The menu open above the footer.
    footer_menu: Option<FooterMenu>,
    fonts: FontDb,
    face_count: usize,
    path: Option<PathBuf>,
    view: Option<Entity<EditorView>>,
    pdf: Option<PdfView>,
    word_bytes: Option<Arc<[u8]>>,
    presentation: Option<Entity<Presentation>>,
    presenting: bool,
    find: Entity<InputState>,
    _find_events: Subscription,
    show_find: bool,
    find_message: Option<String>,
    find_text: String,
    open_request: u64,
    opening: bool,
    error: Option<SharedString>,
    focus: FocusHandle,
    _view_changes: Option<Subscription>,
}

enum LoadedDocument {
    Word(crate::doc::DocSession, crate::viewport::Viewport, Arc<[u8]>),
    Pdf(reader_formats::Pdf),
}

impl Reader {
    fn new(fonts: FontDb, face_count: usize, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let find =
            cx.new(|cx| InputState::new(window, cx).placeholder(say(M::CommonFindInDocument)));
        let find_events = cx.subscribe_in(
            &find,
            window,
            |reader: &mut Reader, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    reader.find_next(window, cx);
                }
            },
        );
        Self {
            hidden: false,
            wheel: 0.0,
            solo: true,
            width: 0.0,
            fitted: false,
            footer_menu: None,
            fonts,
            face_count,
            path: None,
            view: None,
            pdf: None,
            word_bytes: None,
            presentation: None,
            presenting: false,
            find,
            _find_events: find_events,
            show_find: false,
            find_message: None,
            find_text: String::new(),
            open_request: 0,
            opening: false,
            error: None,
            focus: cx.focus_handle(),
            _view_changes: None,
        }
    }

    /// Retitles what was written when the reader was made.
    fn speak(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find.update(cx, |find, cx| {
            find.set_placeholder(say(M::CommonFindInDocument), window, cx);
        });
        // A presentation is made again, in the new language, when next opened.
        if !self.presenting {
            self.presentation = None;
        }
        self.find_message = None;
        cx.notify();
    }

    /// Frees the page images of a document being closed.
    fn release(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_request += 1;
        if let Some(pdf) = self.pdf.take() {
            for (_, page) in pdf.rendered {
                cx.drop_image(page.image, Some(window));
            }
        }
    }

    fn load(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.open_request += 1;
        if let Some(pdf) = &mut self.pdf {
            pdf.rendering.clear();
        }
        self.opening = true;
        self.error = None;
        let request = self.open_request;
        let input_path = path.clone();
        let opened = cx
            .background_executor()
            .spawn(async move { reader_formats::open(&input_path) });
        cx.spawn_in(window, async move |reader, cx| {
            let result = opened.await;
            let _ = reader.update_in(cx, |reader, _, cx| {
                if request != reader.open_request {
                    return;
                }
                reader.opening = false;
                let result = result.and_then(|source| match source {
                    Document::Word(bytes) => {
                        open_document(&bytes, reader.fonts.clone(), reader.face_count)
                            .context("Could not open the document")
                            .map(|(doc, viewport)| {
                                LoadedDocument::Word(doc, viewport, bytes.into())
                            })
                    }
                    Document::Pdf(pdf) => Ok(LoadedDocument::Pdf(pdf)),
                });
                match result {
                    Ok(document) => {
                        reader._view_changes = None;
                        reader.view = None;
                        reader.pdf = None;
                        reader.word_bytes = None;
                        reader.presentation = None;
                        reader.presenting = false;
                        reader.hidden = false;
                        reader.show_find = false;
                        reader.find_message = None;
                        reader.find_text.clear();
                        match document {
                            LoadedDocument::Word(doc, viewport, bytes) => {
                                reader.word_bytes = Some(bytes);
                                let view = cx.new(|cx| EditorView::new_viewer(doc, viewport, cx));
                                reader._view_changes =
                                    Some(cx.observe(&view, |_, _, cx| cx.notify()));
                                reader.view = Some(view);
                            }
                            LoadedDocument::Pdf(pdf) => {
                                reader.pdf = Some(PdfView::new(pdf));
                            }
                        }
                        reader.path = Some(path);
                        cx.emit(ReaderEvent::Opened);
                    }
                    Err(error) => cx.emit(ReaderEvent::Failed(
                        format!("{}: {error:#}", file_name(&path)).into(),
                    )),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn pdf_jump(&mut self, index: usize, window: &Window, cx: &mut Context<Self>) {
        if let Some(pdf) = &mut self.pdf {
            pdf.jump(index, window);
            cx.notify();
        }
    }

    fn pdf_text(pdf: &PdfView) -> String {
        let text = pdf
            .text
            .get(pdf.current)
            .map_or("", String::as_str)
            .trim_end();
        let text = text
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        format!("<pre>{text}</pre>")
    }

    fn find_next(&mut self, window: &Window, cx: &mut Context<Self>) {
        let query = self.find.read(cx).value().trim().to_owned();
        if query.is_empty() {
            return;
        }
        if let Some(pdf) = &self.pdf {
            let query = query.to_lowercase();
            let hits: Vec<_> = pdf
                .text
                .iter()
                .take(pdf.pages)
                .enumerate()
                .filter_map(|(index, text)| text.to_lowercase().contains(&query).then_some(index))
                .collect();
            self.find_message = Some(match hits.len() {
                0 => say(M::ReaderNoMatchesPdf).to_string(),
                count => {
                    say_with(M::ReaderMatchingPages, &[("count", Arg::Uint(count))]).to_string()
                }
            });
            if let Some(index) = hits
                .iter()
                .copied()
                .find(|index| *index > pdf.current)
                .or_else(|| hits.first().copied())
            {
                self.pdf_jump(index, window, cx);
            }
        } else if let Some(view) = &self.view {
            let same = self.find_text == query;
            self.find_text.clone_from(&query);
            self.find_message = Some(view.update(cx, |view, cx| {
                let command = if same {
                    EditorCommand::FindNext
                } else {
                    EditorCommand::SetFindQuery(FindQuery::new(query))
                };
                let _ = view.dispatch(command, cx);
                let session = view.session();
                session.current_match_index().map_or_else(
                    || say(M::ReaderNoMatches).to_string(),
                    |index| format!("{} of {}", index + 1, session.find_matches().len()),
                )
            }));
        }
        cx.notify();
    }

    fn command(&mut self, command: EditorCommand, window: &Window, cx: &mut Context<Self>) {
        if let Some(pdf) = &mut self.pdf {
            match command {
                EditorCommand::GoToPage(index) => self.pdf_jump(index, window, cx),
                EditorCommand::ZoomOut => pdf.zoom_to(pdf.scale(window) - 0.15, window),
                EditorCommand::ZoomIn => pdf.zoom_to(pdf.scale(window) + 0.15, window),
                EditorCommand::SetZoom(ZoomLevel::FitWidth) => pdf.fit_width(window),
                _ => {}
            }
            cx.notify();
            return;
        }
        if let Some(view) = &self.view {
            view.update(cx, |view, cx| {
                let _ = view.dispatch(command, cx);
            });
        }
    }

    fn toggle_presentation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.presenting {
            self.presenting = false;
            if window.is_fullscreen() {
                window.toggle_fullscreen();
            }
            if let Some(presentation) = &self.presentation {
                let index = presentation.read(cx).page();
                let current = self.pdf.as_ref().map(|pdf| pdf.current);
                if current != Some(index) {
                    self.command(EditorCommand::GoToPage(index), window, cx);
                }
            }
            window.focus(&self.focus, cx);
        } else {
            if self.presentation.is_none() {
                let (source, page, count) = if let Some(pdf) = &self.pdf {
                    (
                        Source::Pdf(pdf.bytes.clone(), pdf.pages),
                        pdf.current,
                        pdf.pages,
                    )
                } else if let (Some(view), Some(bytes)) = (&self.view, &self.word_bytes) {
                    let viewport = view.read(cx).viewport();
                    (
                        Source::Word(bytes.clone(), self.fonts.clone()),
                        viewport.current_page(),
                        viewport.page_count(),
                    )
                } else {
                    return;
                };
                let view = cx.new(|cx| Presentation::new(source, page, count, window, cx));
                cx.subscribe_in(&view, window, |reader, _, _: &Done, window, cx| {
                    reader.toggle_presentation(window, cx);
                })
                .detach();
                self.presentation = Some(view);
            }
            self.show_find = false;
            self.presenting = true;
        }
        cx.notify();
    }

    /// One press of Esc undoes one layer of this document.
    fn step_back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.show_find {
            self.show_find = false;
        } else if let Some(pdf) = self.pdf.as_mut().filter(|pdf| pdf.show_text) {
            pdf.show_text = false;
        } else if window.is_fullscreen() {
            window.toggle_fullscreen();
        } else {
            return false;
        }
        window.focus(&self.focus, cx);
        cx.notify();
        true
    }

    /// Keys this document answers; the rest go on to the window.
    fn keys(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if key.modifiers.control || key.modifiers.platform {
            if key.key == "f" && !self.presenting && self.has_document() {
                cx.stop_propagation();
                self.show_find = true;
                window.focus(&self.find.read(cx).focus_handle(cx), cx);
                cx.notify();
            }
        } else if key.key == "escape" && self.step_back(window, cx) {
            cx.stop_propagation();
        }
    }

    pub(super) fn has_document(&self) -> bool {
        self.pdf.is_some() || self.view.is_some()
    }

    /// Lays the document out for a pane this wide.
    fn fit_to(&mut self, width: f32, cx: &mut Context<Self>) {
        self.width = width;
        if let Some(pdf) = &mut self.pdf {
            pdf.width = width;
        }
        let narrow = width < WORD_PAGE;
        if let Some(view) = &self.view
            && narrow != self.fitted
        {
            self.fitted = narrow;
            let level = if narrow {
                ZoomLevel::FitWidth
            } else {
                ZoomLevel::Actual
            };
            view.update(cx, |view, cx| {
                // Zooming keeps the middle in place, which would push a page
                // that was at its top partway down.
                let at_top = view.scroll_y() < 40.0;
                let _ = view.dispatch(EditorCommand::SetZoom(level), cx);
                if at_top {
                    view.scroll_by(-1.0e7, cx);
                }
            });
        }
    }
}

/// A pane narrower than this shows a Word page fitted to its width.
const WORD_PAGE: f32 = 860.0;

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

impl Render for Reader {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        let palette = ChromeTheme::palette(cx);
        if !self.presenting {
            self.follow_pdf(window, cx);
        }
        let hidden = self.bars_hidden();
        let active_presentation = self.presentation.clone().filter(|_| self.presenting);
        let status = self
            .pdf
            .as_ref()
            .map(|pdf| {
                (
                    pdf.current,
                    pdf.pages,
                    f64::from((pdf.scale(window) * 100.0).round()),
                )
            })
            .or_else(|| {
                self.view.as_ref().map(|view| {
                    let viewport = view.read(cx).viewport();
                    (
                        viewport.current_page(),
                        viewport.page_count(),
                        (viewport.zoom() * 100.0).round(),
                    )
                })
            });

        div()
            .id("bluefox-reader")
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(|reader, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" && reader.footer_menu.take().is_some() {
                    window.focus(&reader.focus, cx);
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .on_key_down(cx.listener(Self::keys))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .children(
                self.opening
                    .then(|| div().px_4().py_2().child(say(M::ReaderOpeningDocument))),
            )
            .children(self.show_find.then(|| {
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_1()
                    .child(div().w(px(230.0)).child(Input::new(&self.find)))
                    .child(
                        Button::new("find-next")
                            .label(say(M::ReaderFindNext))
                            .on_click(
                                cx.listener(|reader, _, window, cx| reader.find_next(window, cx)),
                            ),
                    )
                    .children(self.find_message.clone())
                    .child(
                        Button::new("close-find")
                            .label(say(M::CommonClose))
                            .ghost()
                            .on_click(cx.listener(|reader, _, window, cx| {
                                reader.show_find = false;
                                window.focus(&reader.focus, cx);
                                cx.notify();
                            })),
                    )
            }))
            .children(self.error.clone().map(|error| {
                div()
                    .px_4()
                    .py_2()
                    .text_color(palette.destructive.hsla())
                    .child(error)
            }))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(if let Some(presentation) = active_presentation {
                        div().size_full().child(presentation)
                    } else if let Some(pdf) = &self.pdf
                        && pdf.show_text
                    {
                        div().size_full().p_3().child(
                            TextView::html(("pdf-text", pdf.current), Self::pdf_text(pdf))
                                .selectable(true)
                                .scrollable(true)
                                .size_full(),
                        )
                    } else if let Some(pdf) = &self.pdf {
                        div().size_full().child(Self::pdf_pages(pdf, window))
                    } else if let Some(view) = &self.view {
                        div().size_full().child(view.clone())
                    } else {
                        div()
                    })
                    .child(self.scroll_watcher(cx)),
            )
            .children(
                status
                    .filter(|_| !self.presenting && !hidden)
                    .map(|(page, count, zoom)| self.footer(page, count, zoom, cx)),
            )
            .children(self.footer_menu(cx))
    }
}
