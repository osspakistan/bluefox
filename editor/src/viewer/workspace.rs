//! The window: tabs, each holding up to four documents in panes side by side.

use std::{
    cell::Cell,
    path::{Path, PathBuf},
    rc::Rc,
};

use bluefox_fonts::FontDb;
use gpui::{
    AnyElement, AppContext as _, Context, Entity, ExternalPaths, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, canvas, div,
    img, px,
};
use gpui_base::Disableable as _;
use gpui_component::{
    TitleBar,
    button::{Button, ButtonVariants as _},
    input::{InputEvent, InputState},
};

use super::footer::BAR_HEIGHT;
use super::update::{Notice, Update};
use super::{Reader, ReaderEvent, bluefox_mark, file_name};
use crate::chrome::icons::Icon;
use crate::contract::ThemeMode;
use crate::host::desktop::dialog;
use crate::i18n::MessageKey as M;
use crate::language::{self, say};
use crate::library::{self, Recent};
use crate::theme::{self, ChromeTheme};

const MOST_PANES: usize = 4;
/// The narrowest a pane may be.
const PANE_WIDTH: f32 = 360.0;
/// Tabs stop shrinking here, while part of a name can still be read; the rest
/// go into a list.
const TAB_MIN: f32 = 110.0;
/// The room the plus and the list button take in the tab strip.
const PLUS_WIDTH: f32 = 30.0;
const LIST_WIDTH: f32 = 48.0;

/// One open document.
pub(super) struct Doc {
    id: u64,
    reader: Entity<Reader>,
    /// The path or link, so one document is not opened twice.
    source: String,
    pub name: String,
    _events: [Subscription; 2],
}

/// What one tab shows: documents side by side. It always holds at least one.
struct Tab {
    id: u64,
    /// Left to right; `None` is a pane waiting for its document.
    panes: Vec<Option<Doc>>,
    focused: usize,
}

impl Tab {
    fn focused_doc(&self) -> Option<&Doc> {
        self.panes.get(self.focused).and_then(Option::as_ref)
    }

    /// The focused document, or the first one while an empty pane has focus.
    fn leading_doc(&self) -> Option<&Doc> {
        self.focused_doc()
            .or_else(|| self.panes.iter().flatten().next())
    }
}

pub(super) struct Workspace {
    fonts: FontDb,
    face_count: usize,
    tabs: Vec<Tab>,
    /// The tab on screen.
    current: usize,
    /// The leftmost tab in the bar, when not all of them fit.
    first_tab: usize,
    /// The tab strip's width as last painted.
    strip: Rc<Cell<f32>>,
    /// How many tabs the bar holds.
    bar_count: usize,
    /// The list of tabs that do not fit is open.
    tab_list: bool,
    next_id: u64,
    /// Home is shown over the open documents.
    pub home: bool,
    /// The File menu is open.
    pub menu: bool,
    /// The File menu lists the languages.
    pub languages: bool,
    /// Home lists the languages.
    pub home_languages: bool,
    pub(super) update: Update,
    pub(super) notice: Option<Notice>,
    /// The Open from URL box is open over a document.
    pub url_box: bool,
    pub url: Entity<InputState>,
    _url_events: Subscription,
    /// A link is being downloaded.
    pub fetching: bool,
    request: u64,
    pub recent: Vec<Recent>,
    pub error: Option<SharedString>,
    pub focus: FocusHandle,
}

