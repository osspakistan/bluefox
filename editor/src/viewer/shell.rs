//! The reader's chrome around a document: title bar, File menu, Home screen and
//! the Open from URL box.

use std::path::Path;

use gpui::{
    ClipboardItem, Context, DispatchPhase, Div, FontWeight, InteractiveElement as _, IntoElement,
    MouseMoveEvent, ParentElement as _, ScrollEvent, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, canvas, div, img, prelude::FluentBuilder as _, px, rgb, rgba,
};
use gpui_base::Disableable as _;
use gpui_component::{
    TitleBar,
    button::{Button, ButtonVariants as _},
    input::Input,
};

use super::{Reader, bluefox_mark, file_name};
use crate::chrome::icons::Icon;
use crate::contract::{EditorCommand, ThemeMode, ZoomLevel};
use crate::library::Recent;
use crate::page_look::{self, PageLook};
use crate::theme::{self, ChromeTheme};

/// The title bar: 30 pixels, about a third slimmer than before.
pub(super) const BAR_HEIGHT: f32 = 30.0;
const FORMATS: &str = "PDF · DOC · DOCX · DOCM · DOTX · DOTM · ODT · RTF · TXT · Markdown";

impl Reader {
    pub(super) fn has_document(&self) -> bool {
        self.pdf.is_some() || self.view.is_some()
    }

    pub(super) fn show_home(&self) -> bool {
        self.home || !self.has_document()
    }

    fn go_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.footer_menu = None;
        if self.presenting {
            self.toggle_presentation(window, cx);
        }
        self.home = true;
        self.menu = false;
        self.url_box = false;
        self.show_find = false;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn back_to_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.home = false;
        self.error = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Asks for a link: in the field on Home, or in a box over the document.
    pub(super) fn ask_url(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = false;
        self.url_box = !self.show_home();
        self.error = None;
        let input = self.url.clone();
        window.on_next_frame(move |window, cx| {
            use gpui::Focusable as _;
            window.focus(&input.read(cx).focus_handle(cx), cx);
        });
        cx.notify();
    }

    fn open_recent(&mut self, entry: Recent, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = false;
        if entry.is_link() {
            self.open_url(entry.source, window, cx);
        } else if Path::new(&entry.source).is_file() {
            self.load(entry.source.into(), window, cx);
        } else {
            self.recent.retain(|old| old.source != entry.source);
            crate::library::save_recent(&self.recent);
            self.error = Some(format!("{} is no longer there.", entry.name()).into());
            cx.notify();
        }
    }

    fn clear_recent(&mut self, cx: &mut Context<Self>) {
        self.recent.clear();
        crate::library::save_recent(&self.recent);
        self.menu = false;
        cx.notify();
    }

    pub(super) fn title_bar(&self, window: &Window, cx: &mut Context<Self>) -> TitleBar {
        let palette = ChromeTheme::palette(cx);
        let dark = ChromeTheme::global(cx).dark;
        let maximized = window.is_maximized();
        let title = self
            .path
            .as_deref()
            .filter(|_| !self.show_home())
            .map(|path| SharedString::from(file_name(path)));
        let side_width = px(190.0);
        let control = |id, icon: Icon, label| {
            Button::new(id)
                .ghost()
                .size(px(24.0))
                .p_0()
                .tooltip(label)
                .child(icon.element(12.0, palette.foreground.hsla()))
        };
        let word = |id, label: &'static str, on: bool| {
            let button = Button::new(id).label(label).h(px(22.0)).px_2().text_sm();
            if on {
                button.secondary()
            } else {
                button.ghost()
            }
        };
        let left = div()
            .w(side_width)
            .flex_none()
            .flex()
            .items_center()
            .gap_1()
            .child(img(bluefox_mark(dark)).size(px(16.0)).mr_1())
            .child(
                word("home", "Home", self.show_home())
                    .on_click(cx.listener(|reader, _, window, cx| reader.go_home(window, cx))),
            )
            .child(
                word("file", "File", self.menu).on_click(cx.listener(|reader, _, _, cx| {
                    reader.menu = !reader.menu;
                    cx.notify();
                })),
            );
        let right = div()
            .w(side_width)
            .flex_none()
            .flex()
            .items_center()
            .justify_end()
            .gap_1()
            .child(
                control(
                    "theme",
                    if dark { Icon::Sun } else { Icon::Moon },
                    if dark { "Light mode" } else { "Dark mode" },
                )
                .on_click(cx.listener(move |_, _, window, cx| {
                    let mode = if dark {
                        ThemeMode::Light
                    } else {
                        ThemeMode::Dark
                    };
                    theme::apply_reader(mode, window.appearance(), cx);
                    cx.notify();
                })),
            );
        #[cfg(not(target_os = "macos"))]
        let right = right
            .child(div().h(px(12.0)).w(px(1.0)).bg(palette.border.hsla()))
            .child(
                control("minimize", Icon::Minus, "Minimize")
                    .on_click(|_, window, _| window.minimize_window()),
            )
            .child(
                control(
                    "maximize",
                    if maximized {
                        Icon::WindowRestore
                    } else {
                        Icon::WindowMaximize
                    },
                    if maximized { "Restore" } else { "Maximize" },
                )
                .on_click(|_, window, _| window.zoom_window()),
            )
            .child(control("close", Icon::Close, "Close").on_click(|_, _, cx| cx.quit()));

