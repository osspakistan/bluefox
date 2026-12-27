<p align="center">
  <img src="assets/logo/icon.svg" width="96" height="96" alt="Bluefox Reader">
</p>

<h1 align="center">Bluefox Reader</h1>

<p align="center">A calm, local document reader for Linux, built for reading and presenting.</p>

Bluefox opens Word, PDF and text documents on your own computer. It never edits your files, and there is no account, upload or tracking. The only time it uses the network is when you ask it to open a link.

![Present mode with a highlight, an arrow and a note](docs/screenshots/present.png)

## Features

- **Reads** DOC, DOCX, DOCM, DOTX, DOTM, PDF, ODT, RTF, TXT and Markdown.
- **Tabs and panes.** Each tab holds up to four documents side by side, as many as your window is wide enough for.
- **Present mode.** Write a note, draw, highlight, point with a laser or spotlight, hide sensitive parts, and take a screenshot.
- **Comfortable reading.** White, Soft or Dark pages, a light and dark theme, and bars that hide while you scroll.
- **Open from a link.** Paste a direct link to a document.
- **18 languages.** It follows your system, and you can change it on Home or in the File menu.

| Home | Panes |
| --- | --- |
| ![Home with recent documents](docs/screenshots/home.png) | ![Two documents side by side](docs/screenshots/panes.png) |

## Install

There is no packaged release yet. For now, build it from source.

### 1. What you need

Rust (the version in `rust-toolchain.toml` is picked up automatically), and on Ubuntu or Debian:

```sh
sudo apt install pkg-config libfontconfig1-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libwayland-dev
sudo apt install poppler-utils pandoc   # PDF, and ODT/RTF/TXT/Markdown
sudo apt install wl-clipboard xclip     # copying screenshots
```

### 2. Build and run

```sh
cd editor
cargo run --release --locked -- path/to/document.pdf
```

The first build takes a while and uses a lot of processor.

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| `Ctrl+O` / `Ctrl+L` | Open a file / a link |
| `Ctrl+T` / `Ctrl+W` | Home / close the pane or tab |
| `Ctrl+Tab` | Next tab |
| `Ctrl+\` | Split into panes |
| `Ctrl+F` | Find |
| `Esc` | Step back: close a menu, put a tool down, leave Present |

In Present mode: `T` text, `D` draw, `B` hide, `L` point, `S` screenshot, `Delete` remove the selection, `Ctrl+Z` undo, `Ctrl+Shift+Z` redo.

## What works and what does not

| | |
| --- | --- |
| ✅ | Ubuntu on Wayland and X11 |
| ⚠️ | Other Linux distributions: not tested |
| ❌ | macOS and Windows: not built yet |
| ⚠️ | ODT, RTF, TXT and Markdown are converted, so layout can differ and images show as captions |
| ⚠️ | Find in a PDF jumps to the matching page but does not highlight the word |
| ⚠️ | Scanned PDFs can be viewed but not searched (no OCR) |
| ⚠️ | On Dark pages, photos look like negatives. Use Soft or White |
| ⚠️ | Arabic text is translated, but the layout is not mirrored |
| ❌ | Marks made in Present are not saved into the document. Take a screenshot to keep them |
| ❌ | Open tabs are not restored after closing |

**Hiding sensitive content:** use **Solid**, not Blur. Blurred text can sometimes be recovered.

## Project layout

| Folder | Contents |
| --- | --- |
| `editor/` | The desktop app |
| `crates/` | The document engine that lays out and draws pages |
| `locales/` | Translations |
| `assets/` | Logo files |

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Report security problems as described in [SECURITY.md](SECURITY.md).

## License and credits

[MIT](LICENSE). Bluefox Reader is built on [F-Office](https://github.com/f-hq/f-office) by Onur Solmaz and contributors, whose engine does the Word layout. Third-party notices are in [NOTICE](NOTICE).

Made by [OSS Pakistan](https://github.com/osspakistan).
