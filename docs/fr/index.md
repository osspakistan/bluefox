---
slug: ""
title: "Démarrage rapide"
description: "Installez Bluefox et convertissez, inspectez ou modifiez votre premier document Microsoft Word (.docx) en moins d'une minute."
section: "Démarrage"
order: 1
---

Bluefox est un moteur de mise en page gratuit et open source pour les documents Microsoft Word (`.docx`). Il modifie les fichiers Word et dessine leurs pages avec les mêmes retours à la ligne et sauts de page que Word pour Windows, sur une machine qui n'a ni Word ni Windows. Il existe sous forme d'outil en ligne de commande, de serveur MCP pour les agents de code, de bibliothèque Rust et de paquets pour le navigateur, tous sous licence MIT.

Sur cette page, vous installez l'outil en ligne de commande, `bluefox`, puis vous l'utilisez sur un premier document, ce qui prend environ une minute. Les commandes créent un fichier vide et listent ses paragraphes et ses tableaux. Elles convertissent ensuite le fichier en PDF et en PNG et vérifient sa structure. Un tableau plus bas mène au guide de chacune des autres façons d'utiliser Bluefox.

## Installer la CLI

Choisissez votre plateforme ou votre gestionnaire de paquets :

### macOS & Linux

```sh
curl -LsSf https://github.com/osspakistan/bluefox | sh
```

### Windows (PowerShell)

```powershell
iex (irm https://github.com/osspakistan/bluefox)
```

### Rust (`cargo-binstall` ou `cargo`)

```sh
cargo binstall bluefox-cli
# ou compiler depuis les sources :
cargo install bluefox-cli
```

## Vos 60 premières secondes

Créez un document vierge, lisez ses adresses de bloc, convertissez-le en PDF et en PNG, puis vérifiez sa structure :

```sh
# 1. Créer un fichier .docx vierge
bluefox new report.docx --page letter

# 2. Lister les paragraphes et tableaux avec leurs adresses (p1, t1/r1/c1/p1, ...)
bluefox read report.docx

# 3. Exporter en PDF ou en PNG par page
bluefox convert report.docx --to pdf --outdir out
bluefox convert report.docx --to png --pages 1 --dpi 144 --outdir out

# 4. Valider la structure OOXML et les références
bluefox check report.docx
```

## Choisir votre intégration

| Interface                 | Paquet / Commande                                            | Idéal pour                                                                          |
| ------------------------- | ------------------------------------------------------------ | ----------------------------------------------------------------------------------- |
| **CLI**                   | `bluefox`                                                    | Convertir `.docx` en PDF/PNG, éditions scriptées, diffs visuels, validation CI      |
| **Agents de code (MCP)**  | `bluefox mcp --allow .`                                      | Fournir à Claude Code, Cursor ou Codex des outils structurés de lecture, d'édition et de rendu Word |
| **Bibliothèque Rust**     | `cargo add bluefox`                                         | Intégrer la mise en page, l'export PDF et l'édition DOCX directement dans des services Rust |
| **Navigateur & React**    | `@bluefox/docs-react`, `@bluefox/core`                     | Afficher des fichiers `.docx` localement dans le navigateur avec WebAssembly        |
| **Matrice fonctionnelle** | [Couverture des fonctionnalités](https://github.com/osspakistan/bluefox) | Vérifier la prise en charge exacte des fonctions Word, graphiques, équations et écritures |

## Comparer avec Microsoft Word

Vous souhaitez vérifier comment Bluefox rend un fichier `.docx` précis par rapport à Microsoft Word pour Windows ? Déposez-le dans [Fidelity Check](https://github.com/osspakistan/bluefox) pour une comparaison page par page et pixel par pixel côte à côte, ou essayez le rendu local directement dans votre navigateur avec [Bluefox Docs](https://github.com/osspakistan/bluefox).