        let bar = TitleBar::new()
            .window_controls(false)
            .h(px(BAR_HEIGHT))
            .bg(palette.card.hsla())
            .border_color(palette.border.hsla());
        #[cfg(not(target_os = "macos"))]
        let bar = bar.pl_0();

        bar.child(
            div()
                .size_full()
                .flex()
                .items_center()
                .px_2()
                .gap_2()
                .child(left)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_center()
                        .text_sm()
                        .text_color(palette.muted_foreground.hsla())
                        .children(title),
                )
                .child(right),
        )
    }

    /// The File menu and the layer that closes it on a click elsewhere.
    pub(super) fn file_menu(&self, cx: &mut Context<Self>) -> Option<Div> {
        if !self.menu {
            return None;
        }
        let palette = ChromeTheme::palette(cx);
        let item = |id: SharedString| {
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .px_2()
                .py_1()
                .rounded(px(theme::READER_RADIUS - 1.0))
                .text_sm()
                .cursor_pointer()
                .hover(move |style| style.bg(palette.accent.hsla()))
        };
        let hint = |text: String| {
            div()
                .flex_none()
                .text_xs()
                .text_color(palette.muted_foreground.hsla())
                .child(text)
        };
        let rule = || div().h(px(1.0)).my_1().bg(palette.border.hsla());

        let mut panel = div()
            .absolute()
            .top(px(BAR_HEIGHT + 2.0))
            .left(px(70.0))
            .w(px(280.0))
            .p_1()
            .flex()
            .flex_col()
            .rounded(px(theme::READER_RADIUS))
            .border_1()
            .border_color(palette.border.hsla())
            .bg(palette.popover.hsla())
            .shadow_lg()
            .occlude()
            .child(
                item("menu-open".into())
                    .child("Open from computer…")
                    .child(hint("Ctrl+O".to_owned()))
                    .on_click(cx.listener(|reader, _, window, cx| {
                        reader.menu = false;
                        reader.open(window, cx);
                    })),
            )
            .child(
                item("menu-url".into())
                    .child("Open from URL…")
                    .child(hint("Ctrl+L".to_owned()))
                    .on_click(cx.listener(|reader, _, window, cx| reader.ask_url(window, cx))),
            )
            .child(rule())
            .child(
                div()
                    .px_2()
                    .py_1()
                    .text_xs()
                    .text_color(palette.muted_foreground.hsla())
                    .child(if self.recent.is_empty() {
                        "Open recent: nothing yet"
                    } else {
                        "Open recent"
                    }),
            );
        for (index, entry) in self.recent.iter().take(6).enumerate() {
            let chosen = entry.clone();
            panel = panel.child(
                item(format!("menu-recent-{index}").into())
                    .child(div().min_w_0().truncate().child(entry.name()))
                    .child(hint(if entry.is_link() {
                        "Link".to_owned()
                    } else {
                        entry.age()
                    }))
                    .on_click(cx.listener(move |reader, _, window, cx| {
                        reader.open_recent(chosen.clone(), window, cx)
                    })),
            );
        }
        if !self.recent.is_empty() {
            panel = panel.child(rule()).child(
                item("menu-clear".into())
                    .child("Clear recent")
                    .on_click(cx.listener(|reader, _, _, cx| reader.clear_recent(cx))),
            );
        }
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .child(
                    div()
                        .id("menu-backdrop")
                        .absolute()
                        .top(px(BAR_HEIGHT))
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .occlude()
                        .on_click(cx.listener(|reader, _, _, cx| {
                            reader.menu = false;
                            cx.notify();
                        })),
                )
                .child(panel),
        )
    }

    /// The link field with its button, on Home and in the box over a document.
    fn url_field(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().flex_1().min_w_0().child(Input::new(&self.url)))
            .child(
                Button::new("open-link")
                    .label(if self.opening {
                        "Opening…"
                    } else {
                        "Open link"
                    })
                    .on_click(
                        cx.listener(|reader, _, window, cx| reader.open_typed_url(window, cx)),
                    ),
            )
    }

    pub(super) fn url_dialog(&self, cx: &mut Context<Self>) -> Option<Div> {
        if !self.url_box {
            return None;
        }
        let palette = ChromeTheme::palette(cx);
        let close = cx.listener(|reader: &mut Reader, _: &gpui::ClickEvent, window, cx| {
            reader.url_box = false;
            reader.error = None;
            window.focus(&reader.focus, cx);
            cx.notify();
        });
        Some(
            div()
                .absolute()
                .top(px(BAR_HEIGHT))
                .bottom_0()
                .left_0()
                .right_0()
                .bg(rgba(0x0000_0055))
                .occlude()
                .flex()
                .justify_center()
                .items_start()
                .pt_12()
                .child(
                    div()
                        .w(px(480.0))
                        .p_3()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .rounded(px(theme::READER_RADIUS))
                        .border_1()
                        .border_color(palette.border.hsla())
                        .bg(palette.popover.hsla())
                        .shadow_lg()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child("Open from URL"),
                                )
                                .child(
                                    Button::new("url-close")
                                        .label("Cancel")
                                        .ghost()
                                        .on_click(close),
                                ),
                        )
                        .child(self.url_field(cx))
                        .child(match &self.error {
                            Some(error) => div()
                                .text_sm()
                                .text_color(palette.destructive.hsla())
                                .child(error.clone()),
                            None => div()
                                .text_sm()
                                .text_color(palette.muted_foreground.hsla())
                                .child("Use the direct link to a document file."),
                        }),
                ),
        )
    }

    pub(super) fn home_screen(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = ChromeTheme::palette(cx);
        let dark = ChromeTheme::global(cx).dark;
        let muted = palette.muted_foreground.hsla();
        let card = move || {
            div()
                .rounded(px(theme::READER_RADIUS))
                .border_1()
                .border_color(palette.border.hsla())
                .bg(palette.card.hsla())
        };

        let opener = card()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        Button::new("home-open")
                            .label("Open a file")
                            .primary()
                            .on_click(cx.listener(|reader, _, window, cx| reader.open(window, cx))),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(muted)
                            .child("or drop one anywhere in this window"),
                    ),
            )
            .child(self.url_field(cx))
            .children(self.error.clone().map(|error| {
                div()
                    .text_sm()
                    .text_color(palette.destructive.hsla())
                    .child(error)
            }));

        let mut list = card().flex().flex_col().p_1();
        if self.recent.is_empty() {
            list = list.child(
                div()
                    .p_3()
                    .text_sm()
                    .text_color(muted)
                    .child("Documents you open will appear here."),
            );
        }
        for (index, entry) in self.recent.iter().enumerate() {
            let chosen = entry.clone();
            let name = entry.name();
            let kind = Path::new(&name).extension().map_or_else(
                || "DOC".to_owned(),
                |ext| ext.to_string_lossy().to_ascii_uppercase(),
            );
            list = list.child(
                div()
                    .id(("recent", index))
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_2()
                    .py_2()
                    .rounded(px(theme::READER_RADIUS - 1.0))
                    .cursor_pointer()
                    .hover(move |style| style.bg(palette.accent.hsla()))
                    .on_click(cx.listener(move |reader, _, window, cx| {
                        reader.open_recent(chosen.clone(), window, cx)
                    }))
                    .child(
                        div()
                            .w(px(44.0))
                            .flex_none()
                            .py_1()
                            .rounded(px(theme::READER_RADIUS - 1.0))
                            .border_1()
                            .border_color(palette.border.hsla())
                            .text_center()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(palette.primary.hsla())
                            .child(kind),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().font_weight(FontWeight::MEDIUM).child(name))
                            .child(
                                div()
                                    .truncate()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(entry.place()),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_xs()
                            .text_color(muted)
                            .child(entry.age()),
                    ),
            );
        }

        let back = self
            .path
            .as_deref()
            .filter(|_| self.has_document())
            .map(|path| {
                Button::new("back")
                    .label(format!("Back to {}", file_name(path)))
                    .ghost()
                    .on_click(
                        cx.listener(|reader, _, window, cx| reader.back_to_document(window, cx)),
                    )
            });

        div()
            .id("home-screen")
            .size_full()
            .overflow_y_scroll()
            .child(
                div().flex().justify_center().px_4().child(
                    div()
                        .w_full()
                        .max_w(px(620.0))
                        .py_8()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(img(bluefox_mark(dark)).size(px(36.0)))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .text_xl()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child("Bluefox Reader"),
                                        )
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(muted)
                                                .child("Read and present your documents."),
                                        ),
                                )
                                .children(back),
                        )
                        .child(opener)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(div().font_weight(FontWeight::SEMIBOLD).child("Recent"))
                                .children((!self.recent.is_empty()).then(|| {
                                    Button::new("home-clear").label("Clear").ghost().on_click(
                                        cx.listener(|reader, _, _, cx| reader.clear_recent(cx)),
                                    )
                                })),
                        )
                        .child(list)
                        .child(div().text_xs().text_color(muted).child(FORMATS)),
                ),
            )
    }
}

