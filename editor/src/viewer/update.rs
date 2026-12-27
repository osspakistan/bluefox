//! The update check at the foot of Home.

use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use gpui::{
    Context, Div, InteractiveElement as _, ParentElement as _, Styled as _, div, px, relative,
};
use gpui_component::button::{Button, ButtonVariants as _};

use super::workspace::Workspace;
use crate::i18n::{Arg, MessageKey as M};
use crate::language::{say, say_with};
use crate::library;
use crate::theme::ChromeTheme;
use crate::updates::{self, Install, Release};

/// Where a check or an update stands.
#[derive(Clone, Debug, Default)]
pub(super) enum Update {
    #[default]
    Idle,
    Checking,
    Current,
    Available(Release),
    Downloading {
        release: Release,
        done: Arc<AtomicU64>,
        stop: Arc<AtomicBool>,
    },
    /// The new version is in place.
    Done(String),
    Failed(String),
}

/// The bar at the foot of the window.
#[derive(Clone, Debug)]
pub(super) enum Notice {
    /// This is the first run of a new version.
    Updated(String),
    /// A new version is in place and waits for a restart.
    Ready(String),
    /// A package can be downloaded.
    Found(Release),
}

/// Bytes as megabytes, as download sizes are usually written.
fn megabytes(bytes: u64) -> u64 {
    bytes.div_ceil(1024 * 1024)
}

