---
slug: ""
title: "Quickstart"
description: "Install Bluefox and convert, inspect, or edit your first Microsoft Word (.docx) document in under a minute."
section: "Getting Started"
order: 1
---

Bluefox is a free and open source layout engine for Microsoft Word (`.docx`) documents. It edits Word files and draws their pages with the line and page breaks that Word for Windows gives them, on a machine that has neither Word nor Windows. It comes as a command line tool, an MCP server for coding agents, a Rust library and packages for the browser, all under the MIT license.

This page installs the command line tool, `bluefox`, and then uses it on a first document, which takes about a minute. The commands make a blank file and list its paragraphs and tables. Then they convert the file to PDF and PNG and check its structure. A table further down points to the guide for each other way to use Bluefox.

## Install the CLI

Choose your platform or package manager:

### macOS & Linux

```sh
curl -LsSf https://github.com/osspakistan/bluefox | sh
```

### Windows (PowerShell)

```powershell
iex (irm https://github.com/osspakistan/bluefox)
```

### Rust (`cargo-binstall` or `cargo`)

```sh
cargo binstall bluefox-cli
# or build from source:
cargo install bluefox-cli
```

## Your first 60 seconds

Create a blank document, read its block addresses, convert it to PDF and PNG, and compare changes:

```sh
# 1. Create a blank .docx file
bluefox new report.docx --page letter

# 2. List paragraphs and tables with their addresses (p1, t1/r1/c1/p1, ...)
bluefox read report.docx

# 3. Render to PDF or page PNGs
bluefox convert report.docx --to pdf --outdir out
bluefox convert report.docx --to png --pages 1 --dpi 144 --outdir out

# 4. Validate OOXML structure and references
bluefox check report.docx
```

## Pick your integration

For copy-paste recipes across React, Next.js, Vite, vanilla web apps, batch PDF conversion, and Node.js, read the [Integration Guide](integrate.md) ([github.com/osspakistan/bluefox](https://github.com/osspakistan/bluefox)).

| Surface                 | Package / Command                        | Best for                                                                    |
| ----------------------- | ---------------------------------------- | --------------------------------------------------------------------------- |
| **Integration Guide**   | [Integration Guide](integrate.md)        | Choosing a package and embedding Bluefox in React, Next.js, Vite, or Node  |
| **CLI**                 | `bluefox`                                | Converting `.docx` to PDF/PNG, scripted edits, visual diffs, CI validation  |
| **Coding agents (MCP)** | `bluefox mcp --allow .`                  | Giving Claude Code, Cursor, or Codex structured Word read/edit/render tools |
| **Rust library**        | `cargo add bluefox`                     | Embedding layout, PDF export, and DOCX editing directly in Rust services    |
| **Browser & React**     | `@bluefox/docs-react`, `@bluefox/core` | Rendering `.docx` files locally in the browser with WebAssembly             |
| **Feature matrix**      | [Feature Coverage](https://github.com/osspakistan/bluefox) | Checking exact support across Word features, charts, equations, and scripts |

## Verify against Microsoft Word

Want to check how Bluefox renders a specific `.docx` file compared to Microsoft Word for Windows? Drop it into [Fidelity Check](https://github.com/osspakistan/bluefox) for a side-by-side, pixel-by-pixel page comparison, or try rendering locally in your browser with [Bluefox Docs](https://github.com/osspakistan/bluefox).