impl Workspace {
    pub(super) fn new(
        fonts: FontDb,
        face_count: usize,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let url = cx.new(|cx| InputState::new(window, cx).placeholder(say(M::ReaderPasteLink)));
        let url_events = cx.subscribe_in(
            &url,
            window,
            |space: &mut Self, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    space.open_typed_url(window, cx);
                }
            },
        );
        let mut space = Self {
            fonts,
            face_count,
            tabs: Vec::new(),
            current: 0,
            first_tab: 0,
            strip: Rc::default(),
            bar_count: 0,
            tab_list: false,
            next_id: 0,
            home: true,
            menu: false,
            languages: false,
            home_languages: false,
            update: Update::default(),
            notice: None,
            url_box: false,
            url,
            _url_events: url_events,
            fetching: false,
            request: 0,
            recent: library::load_recent(),
            error: None,
            focus: cx.focus_handle(),
        };
        theme::apply_reader(ThemeMode::System, window.appearance(), cx);
        window.focus(&space.focus, cx);
        for path in paths {
            // Recent documents are remembered by their full path.
            let path = std::path::absolute(&path).unwrap_or(path);
            space.open_path(path, None, window, cx);
        }
        space
    }

    fn tab(&self) -> Option<&Tab> {
        self.tabs.get(self.current)
    }

    /// The document of the pane in use.
    fn active(&self) -> Option<&Doc> {
        self.tab().and_then(Tab::focused_doc)
    }

    /// The document that stands for the current tab.
    pub(super) fn current_doc(&self) -> Option<&Doc> {
        self.tab().and_then(Tab::leading_doc)
    }

    /// The tab and pane showing the document for which `is` holds.
    fn find(&self, is: impl Fn(&Doc) -> bool) -> Option<(usize, usize)> {
        self.tabs.iter().enumerate().find_map(|(tab, t)| {
            t.panes
                .iter()
                .position(|doc| doc.as_ref().is_some_and(&is))
                .map(|pane| (tab, pane))
        })
    }

    fn focus_active(&self, window: &mut Window, cx: &mut Context<Self>) {
        match self.active().filter(|_| !self.home) {
            Some(doc) => window.focus(&doc.reader.read(cx).focus.clone(), cx),
            None => window.focus(&self.focus, cx),
        }
    }

    /// Leaves Home and any menu for what is now in front.
    fn reveal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.home = false;
        self.menu = false;
        self.tab_list = false;
        self.url_box = false;
        self.error = None;
        self.focus_active(window, cx);
        cx.notify();
    }

    fn show(&mut self, tab: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.current = tab.min(self.tabs.len().saturating_sub(1));
        self.reveal(window, cx);
    }

    /// Whether what opens next goes into an empty pane rather than a new tab.
    fn pane_is_waiting(&self) -> bool {
        !self.home && self.tab().is_some() && self.active().is_none()
    }

    /// Puts a document into the waiting pane, or else into a tab of its own.
    fn place(&mut self, doc: Doc, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane_is_waiting() {
            let tab = &mut self.tabs[self.current];
            tab.panes[tab.focused] = Some(doc);
        } else {
            let id = self.next_id;
            self.next_id += 1;
            self.tabs.push(Tab {
                id,
                panes: vec![Some(doc)],
                focused: 0,
            });
            self.current = self.tabs.len() - 1;
        }
        self.reveal(window, cx);
    }

    /// Goes to a document that is already open. An empty pane waiting for it
    /// takes it over from its tab, keeping the place read to.
    fn go_to(&mut self, tab: usize, pane: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane_is_waiting() && tab != self.current {
            let waiting = self.tabs[self.current].id;
            let doc = self.take(tab, pane);
            // Taking it may have removed a tab to the left.
            if let Some(at) = self.tabs.iter().position(|t| t.id == waiting) {
                self.current = at;
            }
            if let Some(doc) = doc {
                self.place(doc, window, cx);
            }
            return;
        }
        self.tabs[tab].focused = pane;
        self.show(tab, window, cx);
    }

    pub(super) fn open_path(
        &mut self,
        path: PathBuf,
        link: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let source = link.unwrap_or_else(|| path.to_string_lossy().into_owned());
        if let Some((tab, pane)) = self.find(|doc| doc.source == source) {
            self.go_to(tab, pane, window, cx);
            return;
        }
        let (fonts, faces) = (self.fonts.clone(), self.face_count);
        let reader = cx.new(|cx| Reader::new(fonts, faces, window, cx));
        let id = self.next_id;
        self.next_id += 1;
        let events = cx.subscribe_in(
            &reader,
            window,
            move |space: &mut Self, _, event: &ReaderEvent, window, cx| match event {
                ReaderEvent::Opened => space.opened(id, cx),
                ReaderEvent::Failed(message) => {
                    if let Some((tab, pane)) = space.find(|doc| doc.id == id) {
                        space.close_pane(tab, pane, window, cx);
                    }
                    space.error = Some(message.clone());
                }
            },
        );
        // Hiding its bars hides the window's too.
        let changes = cx.observe(&reader, |_, _, cx| cx.notify());
        let name = file_name(&path);
        reader.update(cx, |reader, cx| reader.load(path, window, cx));
        let doc = Doc {
            id,
            reader,
            source,
            name,
            _events: [events, changes],
        };
        self.place(doc, window, cx);
    }

    fn opened(&mut self, id: u64, cx: &mut Context<Self>) {
        let source = self.find(|doc| doc.id == id).and_then(|(tab, pane)| {
            self.tabs[tab].panes[pane]
                .as_ref()
                .map(|doc| doc.source.clone())
        });
        if let Some(source) = source {
            library::remember(&mut self.recent, source);
            library::save_recent(&self.recent);
            cx.notify();
        }
    }

    /// Removes a pane and returns its document. A tab left with no document
    /// goes too.
    fn take(&mut self, tab: usize, pane: usize) -> Option<Doc> {
        let t = self.tabs.get_mut(tab)?;
        if pane >= t.panes.len() {
            return None;
        }
        let doc = t.panes.remove(pane);
        if t.focused > pane || t.focused >= t.panes.len() {
            t.focused = t.focused.saturating_sub(1);
        }
        if t.panes.iter().all(Option::is_none) {
            self.remove_tab(tab);
        }
        doc
    }

    fn remove_tab(&mut self, tab: usize) {
        self.tabs.remove(tab);
        if self.current > tab || self.current >= self.tabs.len() {
            self.current = self.current.saturating_sub(1);
        }
        if self.tabs.is_empty() {
            self.home = true;
        }
    }

    fn close_pane(&mut self, tab: usize, pane: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(doc) = self.take(tab, pane) {
            doc.reader
                .update(cx, |reader, cx| reader.release(window, cx));
        }
        self.focus_active(window, cx);
        cx.notify();
    }

    fn close_tab(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        for doc in self.tabs[tab].panes.iter().flatten() {
            doc.reader
                .update(cx, |reader, cx| reader.release(window, cx));
        }
        self.remove_tab(tab);
        self.focus_active(window, cx);
        cx.notify();
    }

    /// The path or link of every open document.
    pub(super) fn open_sources(&self) -> Vec<String> {
        self.tabs
            .iter()
            .flat_map(|tab| tab.panes.iter().flatten())
            .map(|doc| doc.source.clone())
            .collect()
    }

    /// How many panes the window is wide enough for.
    fn room_for(window: &Window) -> usize {
        ((content_width(window) / PANE_WIDTH) as usize).clamp(1, MOST_PANES)
    }

    /// The current tab's panes on screen: all of them, or a run around the one
    /// in use when the window has become too narrow.
    fn shown(&self, window: &Window) -> std::ops::Range<usize> {
        let Some(tab) = self.tab() else { return 0..0 };
        let count = Self::room_for(window).min(tab.panes.len());
        let first = tab.focused.saturating_sub(count - 1);
        first..first + count
    }

    fn can_split(&self, window: &Window) -> bool {
        !self.home
            && self
                .tab()
                .is_some_and(|tab| tab.panes.len() < Self::room_for(window))
    }

    fn split(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_split(window) {
            return;
        }
        let tab = &mut self.tabs[self.current];
        tab.focused += 1;
        tab.panes.insert(tab.focused, None);
        self.reveal(window, cx);
    }

    fn cycle_tabs(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.tabs.len();
        if count == 0 {
            return;
        }
        let next = if self.home {
            self.current
        } else if back {
            (self.current + count - 1) % count
        } else {
            (self.current + 1) % count
        };
        self.show(next, window, cx);
    }

    pub(super) fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = false;
        let folder = dialog::starting_directory(
            self.current_doc()
                .filter(|doc| !library::is_link(&doc.source))
                .map(|doc| Path::new(&doc.source)),
        );
        cx.spawn_in(window, async move |space, cx| {
            let paths = dialog::pick_reader_files(folder).await;
            let _ = space.update_in(cx, |space, window, cx| {
                for path in paths {
                    space.open_path(path, None, window, cx);
                }
            });
        })
        .detach();
    }

    pub(super) fn open_typed_url(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let url = self.url.read(cx).value().trim().to_owned();
        if !url.is_empty() {
            self.open_url(url, window, cx);
        }
    }

    /// Downloads a direct link to a document, then opens it.
    fn open_url(&mut self, url: String, window: &mut Window, cx: &mut Context<Self>) {
        self.request += 1;
        self.fetching = true;
        self.error = None;
        let request = self.request;
        let link = url.clone();
        let fetched = cx
            .background_executor()
            .spawn(async move { library::download(&link) });
        cx.spawn_in(window, async move |space, cx| {
            let result = fetched.await;
            let _ = space.update_in(cx, |space, window, cx| {
                if request != space.request {
                    return;
                }
                space.fetching = false;
                match result {
                    Ok(path) => {
                        space
                            .url
                            .update(cx, |input, cx| input.set_value("", window, cx));
                        space.open_path(path, Some(url), window, cx);
                    }
                    Err(error) => space.error = Some(format!("{error:#}").into()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn open_recent(
        &mut self,
        entry: Recent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.menu = false;
        if let Some((tab, pane)) = self.find(|doc| doc.source == entry.source) {
            self.go_to(tab, pane, window, cx);
        } else if entry.is_link() {
            self.open_url(entry.source, window, cx);
        } else if Path::new(&entry.source).is_file() {
            self.open_path(entry.source.into(), None, window, cx);
        } else {
            self.recent.retain(|old| old.source != entry.source);
            library::save_recent(&self.recent);
            self.error = Some(format!("{} is no longer there.", entry.name()).into());
            cx.notify();
        }
    }

    pub(super) fn clear_recent(&mut self, cx: &mut Context<Self>) {
        self.recent.clear();
        library::save_recent(&self.recent);
        self.menu = false;
        cx.notify();
    }

    fn go_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(reader) = self.active().map(|doc| doc.reader.clone()) {
            reader.update(cx, |reader, cx| {
                if reader.presenting {
                    reader.toggle_presentation(window, cx);
                }
                reader.footer_menu = None;
            });
        }
        self.home = true;
        self.menu = false;
        self.tab_list = false;
        self.url_box = false;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub(super) fn back_to_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.home = false;
        self.error = None;
        self.focus_active(window, cx);
        cx.notify();
    }

    /// Asks for a link: in the field on Home, or in a box over the document.
    pub(super) fn ask_url(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = false;
        self.url_box = !self.home;
        self.error = None;
        let input = self.url.clone();
        window.on_next_frame(move |window, cx| {
            window.focus(&input.read(cx).focus_handle(cx), cx);
        });
        cx.notify();
    }

    /// Switches the language, including the text already in the fields.
    pub(super) fn speak(&mut self, code: &str, window: &mut Window, cx: &mut Context<Self>) {
        language::choose(code);
        self.url.update(cx, |url, cx| {
            url.set_placeholder(say(M::ReaderPasteLink), window, cx);
        });
        let docs = self.tabs.iter().flat_map(|tab| tab.panes.iter().flatten());
        for doc in docs {
            doc.reader.update(cx, |reader, cx| reader.speak(window, cx));
        }
        self.menu = false;
        self.languages = false;
        self.home_languages = false;
        cx.refresh_windows();
    }

    fn keys(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if key.modifiers.control || key.modifiers.platform {
            match key.key.as_str() {
                "o" => self.open(window, cx),
                "l" => self.ask_url(window, cx),
                "t" => self.go_home(window, cx),
                "w" => {
                    // A split tab loses its pane first, then the tab itself.
                    let split = self.tab().map(|tab| (tab.id, tab.focused, tab.panes.len()));
                    if let Some((id, pane, panes)) = split.filter(|_| !self.home) {
                        if panes > 1 {
                            self.close_pane(self.current, pane, window, cx);
                        } else {
                            self.close_tab(id, window, cx);
                        }
                    }
                }
                "tab" => self.cycle_tabs(key.modifiers.shift, window, cx),
                "\\" => self.split(window, cx),
                _ => return,
            }
        } else if key.key == "escape" && window.is_fullscreen() {
            window.toggle_fullscreen();
        } else if key.key == "escape" && self.home && self.current_doc().is_some() {
            self.back_to_document(window, cx);
        } else {
            return;
        }
        cx.stop_propagation();
    }

    /// The tabs in the bar: as many as keep a readable name, always with the
    /// current one among them.
    fn tabs_in_bar(&mut self, window: &Window) -> std::ops::Range<usize> {
        let count = self.tabs.len();
        let strip = match self.strip.get() {
            width if width > 0.0 => width,
            _ => content_width(window) - 300.0,
        };
        let fitting = |room: f32| (((room - PLUS_WIDTH) / (TAB_MIN + 4.0)) as usize).max(1);
        let mut fit = fitting(strip);
        if count > fit {
            fit = fitting(strip - LIST_WIDTH);
        }
        let fit = fit.min(count);
        self.first_tab = self
            .first_tab
            .min(self.current)
            .max((self.current + 1).saturating_sub(fit))
            .min(count - fit);
        self.first_tab..self.first_tab + fit
    }

    fn tab_strip(&mut self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let in_bar = self.tabs_in_bar(window);
        let hidden = self.tabs.len() - in_bar.len();
        self.bar_count = in_bar.len();
        let strip = self.strip.clone();
        let palette = ChromeTheme::palette(cx);
        let tabs = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(index, _)| in_bar.contains(index))
            .map(|(index, tab)| {
                let id = tab.id;
                let current = !self.home && index == self.current;
                let others = tab.panes.len() - 1;
                let name = tab
                    .leading_doc()
                    .map(|doc| doc.name.clone())
                    .unwrap_or_default();
                div()
                    .id(("tab", id as usize))
                    .flex()
                    .items_center()
                    .gap_1()
                    .h(px(22.0))
                    .w(px(170.0))
                    .min_w(px(36.0))
                    .flex_shrink(1.0)
                    .pl_2()
                    .pr_1()
                    .rounded(px(theme::READER_RADIUS))
                    .border_1()
                    .border_color(if current {
                        palette.border.hsla()
                    } else {
                        palette.card.hsla()
                    })
                    .text_xs()
                    .text_color(if current {
                        palette.foreground.hsla()
                    } else {
                        palette.muted_foreground.hsla()
                    })
                    .cursor_pointer()
                    .when_current(current, palette.background.hsla())
                    // A press on a tab must not start dragging the window.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_mouse_down(
                        MouseButton::Middle,
                        cx.listener(move |space, _, window, cx| space.close_tab(id, window, cx)),
                    )
                    .on_click(
                        cx.listener(move |space, _, window, cx| space.show(index, window, cx)),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(name))
                    // How many more documents sit beside it.
                    .children((others > 0).then(|| div().flex_none().child(format!("+{others}"))))
                    .child(
                        div()
                            .id(("tab-close", id as usize))
                            .flex_none()
                            .p(px(3.0))
                            .rounded(px(theme::READER_RADIUS - 1.0))
                            .hover(move |style| style.bg(palette.accent.hsla()))
                            .child(Icon::Close.element(9.0, palette.muted_foreground.hsla()))
                            .on_click(cx.listener(move |space, _, window, cx| {
                                cx.stop_propagation();
                                space.close_tab(id, window, cx);
                            })),
                    )
            });
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            // The next frame lays the tabs out for the width just measured.
            .child(
                canvas(
                    move |bounds, window, _| {
                        let width = f32::from(bounds.size.width);
                        if (strip.replace(width) - width).abs() > 0.5 {
                            window.request_animation_frame();
                        }
                    },
                    |_, (), _, _| (),
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .flex()
            .items_center()
            .gap_1()
            // Only the tabs shrink; the plus beside them always shows.
            .child(
                div()
                    .min_w_0()
                    .flex_shrink(1.0)
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .gap_1()
                    .children(tabs),
            )
            .children((hidden > 0).then(|| {
                Button::new("more-tabs")
                    .ghost()
                    .h(px(22.0))
                    .px_1()
                    .flex_none()
                    .tooltip(say(M::ReaderMoreTabs))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_xs()
                            .child(Icon::ChevronDown.element(12.0, palette.foreground.hsla()))
                            .child(hidden.to_string()),
                    )
                    .on_click(cx.listener(|space, _, _, cx| {
                        space.tab_list = !space.tab_list;
                        space.menu = false;
                        cx.notify();
                    }))
            }))
            .children((!self.tabs.is_empty()).then(|| {
                Button::new("new-tab")
                    .ghost()
                    .size(px(22.0))
                    .p_0()
                    .flex_none()
                    .tooltip(say(M::ReaderHomeTip))
                    .child(Icon::Plus.element(12.0, palette.foreground.hsla()))
                    .on_click(cx.listener(|space, _, window, cx| space.go_home(window, cx)))
            }))
    }

    fn title_bar(&mut self, window: &Window, cx: &mut Context<Self>) -> TitleBar {
        let palette = ChromeTheme::palette(cx);
        let dark = ChromeTheme::global(cx).dark;
        let maximized = window.is_maximized();
        let full = !self.can_split(window);
        let control = |id, icon: Icon, label| {
            Button::new(id)
                .ghost()
                .size(px(24.0))
                .p_0()
                .tooltip(label)
                .child(icon.element(12.0, palette.foreground.hsla()))
        };
        let word = |id, label: SharedString, on: bool| {
            let button = Button::new(id).label(label).h(px(22.0)).px_2().text_sm();
            if on {
                button.secondary()
            } else {
                button.ghost()
            }
        };
        let left = div()
            .flex_none()
            .flex()
            .items_center()
            .gap_1()
            .child(img(bluefox_mark(dark)).size(px(16.0)).mr_1())
            .child(
                word("home", say(M::ReaderHome), self.home)
                    .on_click(cx.listener(|space, _, window, cx| space.go_home(window, cx))),
            )
            .child(
                word("file", say(M::CommonFile), self.menu).on_click(cx.listener(
                    |space, _, _, cx| {
                        space.menu = !space.menu;
                        space.tab_list = false;
                        cx.notify();
                    },
                )),
            );
        let right = div()
            .flex_none()
            .flex()
            .items_center()
            .gap_1()
            .children((!self.tabs.is_empty() && !self.home).then(|| {
                control(
                    "split",
                    Icon::Columns,
                    if full {
                        say(M::ReaderNoRoom)
                    } else {
                        say(M::ReaderSplit)
                    },
                )
                .disabled(full)
                .on_click(cx.listener(|space, _, window, cx| space.split(window, cx)))
            }))
            .child(
                control(
                    "theme",
                    if dark { Icon::Sun } else { Icon::Moon },
                    if dark {
                        say(M::ReaderLightMode)
                    } else {
                        say(M::ReaderDarkMode)
                    },
                )
                .on_click(cx.listener(move |_, _, window, cx| {
                    let mode = if dark {
                        ThemeMode::Light
                    } else {
                        ThemeMode::Dark
                    };
                    theme::apply_reader(mode, window.appearance(), cx);
                    cx.refresh_windows();
                })),
            );
        #[cfg(not(target_os = "macos"))]
        let right = right
            .child(div().h(px(12.0)).w(px(1.0)).bg(palette.border.hsla()))
            .child(
                control("minimize", Icon::Minus, say(M::ReaderMinimize))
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
                    if maximized {
                        say(M::AppCompareRestore)
                    } else {
                        say(M::ReaderMaximize)
                    },
                )
                .on_click(|_, window, _| window.zoom_window()),
            )
            .child(
                control("close", Icon::Close, say(M::CommonClose)).on_click(|_, _, cx| cx.quit()),
            );

        let bar = TitleBar::new()
            .window_controls(false)
            .h(px(BAR_HEIGHT))
            .bg(palette.card.hsla())
            .border_color(palette.border.hsla());
        #[cfg(not(target_os = "macos"))]
        let bar = bar.pl_0();

        bar.child(
            div()
                // Pinned to the bar's edges, so its contents never make it
                // wider: tabs shrink and the window buttons stay on screen.
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .right_0()
                .overflow_hidden()
                .flex()
                .items_center()
                .px_2()
                .gap_2()
                .child(left)
                .child(self.tab_strip(window, cx))
                .child(right),
        )
    }

    /// The tabs that do not fit, each opened or closed from here.
    fn tab_list(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let in_bar = self.first_tab..self.first_tab + self.bar_count;
        if !self.tab_list || in_bar.len() >= self.tabs.len() {
            return None;
        }
        let palette = ChromeTheme::palette(cx);
        let rows = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(index, _)| !in_bar.contains(index))
            .map(|(index, tab)| {
                let id = tab.id;
                let mut name = tab
                    .leading_doc()
                    .map(|doc| doc.name.clone())
                    .unwrap_or_default();
                if tab.panes.len() > 1 {
                    name = format!("{name}  +{}", tab.panes.len() - 1);
                }
                div()
                    .id(("listed-tab", id as usize))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded(px(theme::READER_RADIUS - 1.0))
                    .text_sm()
                    .cursor_pointer()
                    .hover(move |style| style.bg(palette.accent.hsla()))
                    .on_click(
                        cx.listener(move |space, _, window, cx| space.show(index, window, cx)),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(name))
                    .child(
                        div()
                            .id(("listed-close", id as usize))
                            .flex_none()
                            .p(px(3.0))
                            .child(Icon::Close.element(9.0, palette.muted_foreground.hsla()))
                            .on_click(cx.listener(move |space, _, window, cx| {
                                cx.stop_propagation();
                                space.close_tab(id, window, cx);
                            })),
                    )
            });
        let panel = div()
            .absolute()
            .top(px(BAR_HEIGHT + 2.0))
            .right(px(140.0))
            .w(px(260.0))
            .occlude()
            .rounded(px(theme::READER_RADIUS))
            .border_1()
            .border_color(palette.border.hsla())
            .bg(palette.popover.hsla())
            .shadow_lg()
            .child(
                div()
                    .id("tab-list")
                    .max_h(px(360.0))
                    .overflow_y_scroll()
                    .p_1()
                    .flex()
                    .flex_col()
                    .children(rows),
            );
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .child(
                    div()
                        .id("tab-list-backdrop")
                        .absolute()
                        .top(px(BAR_HEIGHT))
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .occlude()
                        .on_click(cx.listener(|space, _, _, cx| {
                            space.tab_list = false;
                            cx.notify();
                        })),
                )
                .child(panel),
        )
    }

    fn panes(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = ChromeTheme::palette(cx);
        let Some(tab) = self.tab() else {
            return div().into_any_element();
        };
        let at = self.current;
        let shown = self.shown(window);
        let split = tab.panes.len() > 1;
        let width = content_width(window) / shown.len().max(1) as f32;
        let mut row = div().size_full().flex();
        for pane in shown.clone() {
            let doc = tab.panes[pane].as_ref();
            if let Some(doc) = doc {
                doc.reader.update(cx, |reader, cx| {
                    reader.solo = !split;
                    reader.fit_to(width, cx);
                });
            }
            let header = split.then(|| {
                let current = pane == tab.focused;
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(24.0))
                    .pl_2()
                    .pr_1()
                    .border_t_2()
                    .border_color(if current {
                        palette.primary.hsla()
                    } else {
                        palette.border.hsla()
                    })
                    .bg(palette.card.hsla())
                    .text_xs()
                    .text_color(if current {
                        palette.foreground.hsla()
                    } else {
                        palette.muted_foreground.hsla()
                    })
                    .child(div().flex_1().min_w_0().truncate().child(
                        doc.map_or_else(|| say(M::ReaderNewPane).to_string(), |d| d.name.clone()),
                    ))
                    .child(
                        Button::new(("close-pane", pane))
                            .ghost()
                            .size(px(18.0))
                            .p_0()
                            .tooltip(say(M::ReaderClosePane))
                            .child(Icon::Close.element(9.0, palette.muted_foreground.hsla()))
                            .on_click(cx.listener(move |space, _, window, cx| {
                                cx.stop_propagation();
                                space.close_pane(at, pane, window, cx);
                            })),
                    )
            });
            let body = match doc {
                Some(doc) => div()
                    .flex_1()
                    .min_h_0()
                    .child(doc.reader.clone())
                    .into_any_element(),
                None => self.pane_home(pane, cx),
            };
            row = row.child(
                div()
                    .id(("pane", pane))
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .border_color(palette.border.hsla())
                    .map_if(pane > shown.start, |pane| pane.border_l_1())
                    // The pane pressed is the one in use.
                    .capture_any_mouse_down(cx.listener(move |space, _, _, cx| {
                        if let Some(tab) = space.tabs.get_mut(at)
                            && pane < tab.panes.len()
                            && tab.focused != pane
                        {
                            tab.focused = pane;
                            cx.notify();
                        }
                    }))
                    .children(header)
                    .child(body),
            );
        }
        row.into_any_element()
    }

    /// Home inside an empty pane: what to show beside the others.
    fn pane_home(&self, pane: usize, cx: &mut Context<Self>) -> AnyElement {
        let palette = ChromeTheme::palette(cx);
        let muted = palette.muted_foreground.hsla();
        let heading = |text: SharedString| div().pt_2().text_xs().text_color(muted).child(text);
        let row = move |id: (&'static str, usize), name: String| {
            div()
                .id(id)
                .px_2()
                .py_1()
                .rounded(px(theme::READER_RADIUS))
                .border_1()
                .border_color(palette.border.hsla())
                .bg(palette.card.hsla())
                .text_sm()
                .truncate()
                .cursor_pointer()
                .hover(move |style| style.bg(palette.accent.hsla()))
                .child(name)
        };
        // Documents open in other tabs can move here.
        let open: Vec<(u64, String)> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != self.current)
            .flat_map(|(_, tab)| tab.panes.iter().flatten())
            .map(|doc| (doc.id, doc.name.clone()))
            .collect();
        let recent: Vec<Recent> = self
            .recent
            .iter()
            .filter(|entry| self.find(|doc| doc.source == entry.source).is_none())
            .take(6)
            .cloned()
            .collect();

        let mut list = div()
            .w_full()
            .max_w(px(300.0))
            .flex()
            .flex_col()
            .gap_1()
            .child(
                Button::new(("open-here", pane))
                    .label(say(M::AppRailOpenFile))
                    .primary()
                    .on_click(cx.listener(|space, _, window, cx| space.open(window, cx))),
            );
        if !open.is_empty() {
            list = list.child(heading(say(M::ReaderOpenTabs)));
        }
        for (index, (id, name)) in open.into_iter().enumerate() {
            list = list.child(row(("pane-open", index), name).on_click(cx.listener(
                move |space, _, window, cx| {
                    if let Some((tab, pane)) = space.find(|doc| doc.id == id) {
                        space.go_to(tab, pane, window, cx);
                    }
                },
            )));
        }
        if !recent.is_empty() {
            list = list.child(heading(say(M::AppQuickOpenGroupRecent)));
        }
        for (index, entry) in recent.into_iter().enumerate() {
            list = list.child(
                row(("pane-recent", index), entry.name()).on_click(cx.listener(
                    move |space, _, window, cx| space.open_recent(entry.clone(), window, cx),
                )),
            );
        }
        div()
            .id(("pane-home", pane))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .items_center()
            .px_3()
            .py_6()
            .child(list)
            .into_any_element()
    }
}

