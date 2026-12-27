//! Where documents come from: the recent list and documents opened from a link.

use std::{
    hash::{DefaultHasher, Hash as _, Hasher as _},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context as _, Result, anyhow, bail};
use serde::{Deserialize, Serialize};

use crate::i18n::{Arg, MessageKey as M};
use crate::language::{say, say_with};

const RECENT_LIMIT: usize = 10;
const DOWNLOAD_LIMIT: usize = 200 * 1024 * 1024;

/// A document the reader opened: a file on this computer or a link.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Recent {
    /// An absolute path, or an `http` or `https` URL.
    pub source: String,
    /// Seconds since the Unix epoch.
    pub opened: u64,
}

impl Recent {
    pub(crate) fn is_link(&self) -> bool {
        is_link(&self.source)
    }

    pub(crate) fn name(&self) -> String {
        if self.is_link() {
            link_name(&self.source)
        } else {
            Path::new(&self.source).file_name().map_or_else(
                || self.source.clone(),
                |name| name.to_string_lossy().into_owned(),
            )
        }
    }

    /// The folder or the site, for telling two files of one name apart.
    pub(crate) fn place(&self) -> String {
        if self.is_link() {
            return self
                .source
                .split("://")
                .nth(1)
                .and_then(|rest| rest.split(['/', '?', '#']).next())
                .unwrap_or_default()
                .to_owned();
        }
        let folder = Path::new(&self.source)
            .parent()
            .map(|folder| folder.to_string_lossy().into_owned())
            .unwrap_or_default();
        match std::env::var("HOME") {
            Ok(home) => folder
                .strip_prefix(&home)
                .map_or_else(|| folder.clone(), |rest| format!("~{rest}")),
            Err(_) => folder,
        }
    }

    pub(crate) fn age(&self) -> String {
        let count =
            |key, count: u64| say_with(key, &[("count", Arg::Uint(count as usize))]).to_string();
        match now().saturating_sub(self.opened) {
            0..60 => say(M::ReaderJustNow).to_string(),
            s @ 60..3_600 => count(M::ReaderMinutesAgo, s / 60),
            s @ 3_600..86_400 => count(M::ReaderHoursAgo, s / 3_600),
            86_400..172_800 => say(M::ReaderYesterday).to_string(),
            s => count(M::ReaderDaysAgo, s / 86_400),
        }
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

pub(crate) fn user_folder(variable: &str, fallback: &str) -> Option<PathBuf> {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(fallback)))
        .map(|path| path.join("bluefox-reader"))
}

fn recent_file() -> Option<PathBuf> {
    user_folder("XDG_DATA_HOME", ".local/share").map(|folder| folder.join("recent.json"))
}

pub(crate) fn load_recent() -> Vec<Recent> {
    recent_file()
        .and_then(|file| std::fs::read(file).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Saves the list. A list that cannot be written is only lost at the next start.
pub(crate) fn save_recent(recent: &[Recent]) {
    let Some(file) = recent_file() else { return };
    let result = file
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&file, serde_json::to_vec_pretty(recent)?));
    if let Err(error) = result {
        eprintln!("Bluefox could not save the recent documents: {error}");
    }
}

/// Puts `source` at the top of the list.
pub(crate) fn remember(recent: &mut Vec<Recent>, source: String) {
    recent.retain(|entry| entry.source != source);
    recent.insert(
        0,
        Recent {
            source,
            opened: now(),
        },
    );
    recent.truncate(RECENT_LIMIT);
}

pub(crate) fn is_link(text: &str) -> bool {
    let lower = text.trim_start().to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

/// The last part of a link's path, as a file name safe to create.
fn link_name(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or_default();
    let path = path.split_once("://").map_or(path, |(_, rest)| rest);
    let last = path.split_once('/').map_or("", |(_, rest)| {
        rest.trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or_default()
    });
    let name: String = last
        .replace("%20", " ")
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " .-_()".contains(c) {
                c
            } else {
                '_'
            }
        })
        .take(120)
        .collect();
    let name = name.trim_matches(['.', ' ']);
    if name.is_empty() {
        "document".to_owned()
    } else {
        name.to_owned()
    }
}

