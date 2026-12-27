//! The update check at the foot of Home.

use gpui::{Context, Div, IntoElement as _, ParentElement as _, Styled as _, div};
use gpui_component::button::{Button, ButtonVariants as _};

use super::workspace::Workspace;
use crate::i18n::{Arg, MessageKey as M};
use crate::language::{say, say_with};
use crate::theme::ChromeTheme;
use crate::updates::{self, Install};

/// Where a check or an update stands.
#[derive(Clone, Debug, Default)]
pub(super) enum Update {
    #[default]
    Idle,
    Checking,
    Current,
    Available(String),
    Downloading,
    Done,
    Failed(String),
}

impl Workspace {
    fn check_for_updates(&mut self, cx: &mut Context<Self>) {
        self.update = Update::Checking;
        let checked = cx.background_executor().spawn(async { updates::check() });
        cx.spawn(async move |space, cx| {
            let result = checked.await;
            let _ = space.update(cx, |space, cx| {
                space.update = match result {
                    Ok(Some(version)) => Update::Available(version),
                    Ok(None) => Update::Current,
                    Err(error) => Update::Failed(format!("{error:#}")),
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn install_update(&mut self, version: String, cx: &mut Context<Self>) {
        let install = Install::detect();
        let Install::AppImage(program) = install else {
            // The browser downloads the package; its user installs it.
            cx.open_url(&install.link(&version));
            return;
        };
        self.update = Update::Downloading;
        let installed = cx
            .background_executor()
            .spawn(async move { updates::update_appimage(&program, &version) });
        cx.spawn(async move |space, cx| {
            let result = installed.await;
            let _ = space.update(cx, |space, cx| {
                space.update = match result {
                    Ok(()) => Update::Done,
                    Err(error) => Update::Failed(format!("{error:#}")),
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The button, and what the last check found.
    pub(super) fn home_update(&self, cx: &mut Context<Self>) -> Div {
        let palette = ChromeTheme::palette(cx);
        let busy = matches!(self.update, Update::Checking | Update::Downloading);
        let line = |text: gpui::SharedString| {
            div()
                .text_xs()
                .text_color(palette.muted_foreground.hsla())
                .child(text)
        };
        let column = div().flex().flex_col().items_center().gap_1();
        let column = column.child(if busy {
            line(say(if matches!(self.update, Update::Checking) {
                M::ReaderCheckingUpdates
            } else {
                M::ReaderDownloadingUpdate
            }))
            .into_any_element()
        } else {
            let label = format!(
                "{} ({})",
                say(M::ReaderCheckUpdates),
                env!("CARGO_PKG_VERSION")
            );
            Button::new("home-update")
                .label(label)
                .ghost()
                .on_click(cx.listener(|space, _, _, cx| space.check_for_updates(cx)))
                .into_any_element()
        });
        match &self.update {
            Update::Current => column.child(line(say(M::ReaderUpToDate))),
            Update::Done => column.child(line(say(M::ReaderUpdated))),
            Update::Failed(error) => column.child(line(say_with(
                M::ReaderUpdateFailed,
                &[("error", Arg::Str(error))],
            ))),
            Update::Available(version) => {
                let install = Install::detect();
                let appimage = matches!(install, Install::AppImage(_));
                let next = version.clone();
                column
                    .child(line(say_with(
                        M::ReaderUpdateAvailable,
                        &[("version", Arg::Str(version))],
                    )))
                    .child(
                        Button::new("home-update-install")
                            .label(say(if appimage {
                                M::ReaderUpdateNow
                            } else {
                                M::ReaderDownloadUpdate
                            }))
                            .primary()
                            .on_click(cx.listener(move |space, _, _, cx| {
                                space.install_update(next.clone(), cx);
                            })),
                    )
                    .children(install.command().map(|command| {
                        line(say_with(
                            M::ReaderInstallWith,
                            &[("command", Arg::Str(command))],
                        ))
                    }))
            }
            Update::Idle | Update::Checking | Update::Downloading => column,
        }
    }
}