impl Workspace {
    /// As the reader starts: says what is new after an update, and otherwise
    /// looks for one, unless that is turned off.
    pub(super) fn start_updates(&mut self, cx: &mut Context<Self>) {
        self.notice = updates::just_updated().map(Notice::Updated);
        if !updates::automatic() {
            return;
        }
        let checked = cx
            .background_executor()
            .spawn(async { updates::check(&Install::detect()) });
        cx.spawn(async move |space, cx| {
            // Being offline is not worth a message at start.
            let Ok(Some(release)) = checked.await else {
                return;
            };
            let _ = space.update(cx, |space, cx| {
                if !matches!(space.update, Update::Idle) {
                    return;
                }
                if matches!(Install::detect(), Install::AppImage(_)) {
                    space.install_update(release, cx);
                } else {
                    space.notice = Some(Notice::Found(release.clone()));
                    space.update = Update::Available(release);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// What is new, ready or found, until it is closed.
    pub(super) fn update_notice(&self, cx: &mut Context<Self>) -> Option<Div> {
        let palette = ChromeTheme::palette(cx);
        let notice = self.notice.clone()?;
        let (text, action) = match &notice {
            Notice::Updated(version) => (
                say_with(M::ReaderUpdatedTo, &[("version", Arg::Str(version))]),
                say(M::ReaderWhatsNew),
            ),
            Notice::Ready(version) => (
                say_with(M::ReaderUpdatedTo, &[("version", Arg::Str(version))]),
                say(M::ReaderRestart),
            ),
            Notice::Found(release) => (
                say_with(
                    M::ReaderUpdateAvailable,
                    &[("version", Arg::Str(&release.version))],
                ),
                say(M::ReaderDownloadUpdate),
            ),
        };
        let bar = div()
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .py_2()
            .rounded_md()
            .border_1()
            .border_color(palette.border.hsla())
            .bg(palette.background.hsla())
            .shadow_lg()
            .occlude()
            .text_sm()
            .text_color(palette.foreground.hsla())
            .child(text)
            .child(
                Button::new("notice-action")
                    .label(action)
                    .primary()
                    .on_click(cx.listener(move |space, _, _, cx| {
                        match &notice {
                            Notice::Updated(version) => {
                                cx.open_url(&updates::notes_link(version));
                                space.notice = None;
                            }
                            Notice::Ready(_) => space.restart(cx),
                            Notice::Found(release) => {
                                cx.open_url(&Install::detect().link(&release.version));
                                space.notice = None;
                            }
                        }
                        cx.notify();
                    })),
            )
            .child(
                Button::new("notice-close")
                    .label("×")
                    .ghost()
                    .on_click(cx.listener(|space, _, _, cx| {
                        space.notice = None;
                        cx.notify();
                    })),
            );
        Some(
            div()
                .absolute()
                .bottom(px(48.0))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(bar),
        )
    }

    fn check_for_updates(&mut self, cx: &mut Context<Self>) {
        self.update = Update::Checking;
        let checked = cx
            .background_executor()
            .spawn(async { updates::check(&Install::detect()) });
        cx.spawn(async move |space, cx| {
            let result = checked.await;
            let _ = space.update(cx, |space, cx| {
                space.update = match result {
                    Ok(Some(release)) => Update::Available(release),
                    Ok(None) => Update::Current,
                    Err(error) => Update::Failed(format!("{error:#}")),
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn install_update(&mut self, release: Release, cx: &mut Context<Self>) {
        let install = Install::detect();
        let Install::AppImage(program) = install else {
            // The browser downloads the package; its user installs it.
            cx.open_url(&install.link(&release.version));
            return;
        };
        let done = Arc::new(AtomicU64::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let version = release.version.clone();
        self.update = Update::Downloading {
            release,
            done: done.clone(),
            stop: stop.clone(),
        };
        let ours = stop.clone();
        let installed = cx.background_executor().spawn({
            let version = version.clone();
            async move { updates::update_appimage(&program, &version, &done, &stop) }
        });
        cx.spawn(async move |space, cx| {
            let result = installed.await;
            let _ = space.update(cx, |space, cx| {
                // A cancelled download may end after another has begun.
                let current = matches!(&space.update, Update::Downloading { stop, .. } if Arc::ptr_eq(stop, &ours));
                if current {
                    if matches!(result, Ok(true)) {
                        space.notice = Some(Notice::Ready(version.clone()));
                    }
                    space.update = match result {
                        Ok(true) => Update::Done(version),
                        Ok(false) => Update::Idle,
                        Err(error) => Update::Failed(format!("{error:#}")),
                    };
                    cx.notify();
                }
            });
        })
        .detach();
        // Draws the progress while there is a download.
        cx.spawn(async move |space, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                let going = space.update(cx, |space, cx| {
                    cx.notify();
                    matches!(space.update, Update::Downloading { .. })
                });
                if !going.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    fn cancel_update(&mut self, cx: &mut Context<Self>) {
        if let Update::Downloading { release, stop, .. } = &self.update {
            stop.store(true, Ordering::Relaxed);
            self.update = Update::Available(release.clone());
            cx.notify();
        }
    }

    /// Starts the new `AppImage` with the files that are open, and leaves.
    fn restart(&mut self, cx: &mut Context<Self>) {
        let Install::AppImage(program) = Install::detect() else {
            return;
        };
        let open = self.open_sources();
        let files = open.iter().filter(|source| !library::is_link(source));
        match Command::new(program).args(files).spawn() {
            Ok(_) => cx.quit(),
            Err(error) => {
                self.update = Update::Failed(error.to_string());
                cx.notify();
            }
        }
    }

    /// The button, and what the last check found.
    pub(super) fn home_update(&self, cx: &mut Context<Self>) -> Div {
        let palette = ChromeTheme::palette(cx);
        let line = |text: gpui::SharedString| {
            div()
                .text_xs()
                .text_color(palette.muted_foreground.hsla())
                .child(text)
        };
        let column = div().flex().flex_col().items_center().gap_1();
        let check = || {
            let label = format!(
                "{} ({})",
                say(M::ReaderCheckUpdates),
                env!("CARGO_PKG_VERSION")
            );
            Button::new("home-update")
                .label(label)
                .ghost()
                .on_click(cx.listener(|space, _, _, cx| space.check_for_updates(cx)))
        };
        let automatic = updates::automatic();
        let column = column.child(
            Button::new("home-auto-update")
                .label(say(if automatic {
                    M::ReaderAutoUpdatesOn
                } else {
                    M::ReaderAutoUpdatesOff
                }))
                .ghost()
                .on_click(cx.listener(move |_, _, _, cx| {
                    updates::set_automatic(!automatic);
                    cx.notify();
                })),
        );
        match &self.update {
            Update::Idle => column.child(check()),
            Update::Checking => column.child(line(say(M::ReaderCheckingUpdates))),
            Update::Current => column.child(check()).child(line(say(M::ReaderUpToDate))),
            Update::Failed(error) => column.child(check()).child(line(say_with(
                M::ReaderUpdateFailed,
                &[("error", Arg::Str(error))],
            ))),
            Update::Done(version) => column
                .child(line(say_with(
                    M::ReaderUpdatedTo,
                    &[("version", Arg::Str(version))],
                )))
                .child(
                    Button::new("home-restart")
                        .label(say(M::ReaderRestart))
                        .primary()
                        .on_click(cx.listener(|space, _, _, cx| space.restart(cx))),
                ),
            Update::Downloading { release, done, .. } => {
                let done = done.load(Ordering::Relaxed);
                let part = if release.size == 0 {
                    0.0
                } else {
                    (done as f32 / release.size as f32).min(1.0)
                };
                let amount = if release.size == 0 {
                    format!("{} MB", megabytes(done))
                } else {
                    format!(
                        "{:.0}%  ·  {} / {} MB",
                        (part * 100.0).floor(),
                        megabytes(done).min(megabytes(release.size)),
                        megabytes(release.size)
                    )
                };
                column
                    .child(line(say(M::ReaderDownloadingUpdate)))
                    .child(
                        div()
                            .w(px(260.0))
                            .h(px(6.0))
                            .rounded_full()
                            .bg(palette.border.hsla())
                            .child(
                                div()
                                    .h_full()
                                    .rounded_full()
                                    .w(relative(part))
                                    .bg(palette.primary.hsla()),
                            ),
                    )
                    .child(line(amount.into()))
                    .child(
                        Button::new("home-update-cancel")
                            .label(say(M::CommonCancel))
                            .ghost()
                            .on_click(cx.listener(|space, _, _, cx| space.cancel_update(cx))),
                    )
            }
            Update::Available(release) => {
                let install = Install::detect();
                let appimage = matches!(install, Install::AppImage(_));
                let next = release.clone();
                let mut found = say_with(
                    M::ReaderUpdateAvailable,
                    &[("version", Arg::Str(&release.version))],
                )
                .to_string();
                if release.size > 0 {
                    found = format!("{found}  ·  {} MB", megabytes(release.size));
                }
                let notes = (!release.notes.is_empty()).then(|| {
                    div()
                        .max_w(px(460.0))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .py_1()
                        .child(line(say(M::ReaderWhatsNew)))
                        .children(
                            release
                                .notes
                                .iter()
                                .map(|note| line(format!("•  {note}").into())),
                        )
                });
                column
                    .child(check())
                    .child(line(found.into()))
                    .children(notes)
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
        }
    }
}
