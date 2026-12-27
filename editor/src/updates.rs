//! Checking for a newer release, only when asked. An `AppImage` replaces itself;
//! an installed package is downloaded by the browser and installed by its user.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use anyhow::{Context as _, Result, bail};
use sha2::{Digest as _, Sha256};

use crate::host::desktop::http;

const LATEST: &str = "https://api.github.com/repos/osspakistan/bluefox/releases/latest";
const RELEASES: &str = "https://github.com/osspakistan/bluefox/releases";
const APPIMAGE: &str = "Bluefox-Reader-x86_64.AppImage";
const APPIMAGE_LIMIT: usize = 500 * 1024 * 1024;

/// A newer release, as it concerns this copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Release {
    pub(crate) version: String,
    /// The size of this copy's file in bytes, or 0 when the release does not say.
    pub(crate) size: u64,
    /// What changed, as the release notes list it.
    pub(crate) notes: Vec<String>,
}

fn state(name: &str) -> Option<PathBuf> {
    crate::library::user_folder("XDG_DATA_HOME", ".local/share").map(|folder| folder.join(name))
}

fn write_state(name: &str, value: &str) {
    let Some(file) = state(name) else { return };
    let saved = file
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&file, value));
    if let Err(error) = saved {
        eprintln!("Bluefox could not save its update settings: {error}");
    }
}

/// Whether the reader looks for updates as it starts. It does unless turned off.
pub(crate) fn automatic() -> bool {
    state("auto-update")
        .and_then(|file| std::fs::read_to_string(file).ok())
        .is_none_or(|saved| saved.trim() != "off")
}

pub(crate) fn set_automatic(on: bool) {
    write_state("auto-update", if on { "on" } else { "off" });
}

/// Whether a reader that last ran as `last` has since been updated. Versions
/// before 0.1.3 left no record, so an existing recent list stands for one.
fn was_updated(last: Option<&str>, used_before: bool, current: &str) -> bool {
    last.map_or(used_before, |last| newer(current, last.trim()))
}

/// The version now running, the first time it runs after an update.
pub(crate) fn just_updated() -> Option<String> {
    let current = env!("CARGO_PKG_VERSION");
    let last = state("version").and_then(|file| std::fs::read_to_string(file).ok());
    let used_before = state("recent.json").is_some_and(|file| file.is_file());
    if last.as_deref().map(str::trim) != Some(current) {
        write_state("version", current);
    }
    was_updated(last.as_deref(), used_before, current).then(|| current.to_owned())
}

/// The page that says what changed in `version`.
pub(crate) fn notes_link(version: &str) -> String {
    format!("{RELEASES}/tag/v{version}")
}

/// How this copy was installed, which decides how it is updated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Install {
    AppImage(PathBuf),
    Deb,
    Rpm,
    Arch,
    /// The `.tar.gz`, or a build from source.
    Other,
}

/// The `AppImage` file this reader runs from, if it does.
fn appimage() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

impl Install {
    pub(crate) fn detect() -> Self {
        if let Some(program) = appimage() {
            return Self::AppImage(program);
        }
        let packaged = std::env::current_exe()
            .is_ok_and(|program| program.starts_with("/opt/bluefox-reader/bin"));
        if !packaged {
            return Self::Other;
        }
        if Path::new("/var/lib/dpkg/info/bluefox-reader.list").exists() {
            return Self::Deb;
        }
        let pacman = std::fs::read_dir("/var/lib/pacman/local").is_ok_and(|entries| {
            entries.flatten().any(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("bluefox-reader-")
            })
        });
        if pacman { Self::Arch } else { Self::Rpm }
    }

    fn file(&self) -> &'static str {
        match self {
            Self::AppImage(_) => APPIMAGE,
            Self::Deb => "bluefox-reader.deb",
            Self::Rpm => "bluefox-reader.rpm",
            Self::Arch => "bluefox-reader.pkg.tar.zst",
            Self::Other => "bluefox-reader-linux-x86_64.tar.gz",
        }
    }

    /// The command that installs the downloaded file, run where it was saved.
    pub(crate) fn command(&self) -> Option<&'static str> {
        match self {
            Self::Deb => Some("sudo apt install ./bluefox-reader.deb"),
            Self::Rpm => Some("sudo dnf install ./bluefox-reader.rpm"),
            Self::Arch => Some("sudo pacman -U bluefox-reader.pkg.tar.zst"),
            Self::AppImage(_) | Self::Other => None,
        }
    }

    /// The link to this copy's file in the release `version`.
    pub(crate) fn link(&self, version: &str) -> String {
        format!("{RELEASES}/download/v{version}/{}", self.file())
    }
}

fn numbers(version: &str) -> Option<Vec<u64>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

fn newer(latest: &str, current: &str) -> bool {
    matches!((numbers(latest), numbers(current)), (Some(a), Some(b)) if a > b)
}

fn fetch(url: &str, limit: usize) -> Result<Vec<u8>> {
    http::download(url, limit, secure)
}

fn secure(hop: &str) -> Result<(), String> {
    if hop.starts_with("https://") {
        Ok(())
    } else {
        Err("The update link is not secure.".to_owned())
    }
}

/// The first few points of release notes, without their Markdown.
fn points(notes: &str) -> Vec<String> {
    notes
        .lines()
        .filter_map(|line| line.trim().strip_prefix("- "))
        .take(5)
        .map(|point| point.replace("**", "").replace('`', ""))
        .collect()
}

