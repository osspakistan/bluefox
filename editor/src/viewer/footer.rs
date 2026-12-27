//! What surrounds one document: its footer and menus, and hiding the bars while
//! it scrolls.

use gpui::{
    ClipboardItem, Context, DispatchPhase, Div, InteractiveElement as _, IntoElement,
    MouseMoveEvent, ParentElement as _, ScrollEvent, SharedString, StatefulInteractiveElement as _,
    Styled as _, canvas, div, prelude::FluentBuilder as _, px, rgb,
};
use gpui_base::Disableable as _;
use gpui_component::button::{Button, ButtonVariants as _};

use super::Reader;
use crate::chrome::icons::Icon;
use crate::contract::{EditorCommand, ZoomLevel};
use crate::i18n::MessageKey as M;
use crate::language::say;
use crate::page_look::{self, PageLook};
use crate::theme::{self, ChromeTheme};

/// The title bar: 30 pixels, about a third slimmer than before.
pub(super) const BAR_HEIGHT: f32 = 30.0;

/// Scrolling this far down hides the bars; this far back up returns them.
const HIDE_AFTER: f32 = 48.0;
const SHOW_AFTER: f32 = 16.0;
/// The pointer this close to the top of the window returns the bars.
const TOP_EDGE: f32 = 4.0;

impl Reader {
    /// Whether the title bar and the footer are out of the way right now.
    pub(super) fn bars_hidden(&self) -> bool {
        self.hidden
            && self.solo
            && !self.presenting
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
    pub(super) fn set_bars_hidden(&mut self, hidden: bool, cx: &mut Context<Self>) {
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
        if self.presenting || !self.solo {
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
const COMPACT_BELOW: f32 = 420.0;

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
        let small = move |id: &'static str, icon: Icon, tip: SharedString| {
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
                small(
                    "previous-page",
                    Icon::ChevronLeft,
                    say(M::EditorPillPreviousPage),
                )
                .disabled(page == 0)
                .on_click(cx.listener(move |reader, _, window, cx| {
                    reader.command(EditorCommand::GoToPage(page.saturating_sub(1)), window, cx);
                })),
            )
            .child(count_text(format!("{} / {count}", (page + 1).min(count))))
            .child(
                small("next-page", Icon::ChevronRight, say(M::EditorPillNextPage))
                    .disabled(page + 1 >= count)
                    .on_click(cx.listener(move |reader, _, window, cx| {
                        reader.command(EditorCommand::GoToPage(page + 1), window, cx);
                    })),
            );
        let zooming = group()
            .child(
                small("zoom-out", Icon::Minus, say(M::CommonZoomOut)).on_click(cx.listener(
                    |reader, _, window, cx| reader.command(EditorCommand::ZoomOut, window, cx),
                )),
            )
            .child(count_text(format!("{zoom:.0}%")))
            .child(
                small("zoom-in", Icon::Plus, say(M::CommonZoomIn)).on_click(cx.listener(
                    |reader, _, window, cx| reader.command(EditorCommand::ZoomIn, window, cx),
                )),
            );

        let compact = self.width > 0.0 && self.width < COMPACT_BELOW;
        let text_shown = self.pdf.as_ref().is_some_and(|pdf| pdf.show_text);
        let settings = group()
            .justify_end()
            .children(text_shown.then(|| {
                Button::new("back-to-page")
                    .label(say(M::ReaderBackToPage))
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
                    .tooltip(say(M::ReaderPageColor))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xs()
                            .child(swatch(look, cx))
                            .children((!compact).then(|| look.label())),
                    )
                    .on_click(cx.listener(|reader, _, _, cx| {
                        reader.open_footer_menu(FooterMenu::PageColor, cx)
                    })),
            )
            .child(
                small("more", Icon::MoreVertical, say(M::CommonMore)).on_click(
                    cx.listener(|reader, _, _, cx| reader.open_footer_menu(FooterMenu::More, cx)),
                ),
            );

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
                        .label(say(M::ReaderPresent))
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
                    .children(
                        (!compact).then(|| div().w(px(1.0)).h(px(12.0)).bg(palette.border.hsla())),
                    )
                    .children((!compact).then_some(zooming)),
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
                        .child(look.label())
                        .on_click(cx.listener(move |reader, _, _, cx| {
                            page_look::choose(look);
                            reader.footer_menu = None;
                            // The other panes show pages too.
                            cx.refresh_windows();
                        }))
                }));
            }
            FooterMenu::More => {
                panel = panel.w(px(170.0)).child(
                    row("fit-width".into())
                        .child(say(M::CommonZoomFitWidth))
                        .on_click(cx.listener(|reader, _, window, cx| {
                            reader.footer_menu = None;
                            reader.command(EditorCommand::SetZoom(ZoomLevel::FitWidth), window, cx);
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
                                    say(M::ReaderShowPage)
                                } else {
                                    say(M::ReaderShowPageText)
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
                                .child(say(M::ReaderCopyPageText))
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
