//! The desktop reader shell. The document is opened in memory with viewing access.

use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

use anyhow::Context as _;
use f_office_fonts::FontDb;
use gpui::{
    AppContext as _, Bounds, Context, Entity, ExternalPaths, FocusHandle, Focusable as _, Image,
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

use crate::contract::{EditorCommand, FindQuery, ThemeMode, ZoomLevel};
use crate::doc::load_native_system_fonts;
use crate::host::desktop::dialog;
use crate::host::open_document;
use crate::library::{self, Recent};
use crate::page_look;
use crate::presentation::{Done, Presentation, Source};
use crate::reader_formats::{self, Document};
use crate::theme::{self, ChromeTheme};
use crate::view::EditorView;

mod pdf;
mod shell;

use shell::FooterMenu;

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

pub fn run(path: Option<PathBuf>) {
    page_look::load();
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
                let reader = cx.new(|cx| {
                    let find =
                        cx.new(|cx| InputState::new(window, cx).placeholder("Find in document"));
                    let find_events = cx.subscribe_in(
                        &find,
                        window,
                        |reader: &mut Reader, _, event: &InputEvent, window, cx| {
                            if matches!(event, InputEvent::PressEnter { .. }) {
                                reader.find_next(window, cx);
                            }
                        },
                    );
                    let url = cx.new(|cx| {
                        InputState::new(window, cx).placeholder("Paste a direct link to a document")
                    });
                    let url_events = cx.subscribe_in(
                        &url,
                        window,
                        |reader: &mut Reader, _, event: &InputEvent, window, cx| {
                            if matches!(event, InputEvent::PressEnter { .. }) {
                                reader.open_typed_url(window, cx);
                            }
                        },
                    );
                    let mut reader = Reader {
                        hidden: false,
                        wheel: 0.0,
                        home: false,
                        menu: false,
                        url_box: false,
                        footer_menu: None,
                        url,
                        _url_events: url_events,
                        recent: library::load_recent(),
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
                    };
                    theme::apply_reader(ThemeMode::System, window.appearance(), cx);
                    window.focus(&reader.focus, cx);
                    if let Some(path) = path {
                        // Recent documents are remembered by their full path.
                        let path = std::path::absolute(&path).unwrap_or(path);
                        reader.load(path, window, cx);
                    }
                    reader
                });
                cx.new(|cx| gpui_component::Root::new(reader, window, cx))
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

struct Reader {
    /// The bars were scrolled away.
    hidden: bool,
    /// Wheel travel in one direction, positive downward.
    wheel: f32,
    /// Home is shown over an open document.
    home: bool,
    /// The File menu is open.
    menu: bool,
    /// The Open from URL box is open over a document.
    url_box: bool,
    /// The menu open above the footer.
    footer_menu: Option<FooterMenu>,
    url: Entity<InputState>,
    _url_events: Subscription,
    recent: Vec<Recent>,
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
    fn open_typed_url(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let url = self.url.read(cx).value().trim().to_owned();
        if !url.is_empty() {
            self.open_url(url, window, cx);
        }
    }

    /// Downloads a direct link to a document, then opens it.
    fn open_url(&mut self, url: String, window: &mut Window, cx: &mut Context<Self>) {
        self.open_request += 1;
        self.opening = true;
        self.error = None;
        let request = self.open_request;
        let link = url.clone();
        let fetched = cx
            .background_executor()
            .spawn(async move { library::download(&link) });
        cx.spawn_in(window, async move |reader, cx| {
            let result = fetched.await;
            let _ = reader.update_in(cx, |reader, window, cx| {
                if request != reader.open_request {
                    return;
                }
                match result {
                    Ok(path) => reader.load_from(path, Some(url), window, cx),
                    Err(error) => {
                        reader.opening = false;
                        reader.error = Some(format!("{error:#}").into());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn load(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.load_from(path, None, window, cx);
    }

    /// Opens a file. `link` is where it was downloaded from, if it was.
    fn load_from(
        &mut self,
        path: PathBuf,
        link: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
            let _ = reader.update_in(cx, |reader, window, cx| {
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
                        window.set_window_title(&format!("{} · Bluefox Reader", file_name(&path)));
                        let source = link.unwrap_or_else(|| path.to_string_lossy().into_owned());
                        library::remember(&mut reader.recent, source);
                        library::save_recent(&reader.recent);
                        reader.path = Some(path);
                        reader.home = false;
                        reader.url_box = false;
                        reader
                            .url
                            .update(cx, |url, cx| url.set_value("", window, cx));
                        window.focus(&reader.focus, cx);
                    }
                    Err(error) => {
                        reader.error = Some(format!("{}: {error:#}", file_name(&path)).into());
                    }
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
                0 => "No matches in the PDF text".to_owned(),
                1 => "1 matching page".to_owned(),
                count => format!("{count} matching pages"),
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
                    || "No matches".to_owned(),
                    |index| format!("{} of {}", index + 1, session.find_matches().len()),
                )
            }));
        }
        cx.notify();
    }

    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let folder = dialog::starting_directory(self.path.as_deref());
        cx.spawn_in(window, async move |reader, cx| {
            if let Some(path) = dialog::pick_reader_file(folder).await {
                let _ = reader.update_in(cx, |reader, window, cx| {
                    reader.load(path, window, cx);
                });
            }
        })
        .detach();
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

    /// Menus and boxes lie over everything, so Esc closes them before the
    /// document or Present sees the key.
    fn close_overlays(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !(self.menu || self.url_box || self.footer_menu.is_some()) {
            return false;
        }
        self.menu = false;
        self.url_box = false;
        self.footer_menu = None;
        window.focus(&self.focus, cx);
        cx.notify();
        true
    }

    /// One press of Esc undoes one layer: find, page text, fullscreen, then Home.
    fn step_back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.show_find {
            self.show_find = false;
        } else if let Some(pdf) = self.pdf.as_mut().filter(|pdf| pdf.show_text && !self.home) {
            pdf.show_text = false;
        } else if window.is_fullscreen() {
            window.toggle_fullscreen();
        } else if self.home && self.has_document() {
            self.home = false;
            self.error = None;
        } else {
            return false;
        }
        window.focus(&self.focus, cx);
        cx.notify();
        true
    }

    fn keys(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if key.modifiers.control || key.modifiers.platform {
            match key.key.as_str() {
                "o" => {
                    cx.stop_propagation();
                    self.menu = false;
                    self.open(window, cx);
                }
                "l" => {
                    cx.stop_propagation();
                    self.ask_url(window, cx);
                }
                "f" if !self.presenting && !self.show_home() && self.has_document() => {
                    cx.stop_propagation();
                    self.show_find = true;
                    window.focus(&self.find.read(cx).focus_handle(cx), cx);
                    cx.notify();
                }
                _ => {}
            }
        } else if key.key == "escape" && self.step_back(window, cx) {
            cx.stop_propagation();
        }
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

impl Render for Reader {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        let palette = ChromeTheme::palette(cx);
        let home = self.show_home();
        if !home && !self.presenting {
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
            // Before the focused field or view, so an open menu closes first.
            .capture_key_down(cx.listener(|reader, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" && reader.close_overlays(window, cx) {
                    cx.stop_propagation();
                }
            }))
            .on_key_down(cx.listener(Self::keys))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .on_drop(cx.listener(|reader, files: &ExternalPaths, window, cx| {
                if let Some(path) = files.paths().first() {
                    reader.load(path.clone(), window, cx);
                }
            }))
            .bg(palette.background.hsla())
            .text_color(palette.foreground.hsla())
            .children((!hidden).then(|| self.title_bar(window, cx)))
            .children(
                (self.opening && !home && !self.url_box)
                    .then(|| div().px_4().py_2().child("Opening document…")),
            )
            .children(self.show_find.then(|| {
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_1()
                    .child(div().w(px(230.0)).child(Input::new(&self.find)))
                    .child(Button::new("find-next").label("Find next").on_click(
                        cx.listener(|reader, _, window, cx| reader.find_next(window, cx)),
                    ))
                    .children(self.find_message.clone())
                    .child(
                        Button::new("close-find")
                            .label("Close")
                            .ghost()
                            .on_click(cx.listener(|reader, _, window, cx| {
                                reader.show_find = false;
                                window.focus(&reader.focus, cx);
                                cx.notify();
                            })),
                    )
            }))
            .children(
                self.error
                    .clone()
                    .filter(|_| !home && !self.url_box)
                    .map(|error| {
                        div()
                            .px_4()
                            .py_2()
                            .text_color(palette.destructive.hsla())
                            .child(error)
                    }),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(if home {
                        div().size_full().child(self.home_screen(cx))
                    } else if let Some(presentation) = active_presentation {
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
                    .filter(|_| !self.presenting && !home && !hidden)
                    .map(|(page, count, zoom)| self.footer(page, count, zoom, cx)),
            )
            .children(self.file_menu(cx))
            .children(self.footer_menu(cx))
            .children(self.url_dialog(cx))
    }
}
