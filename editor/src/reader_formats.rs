//! Local document decoding for the desktop reader.

use std::{
    io::{self, Write},
    path::Path,
    process::{Command, Stdio},
    sync::Arc,
};

use anyhow::{Context as _, Result, anyhow, bail};
use gpui::RenderImage;

use crate::page_look::PageLook;
use serde_json::{Value, json};

pub(crate) enum Document {
    Word(Vec<u8>),
    Pdf(Pdf),
}

/// The file extensions the reader opens.
pub(crate) const EXTENSIONS: [&str; 10] = [
    "pdf", "doc", "docx", "docm", "dotx", "dotm", "odt", "rtf", "txt", "md",
];

pub(crate) fn open(path: &Path) -> Result<Document> {
    let extension = path
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !EXTENSIONS.contains(&extension.as_str()) {
        bail!(
            "Unsupported format. Open a PDF, DOC, DOCX, DOCM, DOTX, DOTM, TXT, MD, ODT, or RTF file."
        );
    }
    let bytes = std::fs::read(path).context("Could not read the file")?;
    let word = match extension.as_str() {
        "pdf" => return Pdf::open(bytes).map(Document::Pdf),
        "doc" if f_office::is_ole_compound_file(&bytes) => {
            f_office::doc_to_docx(&bytes).context("Could not read the legacy Word document")?
        }
        "doc" => bail!("This file is not a legacy Word document."),
        "txt" => {
            let text = decode_text(bytes)?;
            let marker = "~".repeat(
                text.split(|c| c != '~')
                    .map(str::len)
                    .max()
                    .unwrap_or(0)
                    .saturating_add(1)
                    .max(3),
            );
            convert(
                format!("{marker}\n{text}\n{marker}\n").as_bytes(),
                "markdown",
            )?
        }
        "md" => convert(decode_text(bytes)?.as_bytes(), "markdown")?,
        "odt" => convert(&bytes, "odt")?,
        "rtf" => convert(&bytes, "rtf")?,
        _ => bytes,
    };
    Ok(Document::Word(word))
}

fn decode_text(bytes: Vec<u8>) -> Result<String> {
    if let Some(header) = bytes
        .get(..2)
        .filter(|head| matches!(*head, [0xff, 0xfe] | [0xfe, 0xff]))
    {
        let body = &bytes[2..];
        if !body.len().is_multiple_of(2) {
            bail!("The UTF-16 document ends with an incomplete code unit.");
        }
        let units: Vec<u16> = body
            .chunks_exact(2)
            .filter_map(|pair| {
                let pair: [u8; 2] = pair.try_into().ok()?;
                Some(if header == [0xff, 0xfe] {
                    u16::from_le_bytes(pair)
                } else {
                    u16::from_be_bytes(pair)
                })
            })
            .collect();
        return String::from_utf16(&units).context("Invalid UTF-16 text");
    }
    let text = String::from_utf8(bytes).context("Save the text as UTF-8 or UTF-16 to open it.")?;
    Ok(text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned())
}

fn convert(bytes: &[u8], format: &str) -> Result<Vec<u8>> {
    let ast = run("pandoc", &["--sandbox", "-f", format, "-t", "json"], bytes)?;
    let mut document: Value =
        serde_json::from_slice(&ast).context("Could not read the converted document")?;
    document["meta"] = json!({});
    remove_external_content(&mut document);
    // The DOCX writer needs its bundled styles outside the input sandbox. Its
    // only input here is the sanitized AST, with no resource paths to resolve.
    run(
        "pandoc",
        &["-f", "json", "-t", "docx"],
        &serde_json::to_vec(&document)?,
    )
}

fn remove_external_content(node: &mut Value) {
    match node["t"].as_str() {
        Some("Image") => {
            let caption = node["c"].get(1).cloned().unwrap_or_else(|| json!([]));
            *node = json!({"t":"Span","c":[["",[],[]],caption]});
        }
        Some("RawInline") => *node = json!({"t":"Str","c":""}),
        Some("RawBlock") => *node = json!({"t":"Plain","c":[]}),
        _ => {}
    }
    match node {
        Value::Array(items) => items.iter_mut().for_each(remove_external_content),
        Value::Object(fields) => fields.values_mut().for_each(remove_external_content),
        _ => {}
    }
}