/// Scrolling this far down hides the bars; this far back up returns them.
const HIDE_AFTER: f32 = 48.0;
const SHOW_AFTER: f32 = 16.0;
/// The pointer this close to the top of the window returns the bars.
const TOP_EDGE: f32 = 4.0;

impl Reader {
    /// Whether the title bar and the footer are out of the way right now.
    pub(super) fn bars_hidden(&self) -> bool {
        self.hidden
            && !self.presenting
            && !self.show_home()
            && !self.menu
            && !self.url_box
            && self.footer_menu.is_none()
            && !self.show_find
    }

    fn document_scroll(&self, cx: &gpui::App) -> f32 {
        match (&self.pdf, &self.view) {
            (Some(pdf), _) => pdf.scroll_y(),
            (None, Some(view)) => view.read(cx).scroll_y(),
            _ => 0.0,
        }
    }

    /// Hides or returns the bars, and scrolls by the title bar's height so the
    /// words on screen stay where they are.
    fn set_bars_hidden(&mut self, hidden: bool, cx: &mut Context<Self>) {
        if self.hidden == hidden {
            return;
        }
        self.hidden = hidden;
        self.wheel = 0.0;
        let delta = if hidden { -BAR_HEIGHT } else { BAR_HEIGHT };
        if self.document_scroll(cx) > BAR_HEIGHT {
            if let Some(pdf) = &self.pdf {
                pdf.scroll_by(delta);
            } else if let Some(view) = &self.view {
                view.update(cx, |view, cx| view.scroll_by(delta, cx));
            }
        }
        cx.notify();
    }

