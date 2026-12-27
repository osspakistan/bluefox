//! The File menu, the Home screen and the Open from URL box.

use std::path::Path;

use gpui::{
    Context, Div, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, img,
    prelude::FluentBuilder as _, px, rgba,
};
use gpui_component::{
    button::{Button, ButtonVariants as _},
    input::Input,
};

use super::bluefox_mark;
use super::footer::BAR_HEIGHT;
use super::workspace::Workspace;
use crate::app_menu;
use crate::i18n::{Arg, MessageKey as M};
use crate::language::{self, say, say_with};
use crate::theme::{self, ChromeTheme};

const FORMATS: &str = "PDF · DOC · DOCX · DOCM · DOTX · DOTM · ODT · RTF · TXT · Markdown";

impl Workspace {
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
                    .child(say(M::EditorDocumentsOpenFromComputer))
                    .child(hint("Ctrl+O".to_owned()))
                    .on_click(cx.listener(|space, _, window, cx| {
                        space.menu = false;
                        space.open(window, cx);
                    })),
            )
            .child(
                item("menu-url".into())
                    .child(say(M::ReaderOpenUrl))
                    .child(hint("Ctrl+L".to_owned()))
                    .on_click(cx.listener(|space, _, window, cx| space.ask_url(window, cx))),
            )
            .child(rule())
            .child(
                div()
                    .px_2()
                    .py_1()
                    .text_xs()
                    .text_color(palette.muted_foreground.hsla())
                    .child(if self.recent.is_empty() {
                        say(M::ReaderOpenRecentEmpty)
                    } else {
                        say(M::ReaderOpenRecent)
                    }),
            );
        for (index, entry) in self.recent.iter().take(6).enumerate() {
            let chosen = entry.clone();
            panel = panel.child(
                item(format!("menu-recent-{index}").into())
                    .child(div().min_w_0().truncate().child(entry.name()))
                    .child(hint(if entry.is_link() {
                        say(M::EditorCmdLink).to_string()
                    } else {
                        entry.age()
                    }))
                    .on_click(cx.listener(move |space, _, window, cx| {
                        space.open_recent(chosen.clone(), window, cx)
                    })),
            );
        }
        if !self.recent.is_empty() {
            panel = panel.child(rule()).child(
                item("menu-clear".into())
                    .child(say(M::EditorDocumentsClearRecent))
                    .on_click(cx.listener(|space, _, _, cx| space.clear_recent(cx))),
            );
        }
        let (current, own_name) = language::current();
        panel = panel.child(rule()).child(
            item("menu-language".into())
                .child(say(M::ReaderLanguage))
                .child(hint(own_name.to_owned()))
                .on_click(cx.listener(|space, _, _, cx| {
                    space.languages = !space.languages;
                    cx.notify();
                })),
        );
        if self.languages {
            panel = panel.child(
                div()
                    .id("languages")
                    .max_h(px(220.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .children(language::LANGUAGES.iter().map(|&(code, name, _)| {
                        item(format!("language-{code}").into())
                            .flex_none()
                            .when(code == current, |row| row.bg(palette.accent.hsla()))
                            .child(name)
                            .on_click(cx.listener(move |space, _, window, cx| {
                                space.speak(code, window, cx);
                            }))
                    })),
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
                        .on_click(cx.listener(|space, _, _, cx| {
                            space.menu = false;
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
                    .label(if self.fetching {
                        say(M::ViewerStatusOpening)
                    } else {
                        say(M::CommonOpenLink)
                    })
                    .on_click(cx.listener(|space, _, window, cx| space.open_typed_url(window, cx))),
            )
    }

    pub(super) fn url_dialog(&self, cx: &mut Context<Self>) -> Option<Div> {
        if !self.url_box {
            return None;
        }
        let palette = ChromeTheme::palette(cx);
        let close = cx.listener(|space: &mut Workspace, _: &gpui::ClickEvent, window, cx| {
            space.url_box = false;
            space.error = None;
            window.focus(&space.focus, cx);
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
                                        .child(say(M::ReaderOpenUrlTitle)),
                                )
                                .child(
                                    Button::new("url-close")
                                        .label(say(M::CommonCancel))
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
                                .child(say(M::ReaderUrlHint)),
                        }),
                ),
        )
    }

    /// The language choice at the foot of Home.
    fn home_language(&self, cx: &mut Context<Self>) -> Div {
        let palette = ChromeTheme::palette(cx);
        let (current, own_name) = language::current();
        let choices = self.home_languages.then(|| {
            div().flex().flex_wrap().justify_center().gap_1().children(
                language::LANGUAGES.iter().map(|&(code, name, _)| {
                    let button = Button::new(code).label(name);
                    let button = if code == current {
                        button.primary()
                    } else {
                        button.ghost()
                    };
                    button.on_click(cx.listener(move |space, _, window, cx| {
                        space.speak(code, window, cx);
                    }))
                }),
            )
        });
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .pt_3()
            .border_t_1()
            .border_color(palette.border.hsla())
            .child(
                Button::new("home-language")
                    .label(format!("{}: {own_name}", say(M::ReaderLanguage)))
                    .ghost()
                    .on_click(cx.listener(|space, _, _, cx| {
                        space.home_languages = !space.home_languages;
                        cx.notify();
                    })),
            )
            .children(choices)
            .children(app_menu::appimage().map(|program| {
                let added = app_menu::added(&program);
                Button::new("home-app-menu")
                    .label(say(if added {
                        M::ReaderRemoveFromMenu
                    } else {
                        M::ReaderAddToMenu
                    }))
                    .ghost()
                    .on_click(cx.listener(move |_, _, _, cx| {
                        app_menu::set(&program, !added);
                        cx.notify();
                    }))
            }))
            .child(self.home_update(cx))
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
                            .label(say(M::AppRailOpenFile))
                            .primary()
                            .on_click(cx.listener(|space, _, window, cx| space.open(window, cx))),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(muted)
                            .child(say(M::ReaderDropHint)),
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
                    .child(say(M::ReaderRecentEmpty)),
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
                    .on_click(cx.listener(move |space, _, window, cx| {
                        space.open_recent(chosen.clone(), window, cx)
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

        let back = self.current_doc().map(|tab| {
            Button::new("back")
                .label(say_with(M::ReaderBackTo, &[("name", Arg::Str(&tab.name))]))
                .ghost()
                .on_click(cx.listener(|space, _, window, cx| space.back_to_document(window, cx)))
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
                                                .child(say(M::ReaderTagline)),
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
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(say(M::AppQuickOpenGroupRecent)),
                                )
                                .children((!self.recent.is_empty()).then(|| {
                                    Button::new("home-clear")
                                        .label(say(M::ReaderClear))
                                        .ghost()
                                        .on_click(
                                            cx.listener(|space, _, _, cx| space.clear_recent(cx)),
                                        )
                                })),
                        )
                        .child(list)
                        .child(div().text_xs().text_color(muted).child(FORMATS))
                        .child(self.home_language(cx)),
                ),
            )
    }
}