/// Reads the answer about the newest release.
fn release(body: &[u8], file: &str, current: &str) -> Result<Option<Release>> {
    let answer: serde_json::Value = serde_json::from_slice(body)?;
    let version = answer
        .get("tag_name")
        .and_then(serde_json::Value::as_str)
        .map(|tag| tag.trim_start_matches('v'))
        .filter(|version| numbers(version).is_some())
        .context("The release has no version")?;
    if !newer(version, current) {
        return Ok(None);
    }
    let size = answer
        .get("assets")
        .and_then(serde_json::Value::as_array)
        .and_then(|assets| {
            assets
                .iter()
                .find(|asset| asset.get("name").and_then(serde_json::Value::as_str) == Some(file))
        })
        .and_then(|asset| asset.get("size"))
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    let notes = answer
        .get("body")
        .and_then(serde_json::Value::as_str)
        .map(points)
        .unwrap_or_default();
    Ok(Some(Release {
        version: version.to_owned(),
        size,
        notes,
    }))
}

/// The newest release, if it is newer than this copy.
pub(crate) fn check(install: &Install) -> Result<Option<Release>> {
    let body = fetch(LATEST, 2 * 1024 * 1024)?;
    release(&body, install.file(), env!("CARGO_PKG_VERSION"))
}

/// Whether `bytes` are the file that the checksum list names `file`.
fn matches_sum(sums: &str, file: &str, bytes: &[u8]) -> bool {
    let digest: String = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    sums.lines().any(|line| {
        let mut parts = line.split_whitespace();
        parts.next() == Some(&digest) && parts.next() == Some(file)
    })
}

/// Puts `bytes` in place of `program` in one step, so a failure leaves the old
/// file as it was.
fn replace(program: &Path, bytes: &[u8]) -> Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    let mut name = program.file_name().context("No file name")?.to_owned();
    // Its own name, so that two readers updating at once do not share it.
    name.push(format!(".new-{}", std::process::id()));
    let next = program.with_file_name(name);
    let written = std::fs::write(&next, bytes)
        .and_then(|()| std::fs::set_permissions(&next, std::fs::Permissions::from_mode(0o755)))
        .and_then(|()| std::fs::rename(&next, program));
    if written.is_err() {
        let _ = std::fs::remove_file(&next);
    }
    written.context("Could not replace the app file")
}

/// Downloads the release `version` over the `AppImage` at `program`, counting
/// the bytes into `done`. Returns `false` when `stop` ended it first.
pub(crate) fn update_appimage(
    program: &Path,
    version: &str,
    done: &AtomicU64,
    stop: &AtomicBool,
) -> Result<bool> {
    let install = Install::AppImage(program.to_owned());
    let sums = fetch(
        &format!("{RELEASES}/download/v{version}/SHA256SUMS.txt"),
        64 * 1024,
    )?;
    let downloaded =
        http::download_watched(&install.link(version), APPIMAGE_LIMIT, secure, |bytes| {
            done.store(bytes as u64, Ordering::Relaxed);
            !stop.load(Ordering::Relaxed)
        });
    if stop.load(Ordering::Relaxed) {
        return Ok(false);
    }
    let bytes = downloaded?;
    if !matches_sum(&String::from_utf8_lossy(&sums), APPIMAGE, &bytes) {
        bail!("The download does not match its checksum");
    }
    replace(program, &bytes)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_higher_version_is_newer() {
        assert!(newer("0.1.1", "0.1.0"));
        assert!(newer("0.10.0", "0.9.9"));
        assert!(!newer("0.1.0", "0.1.0"));
        assert!(!newer("0.0.9", "0.1.0"));
        assert!(!newer("next", "0.1.0"));
    }

    #[test]
    fn a_release_gives_the_size_of_this_copys_file_and_what_changed() {
        let body =
            br###"{"tag_name":"v9.0.0","body":"## Changed\n\n- **Faster** start\n- Fix `Esc`",
            "assets":[{"name":"a.deb","size":5},{"name":"b.rpm","size":7}]}"###;
        let found = release(body, "b.rpm", "0.1.0")
            .expect("read")
            .expect("newer");
        assert_eq!(found.size, 7);
        assert_eq!(found.notes, ["Faster start", "Fix Esc"]);
        assert_eq!(release(body, "b.rpm", "9.0.0").expect("read"), None);
    }

    #[test]
    fn an_update_is_announced_once_after_it_happens() {
        assert!(was_updated(Some("0.1.2"), false, "0.1.3"));
        assert!(!was_updated(Some("0.1.3\n"), true, "0.1.3"));
        // No record yet: an earlier reader, or a first run.
        assert!(was_updated(None, true, "0.1.3"));
        assert!(!was_updated(None, false, "0.1.3"));
    }

    #[test]
    fn a_download_must_match_its_own_line() {
        let sums = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824  a.bin\n";
        assert!(matches_sum(sums, "a.bin", b"hello"));
        assert!(!matches_sum(sums, "a.bin", b"other"));
        assert!(!matches_sum(sums, "b.bin", b"hello"));
    }

    #[test]
    fn the_new_file_takes_the_old_ones_place_and_runs() {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = std::env::temp_dir().join(format!("bluefox-update-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("folder");
        let program = folder.join("Bluefox.AppImage");
        std::fs::write(&program, b"old").expect("old file");
        replace(&program, b"new").expect("replaced");
        assert_eq!(std::fs::read(&program).expect("read"), b"new");
        let mode = std::fs::metadata(&program).expect("metadata").permissions();
        assert_eq!(mode.mode() & 0o777, 0o755);
        assert_eq!(std::fs::read_dir(&folder).expect("list").count(), 1);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
