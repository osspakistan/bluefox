---
slug: ""
title: "Schnellstart"
description: "Installieren Sie Bluefox und konvertieren, prüfen oder bearbeiten Sie Ihr erstes Microsoft-Word-Dokument (.docx) in unter einer Minute."
section: "Erste Schritte"
order: 1
---

Bluefox ist eine kostenlose Open-Source-Layout-Engine für Microsoft-Word-Dokumente (`.docx`). Es bearbeitet Word-Dateien und zeichnet ihre Seiten mit denselben Zeilen- und Seitenumbrüchen wie Word für Windows, auch auf einem Rechner ohne Word und ohne Windows. Es gibt Bluefox als Kommandozeilenprogramm, als MCP-Server für Coding-Agenten, als Rust-Bibliothek und als Pakete für den Browser, alle unter der MIT-Lizenz.

Auf dieser Seite installieren Sie das Kommandozeilenprogramm `bluefox` und wenden es dann auf ein erstes Dokument an, was etwa eine Minute dauert. Die Befehle legen eine leere Datei an und listen ihre Absätze und Tabellen auf. Danach wandeln sie die Datei in PDF und PNG um und prüfen ihre Struktur. Eine Tabelle weiter unten führt für jede andere Art, Bluefox zu nutzen, zur passenden Anleitung.

## CLI installieren

Wählen Sie Ihre Plattform oder Ihren Paketmanager:

### macOS & Linux

```sh
curl -LsSf https://github.com/osspakistan/bluefox | sh
```

### Windows (PowerShell)

```powershell
iex (irm https://github.com/osspakistan/bluefox)
```

### Rust (`cargo-binstall` oder `cargo`)

```sh
cargo binstall bluefox-cli
# oder aus dem Quellcode kompilieren:
cargo install bluefox-cli
```

## Ihre ersten 60 Sekunden

Erstellen Sie ein leeres Dokument, lesen Sie seine Blockadressen aus, konvertieren Sie es in PDF und PNG und validieren Sie die Struktur:

```sh
# 1. Leere .docx-Datei erstellen
bluefox new report.docx --page letter

# 2. Absätze und Tabellen mit ihren Adressen auflisten (p1, t1/r1/c1/p1, ...)
bluefox read report.docx

# 3. Als PDF oder Seiten-PNGs rendern
bluefox convert report.docx --to pdf --outdir out
bluefox convert report.docx --to png --pages 1 --dpi 144 --outdir out

# 4. OOXML-Struktur und Referenzen validieren
bluefox check report.docx
```

## Integration auswählen

| Schnittstelle             | Paket / Befehl                                         | Am besten geeignet für                                                                |
| ------------------------- | ------------------------------------------------------ | ------------------------------------------------------------------------------------- |
| **CLI**                   | `bluefox`                                              | `.docx` in PDF/PNG konvertieren, skriptgesteuerte Bearbeitung, visuelle Diffs, CI-Prüfung |
| **Coding-Agenten (MCP)**  | `bluefox mcp --allow .`                                | Strukturierte Word-Lese-, Bearbeitungs- und Render-Tools für Claude Code, Cursor oder Codex |
| **Rust-Bibliothek**       | `cargo add bluefox`                                   | Layout, PDF-Export und DOCX-Bearbeitung direkt in Rust-Dienste einbetten              |
| **Browser & React**       | `@bluefox/docs-react`, `@bluefox/core`               | `.docx`-Dateien lokal im Browser mit WebAssembly rendern                              |
| **Funktionsmatrix**       | [Funktionsübersicht](https://github.com/osspakistan/bluefox) | Genaue Unterstützung von Word-Funktionen, Diagrammen, Formeln und Schriftsystemen prüfen |

## Mit Microsoft Word vergleichen

Möchten Sie prüfen, wie Bluefox eine bestimmte `.docx`-Datei im Vergleich zu Microsoft Word für Windows rendert? Laden Sie sie in [Fidelity Check](https://github.com/osspakistan/bluefox) hoch, um einen pixelgenauen Seitenvergleich nebeneinander zu sehen, oder testen Sie das lokale Rendering direkt im Browser mit [Bluefox Docs](https://github.com/osspakistan/bluefox).