    fn wheel_turned(&mut self, down: f32, cx: &mut Context<Self>) {
        if self.presenting || self.show_home() {
            return;
        }
        // A change of direction starts the count again.
        if down * self.wheel < 0.0 {
            self.wheel = 0.0;
        }
        self.wheel += down;
        if self.wheel > HIDE_AFTER && self.document_scroll(cx) > HIDE_AFTER {
            self.set_bars_hidden(true, cx);
        } else if self.wheel < -SHOW_AFTER {
            self.set_bars_hidden(false, cx);
        }
    }

    /// An invisible layer that hears the wheel before the document takes it.
    pub(super) fn scroll_watcher(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let reader = cx.entity();
        canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                let wheel = reader.clone();
                window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture
                        || event.modifiers.control
                        || !bounds.contains(&event.position)
                    {
                        return;
                    }
                    let down = -f32::from(event.delta.pixel_delta(window.line_height()).y);
                    wheel.update(cx, |reader, cx| reader.wheel_turned(down, cx));
                });
                let pointer = reader.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && f32::from(event.position.y) <= TOP_EDGE {
                        pointer.update(cx, |reader, cx| reader.set_bars_hidden(false, cx));
                    }
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }
}

/// The footer's height, which its menus sit just above.
const FOOTER_HEIGHT: f32 = 30.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FooterMenu {
    /// White, Soft or Dark pages.
    PageColor,
    /// Fit width and, for a PDF, its text.
    More,
}