fn run(program: &str, args: &[&str], bytes: &[u8]) -> Result<Vec<u8>> {
    let mut child = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| {
            format!(
                "Could not start {program}. Install {} for this format.",
                if program == "pandoc" {
                    "Pandoc"
                } else {
                    "Poppler utilities"
                }
            )
        })?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| anyhow!("Could not open converter input"))?;
    let output = std::thread::scope(|scope| -> Result<_> {
        let writer = scope.spawn(move || stdin.write_all(bytes));
        let output = child.wait_with_output()?;
        let write = writer
            .join()
            .map_err(|_| anyhow!("Converter input stopped unexpectedly"))?;
        if !output.status.success() {
            bail!(
                "{program} could not read the document: {}",
                String::from_utf8_lossy(&output.stderr)
                    .trim()
                    .chars()
                    .take(400)
                    .collect::<String>()
            );
        }
        if let Err(error) = write
            && error.kind() != io::ErrorKind::BrokenPipe
        {
            return Err(error.into());
        }
        Ok(output.stdout)
    })?;
    Ok(output)
}

pub(crate) struct Pdf {
    pub(crate) bytes: Arc<[u8]>,
    pub(crate) pages: usize,
    /// Each page's width and height in points, as shown.
    pub(crate) sizes: Vec<(f32, f32)>,
    pub(crate) text: Vec<String>,
    pub(crate) first: PdfPage,
}

pub(crate) struct PdfPage {
    pub(crate) image: Arc<RenderImage>,
}

impl Pdf {
    fn open(bytes: Vec<u8>) -> Result<Self> {
        let metadata = run("pdfinfo", &["-"], &bytes)?;
        let metadata = String::from_utf8_lossy(&metadata);
        let pages: usize = metadata
            .lines()
            .find_map(|line| line.strip_prefix("Pages:"))
            .and_then(|value| value.trim().parse().ok())
            .filter(|pages| *pages > 0)
            .ok_or_else(|| anyhow!("The PDF has no readable pages."))?;
        let first = pdf_page(&bytes, 0, PageLook::White)?;
        let each = run(
            "pdfinfo",
            &["-f", "1", "-l", &pages.to_string(), "-"],
            &bytes,
        )?;
        let sizes = page_sizes(&String::from_utf8_lossy(&each));
        let text = run("pdftotext", &["-layout", "-", "-"], &bytes)
            .map(|text| {
                String::from_utf8_lossy(&text)
                    .split('\x0c')
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        Ok(Self {
            bytes: bytes.into(),
            pages,
            sizes,
            text,
            first,
        })
    }
}

/// Reads the `Page N size:` and `Page N rot:` lines of `pdfinfo`.
fn page_sizes(info: &str) -> Vec<(f32, f32)> {
    let mut sizes: Vec<(f32, f32)> = Vec::new();
    for line in info.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            ["Page", _, "size:", width, "x", height, ..] => {
                if let (Ok(width), Ok(height)) = (width.parse(), height.parse()) {
                    sizes.push((width, height));
                }
            }
            ["Page", _, "rot:", "90" | "270"] => {
                if let Some(size) = sizes.last_mut() {
                    *size = (size.1, size.0);
                }
            }
            _ => {}
        }
    }
    sizes
}

pub(crate) fn pdf_page(bytes: &[u8], index: usize, look: PageLook) -> Result<PdfPage> {
    let mut image = image::load_from_memory(&pdf_png(bytes, index)?)?.into_rgba8();
    look.recolor(image.as_mut(), false);
    // GPUI takes pixels in BGRA order.
    for pixel in image.as_mut().chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    Ok(PdfPage {
        image: Arc::new(RenderImage::new([image::Frame::new(image)])),
    })
}

pub(crate) fn pdf_png(bytes: &[u8], index: usize) -> Result<Vec<u8>> {
    let page = (index + 1).to_string();
    run(
        "pdftoppm",
        &[
            "-f",
            &page,
            "-l",
            &page,
            "-png",
            "-singlefile",
            "-scale-to",
            "1800",
            "-",
        ],
        bytes,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_each_page_size_and_turns_rotated_pages() {
        let info = "Page    1 size:      612 x 792 pts (letter)\nPage    1 rot:       0\n\
                    Page    2 size:      612 x 792 pts\nPage    2 rot:       90\n";
        assert_eq!(page_sizes(info), [(612.0, 792.0), (792.0, 612.0)]);
    }

    #[test]
    fn reads_plain_text_encodings() {
        assert_eq!(
            decode_text(b"\xef\xbb\xbfBluefox".to_vec()).ok().as_deref(),
            Some("Bluefox")
        );
        assert_eq!(
            decode_text(vec![0xff, 0xfe, b'A', 0]).ok().as_deref(),
            Some("A")
        );
        assert!(decode_text(vec![0xff, 0xfe, b'A']).is_err());
    }

    #[test]
    fn removes_resource_paths_from_conversion_input() {
        let mut ast = json!({"t":"Image","c":[["",[],[]],[{"t":"Str","c":"Caption"}],["https://example.invalid/image.png",""]]});
        remove_external_content(&mut ast);
        assert_eq!(ast["t"], "Span");
        assert!(!ast.to_string().contains("example.invalid"));
    }
}
