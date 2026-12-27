---
slug: "cli"
title: "CLI-Referenz"
description: "Vollständige Referenz zur Bluefox-CLI: Befehle, Blockadressen, Ausgabeformate, Konfiguration und Exit-Codes."
section: "Referenz"
order: 2
---

`bluefox` ist das Kommandozeilenprogramm von Bluefox. Es legt neue Word-Dateien (`.docx`) an, liest und bearbeitet bestehende, wandelt sie in PDF oder PNG um und vergleicht zwei Dateien Seite für Seite. Außerdem prüft es die Struktur einer Datei und zeigt eine lokale Vorschau im Browser, und `bluefox mcp` startet es als MCP-Server für Coding-Agenten. Dieselbe Eingabe ergibt immer dieselbe Ausgabe, daher können Sie es in Skripten und in CI verwenden.

Diese Seite listet jeden Befehl mit Beispielen auf. Danach erklärt sie Blockadressen und die Ausgabeformate und endet mit den Exit-Codes. Eine Blockadresse wie `p12` oder `t2/r4/c1` benennt einen Absatz, eine Tabelle, eine Zeile oder eine Zelle eines Dokuments.

## Befehle

| Befehl                   | Zweck                                                                                    |
| ------------------------ | ---------------------------------------------------------------------------------------- |
| `bluefox new <file>`     | Erstellt ein gültiges leeres `.docx`-Dokument (`--page letter` oder `a4`)                |
| `bluefox read <file>`    | Gibt Absätze und Tabellen mit ihren Blockadressen aus (`--at <addr>`)                    |
| `bluefox edit <file>`    | Wendet eine JSON-Bearbeitungsliste sauber an und erhält unberührtes Paket-XML            |
| `bluefox convert <file>` | Exportiert Seiten als PDF (`--to pdf`) oder PNG (`--to png --dpi 144 --pages 1-3`)       |
| `bluefox diff <a> <b>`   | Rendert beide Dateien und meldet genau die geänderten Seitenbereiche                     |
| `bluefox check <file>`   | Validiert OOXML-Schemas, Beziehungen und Paketintegrität                                 |
| `bluefox config`         | Zeigt aktive Layout-, Drucker-, Zeitzonen- und Schriftarteinstellungen                   |
| `bluefox serve`          | Startet eine lokale Bluefox Docs-Browservorschau für Dokumente auf der Festplatte       |
| `bluefox mcp`            | Stellt `bluefox`-Befehle als Model-Context-Protocol-Tools über stdio bereit              |
| `bluefox skill`          | Gibt die Bluefox-Skill-Anleitung für KI-Coding-Agenten aus oder installiert sie         |
| `bluefox update`         | Prüft auf das neueste veröffentlichte CLI-Release oder installiert es                    |

## Häufige Beispiele

```sh
# Ein gesamtes Dokument in PDF konvertieren
bluefox convert report.docx --to pdf --outdir out

# Seiten 2 bis 4 als PNG mit 144 DPI rendern
bluefox convert report.docx --to png --pages 2-4 --dpi 144 --outdir out

# Nur die zweite Tabelle als JSON ausgeben
bluefox read report.docx --at t2 --format json

# Zwei Versionen visuell vergleichen und mit Exit-Code 1 beenden, falls sich eine Seite unterscheidet
bluefox diff v1.docx v2.docx --outdir diff-out

# Einen Layout-Konfigurationswert für einen einzelnen Lauf überschreiben
bluefox convert report.docx --to pdf --set printer.dots_per_inch=1200
```

## Blockadressen

Jeder Absatz, jede Tabelle, jede Zeile und jede Zelle im Dokumenttext hat eine 1-basierte Adresse:

```text
p12                  12. Absatz im Dokumenttext
t2                   2. Tabelle im Dokumenttext
t2/r4/c1             1. Zelle der 4. Zeile von Tabelle 2
t2/r4/c1/p1          1. Absatz in dieser Zelle
t2/r4/c1/t1/r1/c1/p1 Absatz einer verschachtelten Tabelle in einer Zelle
```

Grammatik:

```text
block = "p" N | "t" N ["/r" N ["/c" N ["/" block]]]
```

Seiten sind bei allen Flags (`--pages 1-3`) und Ausgaben ebenfalls 1-basiert.

## Ausgabeformate (`--format`)

Daten werden immer nach `stdout` geschrieben; Hinweise, Warnungen und Fehler gehen an `stderr`.

| Modus   | Verhalten                                                                                                                                                                                                    |
| ------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `human` | Gut lesbare Zeilen; Standard in interaktiven Terminals                                                                                                                                                       |
| `agent` | Ungekürzte tabulatorgetrennte Werte mit Kopfzeile; wird automatisch gewählt, wenn Agenten-Umgebungsvariablen (`CLAUDECODE`, `CODEX_SANDBOX`, `CURSOR_AGENT`, `GEMINI_CLI`, `AI_AGENT` usw.) gesetzt sind     |
| `json`  | Ein einzelner JSON-Wert auf `stdout`, Warnungen/Fehler als JSON-Zeilen auf `stderr`                                                                                                                          |
| `quiet` | Nur Adressen oder geschriebene Dateipfade, einer pro Zeile, ohne Warnungen                                                                                                                                   |

## Exit-Codes

| Code | Bedeutung                                                                                |
| ---- | ---------------------------------------------------------------------------------------- |
| `0`  | Erfolg                                                                                   |
| `1`  | `diff` hat geänderte, hinzugefügte oder entfernte Seiten gefunden, oder `check` meldete einen Fehler |
| `2`  | Ungültige CLI-Verwendung, ungültiges Flag, ungültiger Seitenbereich oder ungültige Adresse |
| `3`  | Eingabedatei konnte nicht gelesen werden                                                 |
| `4`  | Eingabe ist kein gültiges `.docx`-Paket oder konnte nicht gelayoutet werden              |
| `5`  | Keine Schriftarten in einem Build ohne gebündelte offene Schriften gefunden              |
| `6`  | Ein `--fonts`-Ordner konnte nicht gelesen werden                                         |
| `7`  | Ausgabedatei existiert bereits und `--overwrite` wurde nicht angegeben                   |
| `8`  | Ausgabedatei oder Ausgabeordner konnte nicht geschrieben werden                          |
| `9`  | `--pages` verwies auf eine Seite hinter dem Dokumentende                                 |
| `10` | `--at` nannte eine Blockadresse, die im Dokument nicht vorhanden ist                     |
| `11` | PDF- oder PNG-Rendering fehlgeschlagen                                                   |
| `12` | Layout-Profil oder Schriftarten-Umgebung konnte nicht geladen werden                     |
| `13` | Bearbeitungsliste war kein gültiges JSON oder enthielt eine ungültige Operation          |
| `14` | Bearbeitung konnte nicht angewendet werden oder das Ergebnisdokument ließ sich nicht öffnen |
| `15` | Ein Sicherheitslimit wurde überschritten (zum Beispiel `--dpi` über 600)                 |
| `16` | Angeforderter Pfad lag außerhalb der durch `--allow` freigegebenen Ordner                |
| `17` | Netzwerkanfrage oder Release-Download fehlgeschlagen                                     |