impl Reader {
    fn open_footer_menu(&mut self, menu: FooterMenu, cx: &mut Context<Self>) {
        self.footer_menu = (self.footer_menu != Some(menu)).then_some(menu);
        cx.notify();
    }

    /// Page turning and zoom in the middle; how the page looks, and the rest,
    /// at the right.
    pub(super) fn footer(
        &self,
        page: usize,
        count: usize,
        zoom: f64,
        cx: &mut Context<Self>,
    ) -> Div {
        let palette = ChromeTheme::palette(cx);
        let small = move |id: &'static str, icon: Icon, tip: &'static str| {
            Button::new(id)
                .ghost()
                .size(px(22.0))
                .p_0()
                .tooltip(tip)
                .child(icon.element(12.0, palette.foreground.hsla()))
        };
        let count_text = |text: String| {
            div()
                .min_w(px(46.0))
                .text_center()
                .text_xs()
                .text_color(palette.muted_foreground.hsla())
                .child(text)
        };
        let group = || div().flex().items_center().gap_1();
        let look = crate::theme::page_look(cx);

        let pages = group()
            .child(
                small("previous-page", Icon::ChevronLeft, "Previous page")
                    .disabled(page == 0)
                    .on_click(cx.listener(move |reader, _, window, cx| {
                        reader.command(EditorCommand::GoToPage(page.saturating_sub(1)), window, cx);
                    })),
            )
            .child(count_text(format!("{} / {count}", (page + 1).min(count))))
            .child(
                small("next-page", Icon::ChevronRight, "Next page")
                    .disabled(page + 1 >= count)
                    .on_click(cx.listener(move |reader, _, window, cx| {
                        reader.command(EditorCommand::GoToPage(page + 1), window, cx);
                    })),
            );
        let zooming = group()
            .child(
                small("zoom-out", Icon::Minus, "Zoom out").on_click(cx.listener(
                    |reader, _, window, cx| reader.command(EditorCommand::ZoomOut, window, cx),
                )),
            )
            .child(count_text(format!("{zoom:.0}%")))
            .child(
                small("zoom-in", Icon::Plus, "Zoom in").on_click(cx.listener(
                    |reader, _, window, cx| reader.command(EditorCommand::ZoomIn, window, cx),
                )),
            );

        let text_shown = self.pdf.as_ref().is_some_and(|pdf| pdf.show_text);
        let settings = group()
            .justify_end()
            .children(text_shown.then(|| {
                Button::new("back-to-page")
                    .label("Back to page")
                    .ghost()
                    .h(px(22.0))
                    .text_xs()
                    .on_click(cx.listener(|reader, _, _, cx| reader.toggle_page_text(cx)))
            }))
            .child(
                Button::new("page-colors")
                    .ghost()
                    .h(px(22.0))
                    .px_2()
                    .tooltip("Page color")
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xs()
                            .child(swatch(look, cx))
                            .child(look.name()),
                    )
                    .on_click(cx.listener(|reader, _, _, cx| {
                        reader.open_footer_menu(FooterMenu::PageColor, cx)
                    })),
            )
            .child(small("more", Icon::MoreVertical, "More").on_click(
                cx.listener(|reader, _, _, cx| reader.open_footer_menu(FooterMenu::More, cx)),
            ));

        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .h(px(FOOTER_HEIGHT))
            .px_2()
            .bg(palette.card.hsla())
            .border_t_1()
            .border_color(palette.border.hsla())
            // Equal sides keep the middle group centered.
            .child(
                group().flex_1().min_w_0().child(
                    Button::new("present")
                        .label("Present")
                        .ghost()
                        .h(px(22.0))
                        .px_2()
                        .text_xs()
                        .on_click(cx.listener(|reader, _, window, cx| {
                            reader.footer_menu = None;
                            reader.toggle_presentation(window, cx);
                        })),
                ),
            )
            .child(
                group()
                    .gap_3()
                    .child(pages)
                    .child(div().w(px(1.0)).h(px(12.0)).bg(palette.border.hsla()))
                    .child(zooming),
            )
            .child(settings.flex_1().min_w_0())
    }

    fn toggle_page_text(&mut self, cx: &mut Context<Self>) {
        if let Some(pdf) = &mut self.pdf {
            pdf.show_text = !pdf.show_text;
        }
        self.footer_menu = None;
        cx.notify();
    }

    /// The menu open above the footer, and the layer that closes it.
    pub(super) fn footer_menu(&self, cx: &mut Context<Self>) -> Option<Div> {
        let menu = self.footer_menu?;
        let palette = ChromeTheme::palette(cx);
        let row = move |id: gpui::ElementId| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap_2()
                .px_2()
                .py_1()
                .rounded(px(theme::READER_RADIUS - 1.0))
                .text_sm()
                .cursor_pointer()
                .hover(move |style| style.bg(palette.accent.hsla()))
        };
        let mut panel = div()
            .absolute()
            .right(px(8.0))
            .bottom(px(FOOTER_HEIGHT + 4.0))
            .p_1()
            .flex()
            .flex_col()
            .rounded(px(theme::READER_RADIUS))
            .border_1()
            .border_color(palette.border.hsla())
            .bg(palette.popover.hsla())
            .shadow_lg()
            .occlude();
        match menu {
            FooterMenu::PageColor => {
                let chosen = crate::theme::page_look(cx);
                panel = panel.w(px(130.0)).children(PageLook::ALL.map(|look| {
                    row(("page-look", look as usize).into())
                        .when(look == chosen, |row| row.bg(palette.accent.hsla()))
                        .child(swatch(look, cx))
                        .child(look.name())
                        .on_click(cx.listener(move |reader, _, _, cx| {
                            page_look::choose(look);
                            reader.footer_menu = None;
                            cx.notify();
                        }))
                }));
            }
            FooterMenu::More => {
                panel =
                    panel
                        .w(px(170.0))
                        .child(
                            row("fit-width".into())
                                .child("Fit width")
                                .on_click(cx.listener(|reader, _, window, cx| {
                                    reader.footer_menu = None;
                                    reader.command(
                                        EditorCommand::SetZoom(ZoomLevel::FitWidth),
                                        window,
                                        cx,
                                    );
                                    cx.notify();
                                })),
                        );
                if let Some(pdf) = &self.pdf {
                    let has_text = pdf
                        .text
                        .get(pdf.current)
                        .is_some_and(|text| !text.trim().is_empty());
                    let dim = palette.muted_foreground.hsla();
                    panel = panel
                        .child(
                            row("page-text".into())
                                .child(if pdf.show_text {
                                    "Show page"
                                } else {
                                    "Show page text"
                                })
                                .when(!has_text && !pdf.show_text, |row| row.text_color(dim))
                                .on_click(cx.listener(move |reader, _, _, cx| {
                                    if has_text || text_shown(reader) {
                                        reader.toggle_page_text(cx);
                                    }
                                })),
                        )
                        .child(
                            row("copy-text".into())
                                .child("Copy page text")
                                .when(!has_text, |row| row.text_color(dim))
                                .on_click(cx.listener(|reader, _, _, cx| {
                                    if let Some(pdf) = &reader.pdf
                                        && let Some(text) = pdf.text.get(pdf.current)
                                        && !text.trim().is_empty()
                                    {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            text.trim_end().to_owned(),
                                        ));
                                        reader.footer_menu = None;
                                        cx.notify();
                                    }
                                })),
                        );
                }
            }
        }
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .child(
                    div()
                        .id("footer-backdrop")
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .bottom(px(FOOTER_HEIGHT))
                        .occlude()
                        .on_click(cx.listener(|reader, _, _, cx| {
                            reader.footer_menu = None;
                            cx.notify();
                        })),
                )
                .child(panel),
        )
    }
}

fn text_shown(reader: &Reader) -> bool {
    reader.pdf.as_ref().is_some_and(|pdf| pdf.show_text)
}

/// A dot of a page color's paper.
fn swatch(look: PageLook, cx: &gpui::App) -> Div {
    let palette = ChromeTheme::palette(cx);
    div()
        .size(px(11.0))
        .rounded_full()
        .border_1()
        .border_color(palette.muted_foreground.hsla())
        .bg(rgb(look.paper()))
}
