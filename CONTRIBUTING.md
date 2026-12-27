# Contributing to Bluefox Reader

Thank you for helping. Bug reports, translations and code are all welcome.

## What Bluefox is

A local reader for reading and presenting documents. Please keep three things true:

1. **It never changes a user's file.**
2. **It stays private.** No account, tracking or uploading. The network is used only to open a link someone asked for and to look for updates, which can be turned off.
3. **It stays simple.** A new control has to earn its place. Editing features are out of scope.

## Reporting a bug

Open an issue with your Linux distribution, whether you use Wayland or X11, the steps, and what you expected. **Never attach a private document.** Make a small sample that shows the same problem.

## Building

You only need these to work on the code. People who use Bluefox download one file and need none of them.

```sh
sudo apt install pkg-config libfontconfig1-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libwayland-dev
sudo apt install poppler-utils pandoc wl-clipboard xclip
cd editor
cargo run --locked -- path/to/document.docx
```

The Rust version in `rust-toolchain.toml` is picked up automatically.

To build the downloadable file, with Docker installed:

```sh
editor/packaging/bluefox/docker-appimage.sh dist 0.1.0
```

| Folder | Contents |
| --- | --- |
| `editor/` | The desktop app |
| `crates/` | The document engine that lays out and draws pages |
| `locales/` | Translations |
| `assets/` | Logo files |

## Before a pull request

```sh
cargo fmt --all --check                 # engine
cd editor
cargo fmt --check                       # app
cargo test --locked                     # app tests
```

If you changed a folder in `crates/`, also run `cargo test -p <crate>` from the repository root.

For a change you can see, add a screenshot to the pull request.

## Releases

Maintainers release by pushing a version tag. See [docs/RELEASING.md](docs/RELEASING.md).

## Translations

Text lives in `locales/<language>.json`. Keys starting with `reader.` are the ones on screen in Bluefox. To add a language, copy `en.json`, translate it, and add it to the list in `editor/src/language.rs`. A test checks that no language is missing a message.

## Commits

Use [Conventional Commits](https://www.conventionalcommits.org/), such as `fix: keep the page in place when zooming`. Sign off your commits with `git commit -s`.

By contributing you agree that your work is released under the [MIT License](LICENSE), and that you will follow the [Code of Conduct](CODE_OF_CONDUCT.md).
