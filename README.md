<p align="center">
  <img src="assets/logo/icon.svg" width="96" height="96" alt="">
</p>

<h1 align="center">Bluefox Reader</h1>

<h3 align="center">Why open a whole office just to read one file?</h3>

<p align="center">Bluefox opens DOCX and PDF files on Linux, so you can read them and get on with your day.</p>

<p align="center">
  <a href="https://github.com/osspakistan/bluefox/releases/latest/download/Bluefox-Reader-x86_64.AppImage">
    <img src="https://img.shields.io/badge/Download-for%20Linux-a67c52?style=for-the-badge&logo=linux&logoColor=white" alt="Download for Linux" height="44">
  </a>
</p>

![Present mode with a highlight, an arrow and a note](docs/screenshots/present.png)

## A client sends you a DOCX

You were hoping for a PDF. PDF is made for sharing and DOCX is made for editing, but people send whatever they saved.

You have nothing to edit. You want to read page two, maybe check a number, and close it. So you wait for an office suite to load, land in an editor, and try not to type into someone else's contract.

Bluefox was built for that moment. It treats DOCX like any other file you were sent: you open it and read it. If you keep running into this too, go ahead and use it.

## What we do differently

- **Your file stays as it arrived.** Bluefox has no editing and no save button, so a stray key changes nothing.
- **DOCX and PDF open in one place.** So do DOC, ODT, RTF, TXT and Markdown.
- **You can present from it.** Highlight a line, point at a number or hide a price before you share your screen.
- **Compare side by side.** Put up to four documents in one tab.
- **Read late without glare.** Pick White, Soft or Dark pages.
- **Install one file.** Everything it needs is inside.
- **Your documents stay on your computer.** There is no account and no tracking. Bluefox goes online when you open a link, and to check for updates as it starts. You can turn that off on Home.
- **Use it in your language.** Bluefox speaks 18.

## What else is out there

| Tool | Good at | Why we still built Bluefox |
| --- | --- | --- |
| LibreOffice, ONLYOFFICE | Writing and editing | An editor is a lot to open when you only want to read |
| Okular | PDF and many other formats, with annotations | DOCX is missing from [its format list](https://okular.kde.org/formats/) |
| Evince and browsers | Quick PDF reading | They do not open your DOCX |

Need to edit? Use an office suite. It is good at that.

| Home | Side by side |
| --- | --- |
| ![Home with recent documents](docs/screenshots/home.png) | ![Two documents side by side](docs/screenshots/panes.png) |

## Get it

1. **Download** AppImage with button above, or pick your package below.
2. For AppImage, open its **Properties** and allow it to **run as a program**.
3. **Double-click** it and open your file.

| Your system | File |
| --- | --- |
| Any Linux, nothing to install | [AppImage](https://github.com/osspakistan/bluefox/releases/latest/download/Bluefox-Reader-x86_64.AppImage) |
| Ubuntu, Debian, Mint | [.deb](https://github.com/osspakistan/bluefox/releases/latest/download/bluefox-reader.deb) |
| Fedora, RHEL | [.rpm](https://github.com/osspakistan/bluefox/releases/latest/download/bluefox-reader.rpm) |
| Arch, Manjaro | [.pkg.tar.zst](https://github.com/osspakistan/bluefox/releases/latest/download/bluefox-reader.pkg.tar.zst) |
| Unpack and run | [.tar.gz](https://github.com/osspakistan/bluefox/releases/latest/download/bluefox-reader-linux-x86_64.tar.gz) |

[Checksums](https://github.com/osspakistan/bluefox/releases/latest/download/SHA256SUMS.txt) come with every release. See [which systems we tested](docs/TESTING.md).

## Update

Bluefox checks for a new version when it starts. The AppImage downloads it by itself and asks you to restart. Other downloads show a bar with a **Download** button. Turn this off with **Automatic updates** on Home. Steps are in [docs/UPDATING.md](docs/UPDATING.md).

| Downloading | After updating |
| --- | --- |
| ![Home showing download progress with a Cancel button](docs/screenshots/updating.png) | ![A bar saying Bluefox was updated, with a What's new button](docs/screenshots/updated.png) |

## Shortcuts

| Keys | Action |
| --- | --- |
| `Ctrl+O` / `Ctrl+L` | Open file / link |
| `Ctrl+T` / `Ctrl+W` | Home / close |
| `Ctrl+Tab` / `Ctrl+\` | Next tab / split |
| `Ctrl+F` | Find |
| `Esc` | Step back |

In Present mode: `T` text, `D` draw, `B` hide, `L` point, `S` screenshot.

## What it is made of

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

## How it fits together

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

## Run it from source

On Ubuntu or Debian:

```sh
sudo apt install pkg-config libfontconfig1-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libwayland-dev
sudo apt install poppler-utils pandoc wl-clipboard xclip

git clone https://github.com/osspakistan/bluefox
cd bluefox/editor
cargo run --locked -- path/to/file.docx
```

Rust version is picked up from `rust-toolchain.toml`. First build takes a while.

## Check your changes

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

## Ship a release

Push a version tag. GitHub builds all downloads, tests them and prepares a draft for review. Steps are in [docs/RELEASING.md](docs/RELEASING.md).

## What it cannot do yet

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

## Did it save you a wait?

Or did a file open wrong? [Tell us what happened](https://github.com/osspakistan/bluefox/issues/new/choose). One sentence is enough.

Want to help? Start with [contributing guide](CONTRIBUTING.md) and [code of conduct](CODE_OF_CONDUCT.md). Report security problems [privately](SECURITY.md).

## License and credits

[MIT](LICENSE). Made by [OSS Pakistan](https://github.com/osspakistan).

Word layout comes from [F-Office](https://github.com/f-hq/f-office) by Onur Solmaz and contributors. Bundled programs keep their own licenses, listed inside each download. See [NOTICE](NOTICE).