/// The window's width inside its border, which on Linux includes a shadow.
fn content_width(window: &Window) -> f32 {
    let inset = match window.window_decorations() {
        gpui::Decorations::Client { tiling }
            if !tiling.left && !tiling.right && !window.is_fullscreen() =>
        {
            window.client_inset().map_or(0.0, f32::from) * 2.0
        }
        _ => 0.0,
    };
    f32::from(window.viewport_size().width) - inset
}

/// Small conditional styles that read better in a chain.
trait StyleIf: Sized {
    fn map_if(self, on: bool, style: impl FnOnce(Self) -> Self) -> Self {
        if on { style(self) } else { self }
    }
}

impl<T> StyleIf for T {}

trait CurrentTab: gpui::Styled + Sized {
    fn when_current(self, current: bool, color: gpui::Hsla) -> Self {
        if current { self.bg(color) } else { self }
    }
}

impl<T: gpui::Styled> CurrentTab for T {}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = ChromeTheme::palette(cx);
        let active = self.active().filter(|_| !self.home);
        window.set_window_title(&active.map_or_else(
            || "Bluefox Reader".to_owned(),
            |doc| format!("{} · Bluefox Reader", doc.name),
        ));
        // A presentation takes the whole window, whatever the panes.
        let presenting = active
            .filter(|doc| doc.reader.read(cx).presenting)
            .map(|doc| doc.reader.clone());
        let hidden = !self.menu
            && !self.url_box
            && !self.tab_list
            && self.shown(window).len() == 1
            && active.is_some_and(|doc| doc.reader.read(cx).bars_hidden());

        let body = if self.home {
            div()
                .size_full()
                .child(self.home_screen(cx))
                .into_any_element()
        } else if let Some(reader) = presenting {
            let width = content_width(window);
            reader.update(cx, |reader, cx| {
                reader.solo = true;
                reader.fit_to(width, cx);
            });
            div().size_full().child(reader).into_any_element()
        } else {
            self.panes(window, cx)
        };

        div()
            .id("bluefox-window")
            .track_focus(&self.focus)
            // Menus and boxes lie over everything, so Esc closes them first.
            .capture_key_down(cx.listener(|space, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape"
                    && (space.menu || space.url_box || space.tab_list)
                {
                    space.menu = false;
                    space.tab_list = false;
                    space.url_box = false;
                    space.focus_active(window, cx);
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .on_key_down(cx.listener(Self::keys))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .on_drop(cx.listener(|space, files: &ExternalPaths, window, cx| {
                for path in files.paths() {
                    space.open_path(path.clone(), None, window, cx);
                }
            }))
            .bg(palette.background.hsla())
            .text_color(palette.foreground.hsla())
            .children((!hidden).then(|| self.title_bar(window, cx)))
            .children(
                self.error
                    .clone()
                    .filter(|_| !self.home && !self.url_box)
                    .map(|error| {
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_4()
                            .py_1()
                            .text_sm()
                            .text_color(palette.destructive.hsla())
                            .child(div().flex_1().min_w_0().child(error))
                            .child(
                                Button::new("dismiss-error")
                                    .label(say(M::CommonClose))
                                    .ghost()
                                    .on_click(cx.listener(|space, _, _, cx| {
                                        space.error = None;
                                        cx.notify();
                                    })),
                            )
                    }),
            )
            .child(div().flex_1().min_h_0().overflow_hidden().child(body))
            .children(self.file_menu(cx))
            .children(self.tab_list(cx))
            .children(self.update_notice(cx))
            .children(self.url_dialog(cx))
    }
}
