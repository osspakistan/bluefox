//! Checking for a newer release, only when asked. An `AppImage` replaces itself;
//! an installed package is downloaded by the browser and installed by its user.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use sha2::{Digest as _, Sha256};

use crate::host::desktop::http;

const LATEST: &str = "https://api.github.com/repos/osspakistan/bluefox/releases/latest";
const RELEASES: &str = "https://github.com/osspakistan/bluefox/releases";
const APPIMAGE: &str = "Bluefox-Reader-x86_64.AppImage";
const APPIMAGE_LIMIT: usize = 500 * 1024 * 1024;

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
    http::download(url, limit, |hop| {
        if hop.starts_with("https://") {
            Ok(())
        } else {
            Err("The update link is not secure.".to_owned())
        }
    })
}

/// The newest release's version, if it is newer than this one.
pub(crate) fn check() -> Result<Option<String>> {
    let body = fetch(LATEST, 2 * 1024 * 1024)?;
    let release: serde_json::Value = serde_json::from_slice(&body)?;
    let version = release
        .get("tag_name")
        .and_then(serde_json::Value::as_str)
        .map(|tag| tag.trim_start_matches('v'))
        .filter(|version| numbers(version).is_some())
        .context("The release has no version")?;
    Ok(newer(version, env!("CARGO_PKG_VERSION")).then(|| version.to_owned()))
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
    name.push(".new");
    let next = program.with_file_name(name);
    let written = std::fs::write(&next, bytes)
        .and_then(|()| std::fs::set_permissions(&next, std::fs::Permissions::from_mode(0o755)))
        .and_then(|()| std::fs::rename(&next, program));
    if written.is_err() {
        let _ = std::fs::remove_file(&next);
    }
    written.context("Could not replace the app file")
}

/// Downloads the release `version` over the `AppImage` at `program`.
pub(crate) fn update_appimage(program: &Path, version: &str) -> Result<()> {
    let install = Install::AppImage(program.to_owned());
    let sums = fetch(
        &format!("{RELEASES}/download/v{version}/SHA256SUMS.txt"),
        64 * 1024,
    )?;
    let bytes = fetch(&install.link(version), APPIMAGE_LIMIT)?;
    if !matches_sum(&String::from_utf8_lossy(&sums), APPIMAGE, &bytes) {
        bail!("The download does not match its checksum");
    }
    replace(program, &bytes)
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