/// The format of downloaded bytes, from their content first and the link's name second.
fn format_of(bytes: &[u8], name: &str) -> Result<&'static str> {
    let named = Path::new(name)
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let keep = |choices: &[&'static str], default: &'static str| {
        choices
            .iter()
            .copied()
            .find(|choice| *choice == named)
            .unwrap_or(default)
    };
    if bytes.starts_with(b"%PDF-") {
        return Ok("pdf");
    }
    if bytes.starts_with(&[0xd0, 0xcf, 0x11, 0xe0]) {
        return Ok("doc");
    }
    if bytes.starts_with(b"{\\rtf") {
        return Ok("rtf");
    }
    if bytes.starts_with(b"PK") {
        // Word and OpenDocument files are both zips. An OpenDocument file names
        // its type in an uncompressed first entry; a Word file has a main part,
        // whose name the zip directory holds in plain text.
        let holds = |part: &[u8], bytes: &[u8]| bytes.windows(part.len()).any(|w| w == part);
        if holds(
            b"application/vnd.oasis.opendocument.text",
            &bytes[..bytes.len().min(200)],
        ) {
            return Ok("odt");
        }
        if holds(b"word/document", bytes) {
            return Ok(keep(&["docx", "docm", "dotx", "dotm"], "docx"));
        }
        bail!("The link is a zip file, not a document.");
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]).to_ascii_lowercase();
    if head.trim_start().starts_with("<!doctype") || head.trim_start().starts_with("<html") {
        bail!("The link opens a web page, not a document. Use the direct link to the file.");
    }
    match named.as_str() {
        "txt" => Ok("txt"),
        "md" => Ok("md"),
        _ => Err(anyhow!("The link does not point to a supported document.")),
    }
}

/// Fetches a direct link to a document into the cache and returns the file.
pub(crate) fn download(url: &str) -> Result<PathBuf> {
    let url = url.trim();
    if !is_link(url) {
        bail!("Enter a link that starts with https:// or http://");
    }
    let bytes = crate::host::desktop::http::download(url, DOWNLOAD_LIMIT, |hop| {
        if is_link(hop) {
            Ok(())
        } else {
            Err("The link redirects away from the web.".to_owned())
        }
    })
    .context("Could not download the document")?;
    let name = link_name(url);
    let format = format_of(&bytes, &name)?;
    let name = if Path::new(&name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(format))
    {
        name
    } else {
        format!("{name}.{format}")
    };
    let mut hasher = DefaultHasher::new();
    url.hash(&mut hasher);
    let folder = user_folder("XDG_CACHE_HOME", ".cache")
        .context("There is no folder for downloads")?
        .join(format!("{:016x}", hasher.finish()));
    std::fs::create_dir_all(&folder).context("Could not create the download folder")?;
    let path = folder.join(name);
    std::fs::write(&path, bytes).context("Could not save the download")?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_name_is_the_last_path_part_and_safe() {
        assert_eq!(
            link_name("https://a.test/x/My%20File.pdf?sig=1#p"),
            "My File.pdf"
        );
        assert_eq!(link_name("https://a.test/"), "document");
        assert_eq!(link_name("https://a.test"), "document");
        assert_eq!(link_name("https://a.test/..%2F..%2Fetc"), "_2F.._2Fetc");
    }

    #[test]
    fn content_decides_the_format_and_web_pages_are_refused() {
        assert_eq!(format_of(b"%PDF-1.7", "download").unwrap(), "pdf");
        assert_eq!(format_of(b"# Notes", "a.md").unwrap(), "md");
        assert!(format_of(b"<!DOCTYPE html><p>", "report.pdf").is_err());
        assert!(format_of(b"hello", "file.exe").is_err());
        let odt = b"PK..mimetypeapplication/vnd.oasis.opendocument.textPK";
        assert_eq!(format_of(odt, "a").unwrap(), "odt");
        assert_eq!(format_of(b"PK..word/document.xml", "a").unwrap(), "docx");
        assert!(format_of(b"PK..xl/workbook.xml", "a.docx").is_err());
    }

    #[test]
    fn remembering_moves_a_source_to_the_top_without_repeating_it() {
        let mut recent = Vec::new();
        for n in 0..12 {
            remember(&mut recent, format!("/tmp/{n}.pdf"));
        }
        remember(&mut recent, "/tmp/5.pdf".to_owned());
        assert_eq!(recent.len(), RECENT_LIMIT);
        assert_eq!(recent[0].source, "/tmp/5.pdf");
        assert_eq!(
            recent.iter().filter(|r| r.source == "/tmp/5.pdf").count(),
            1
        );
    }
}
