<p align="center">
  <img src="assets/logo/icon.svg" width="96" height="96" alt="">
</p>

<h1 align="center">Bluefox Reader</h1>

<p align="center"><b>Open it. Read it. Present it.</b><br>Calm, private document reader for Linux. Your files never change.</p>

<p align="center">
  <a href="https://github.com/osspakistan/bluefox/releases/latest/download/Bluefox-Reader-x86_64.AppImage">
    <img src="https://img.shields.io/badge/Download-for%20Linux-a67c52?style=for-the-badge&logo=linux&logoColor=white" alt="Download for Linux" height="44">
  </a>
</p>

![Present mode with a highlight, an arrow and a note](docs/screenshots/present.png)

## Ever opened a Word file just to read it?

On Linux that often means starting a whole office suite. You get toolbars for editing, a layout that may shift, and a file you can change by accident. Then you want to show it to someone, and you are hunting for a screen drawing tool.

We wanted one quiet window: open, read, point, done.

## What was already there

| Tool | Great at | Where it did not fit |
| --- | --- | --- |
| LibreOffice, ONLYOFFICE | Writing and editing | Built for editing, so heavy when you only want to read |
| Okular | PDF and many other formats, with annotations | No DOCX in [its supported formats](https://okular.kde.org/formats/) |
| Evince and other PDF viewers | Fast PDF reading | Made for PDF, not Word |
| Browser | PDF, one tab away | Does not open Word files |

These are good tools. Bluefox is for one job between them.

## What we do differently

- **Read only, on purpose.** No save button, so nothing to break.
- **Word and PDF in one window**, plus ODT, RTF, TXT and Markdown.
- **Presenting is built in.** Write, draw, highlight, point, hide and screenshot, right on your page.
- **Side by side.** Tabs, with up to four documents in one tab.
- **Easy on eyes.** White, Soft or Dark pages, and bars that move out of your way.
- **One download.** Nothing else to install.
- **Private.** No account, no tracking. It goes online only when you open a link.
- **18 languages.**

| Home | Side by side |
| --- | --- |
| ![Home with recent documents](docs/screenshots/home.png) | ![Two documents side by side](docs/screenshots/panes.png) |

## Get it

1. **Download** one file from table below.
2. For AppImage, open its **Properties** and allow it to **run as a program**.
3. **Double-click.** That is all.

| Your system | File |
| --- | --- |
| Any Linux, nothing to install | [AppImage](https://github.com/osspakistan/bluefox/releases/latest/download/Bluefox-Reader-x86_64.AppImage) |
| Ubuntu, Debian, Mint | [.deb](https://github.com/osspakistan/bluefox/releases/latest/download/bluefox-reader.deb) |
| Fedora, RHEL | [.rpm](https://github.com/osspakistan/bluefox/releases/latest/download/bluefox-reader.rpm) |
| Arch, Manjaro | [.pkg.tar.zst](https://github.com/osspakistan/bluefox/releases/latest/download/bluefox-reader.pkg.tar.zst) |
| Unpack and run | [.tar.gz](https://github.com/osspakistan/bluefox/releases/latest/download/bluefox-reader-linux-x86_64.tar.gz) |

[Checksums](https://github.com/osspakistan/bluefox/releases/latest/download/SHA256SUMS.txt) come with every release. See [which systems we tested](docs/TESTING.md).

## Shortcuts

| Keys | Action |
| --- | --- |
| `Ctrl+O` / `Ctrl+L` | Open file / link |
| `Ctrl+T` / `Ctrl+W` | Home / close |
| `Ctrl+Tab` / `Ctrl+\` | Next tab / split |
| `Ctrl+F` | Find |
| `Esc` | Step back |

In Present mode: `T` text, `D` draw, `B` hide, `L` point, `S` screenshot.

## Tech stack

| Part | What we use |
| --- | --- |
| Language | [Rust](https://www.rust-lang.org) |
| Interface | [GPUI](https://www.gpui.rs), UI framework behind Zed editor, with gpui-component |
| Drawing on screen | wgpu (Vulkan) |
| Word layout | Engine from [F-Office](https://github.com/f-hq/f-office), in `crates/` |
| PDF | [Poppler](https://poppler.freedesktop.org) |
| ODT, RTF, TXT, Markdown | [Pandoc](https://pandoc.org) |
| Annotations | tiny-skia and cosmic-text |
| Packaging | AppImage and nFPM, tested in Docker |

## Architecture

```
          file, link or drop
                  │
          reader_formats.rs ── picks a path by file type
                  │
     ┌────────────┼─────────────────┐
   Word         PDF          ODT · RTF · TXT · MD
     │            │                 │
     │         Poppler        Pandoc → Word
     │            │                 │
     └─ Word layout engine ◄────────┘
                  │
        workspace: tabs and panes
                  │
         read  ──or──  present
```

```
bluefox/
├── editor/                  Desktop app
│   ├── src/
│   │   ├── viewer.rs            One open document
│   │   ├── viewer/
│   │   │   ├── workspace.rs     Window, tabs and panes
│   │   │   ├── home.rs          Home, File menu, open from link
│   │   │   ├── footer.rs        Page, zoom and hiding bars
│   │   │   └── pdf.rs           Scrolling PDF pages
│   │   ├── presentation.rs      Present mode and its tools
│   │   ├── annotation_scene.rs  Marks, as shown and as saved in screenshots
│   │   ├── reader_formats.rs    Turning files into pages
│   │   ├── library.rs           Recent files and downloads
│   │   ├── page_look.rs         White, Soft and Dark
│   │   └── language.rs          Language choice
│   ├── packaging/bluefox/       Build and test scripts for downloads
│   └── tests/
├── crates/                  Document engine
├── locales/                 Translations
├── assets/                  Logo
└── docs/                    Release guide, tested systems, screenshots
```

**Three rules behind it**

1. Files are read into memory and never written back.
2. Marks live on top of pages, not inside your document.
3. Everything a download needs travels with it.

## Build and run

On Ubuntu or Debian:

```sh
sudo apt install pkg-config libfontconfig1-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libwayland-dev
sudo apt install poppler-utils pandoc wl-clipboard xclip

git clone https://github.com/osspakistan/bluefox
cd bluefox/editor
cargo run --locked -- path/to/file.docx
```

Rust version is picked up from `rust-toolchain.toml`. First build takes a while.

## Test

```sh
cargo fmt --all --check    # in repository root
cd editor
cargo fmt --check
cargo test --locked
```

To build all five downloads and try them on clean systems, with Docker:

```sh
editor/packaging/bluefox/docker-appimage.sh dist 0.1.0
editor/packaging/bluefox/test-packages.sh dist editor/packaging/bluefox/samples results
```

## Release

Push a version tag. GitHub builds all downloads, tests them and prepares a draft for review. Steps are in [docs/RELEASING.md](docs/RELEASING.md).

## What we have not solved yet

| Gap | For now |
| --- | --- |
| Marks are not saved into documents | Take a screenshot |
| Find in PDF does not highlight words | It jumps to matching page |
| Scanned PDFs cannot be searched | No OCR yet |
| ODT, RTF and Markdown are converted | Layout can differ, images show as captions |
| Photos look inverted on Dark pages | Pick Soft or White |
| Arabic layout is not mirrored | Text is translated |
| Open tabs are forgotten on close | Recent list keeps your files |
| Blank window on Ubuntu 22.04 or Debian 12 without graphics acceleration | Seen in test containers |
| Blur can sometimes be undone | Use **Solid** for sensitive parts |

Bluefox is made for Linux only.

## Your turn

What slows you down when you read documents on Linux? [Tell us](https://github.com/osspakistan/bluefox/issues/new/choose). One sentence is enough.

Want to help? Start with [contributing guide](CONTRIBUTING.md) and [code of conduct](CODE_OF_CONDUCT.md). Report security problems [privately](SECURITY.md).

## License and credits

[MIT](LICENSE). Made by [OSS Pakistan](https://github.com/osspakistan).

Word layout comes from [F-Office](https://github.com/f-hq/f-office) by Onur Solmaz and contributors. Bundled programs keep their own licenses, listed inside each download. See [NOTICE](NOTICE).
