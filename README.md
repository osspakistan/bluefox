# Bluefox Reader

Bluefox is a local, read-only document reader. It uses the Bluefox layout engine for Word and Poppler for PDF.

| Formats | Reading support |
| --- | --- |
| `.doc`, `.docx`, `.docm`, `.dotx`, `.dotm` | Word layout, with legacy DOC converted in memory. Macros are never run. |
| `.pdf` | Page navigation, zoom, find by page, and selectable or copyable extracted text. Scans render without OCR. |
| `.txt`, `.md`, `.odt`, `.rtf` | Converted locally into a reading layout. Converted layouts can differ from the original and images are represented by their captions. |

Install `poppler-utils` for PDF and Pandoc with Markdown, ODT, and RTF input support for the converted formats. Word viewing needs neither. Conversion and rendering leave the source file untouched.

Use **Ctrl+F** to find text. In PDFs, **Page text** opens a selectable text view and **Copy text** copies the current page's extracted text.

## Presentation and screenshots

Click **Present** to open an annotation canvas. Pen, Highlight, Arrow, Laser, Spotlight, Text, Blur, Solid cover, Eraser, and Move work on the current page. Text supports plain labels, backed labels, and arrow callouts. Undo and Clear page act on the current page. Marks survive zoom, page changes, and leaving presentation mode for as long as this document remains open.

For a PNG, choose **Page**, **Visible**, or **Area**. With Area, drag a rectangle on the page. Use **Copy screenshot** or **Save PNG**. Captures include annotations and opaque covers, but exclude the app controls and the area-selection outline. Solid cover replaces every pixel in its rectangle in the PNG. The original document is never edited. Prefer solid cover over blur when hiding sensitive content.

On Linux, copying PNGs requires `wl-clipboard` on Wayland or `xclip` on X11.

Run from `editor/`:

```sh
cargo run --locked -- [document]
```

To stage a Linux installation with the Bluefox executable, launcher icon and upstream notices:

```sh
cargo build --locked --bin bluefox-reader
./packaging/bluefox/stage-linux.sh target/debug/bluefox-reader /path/to/staging
```

Bluefox is being prepared for [OSS Pakistan](https://github.com/osspakistan). Its DOCX engine comes from [Bluefox](https://github.com/osspakistan/bluefox). See [LICENSE](LICENSE) and [NOTICE](NOTICE) for upstream attribution.
