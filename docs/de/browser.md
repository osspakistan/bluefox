---
slug: "browser"
title: "Browser & React"
description: "Rendern Sie Microsoft-Word-Dokumente (.docx) per WebAssembly direkt im Browser mit @bluefox/docs-react, @bluefox/docs und @bluefox/core."
section: "SDKs"
order: 6
---

Die Browser-Pakete von Bluefox führen seine Engine als WebAssembly im Browser des Nutzers aus. Eine Webanwendung kann damit Word-Dateien (`.docx`) öffnen, ihre Seiten zeichnen, sie durchsuchen und als PDF exportieren, und die Datei wird nie auf einen Server hochgeladen. Der [Word-zu-PDF-Konverter](https://github.com/osspakistan/bluefox) auf dieser Website arbeitet so.

Diese Seite listet die Pakete auf und zeigt den vollständigen React-Viewer und die Headless-React-Komponente. Danach zeigt sie die Low-Level-Engine `@bluefox/core` und endet mit den Einstellungen für Vite und für die Content Security Policy und mit den Browsern, die Bluefox braucht.

## Pakete

| Paket                  | Zweck                                                                                                                  |
| ---------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| `@bluefox/docs-react` | Vollständiger React-19-Viewer (`<DocsApp />`), kombinierbare Bausteine (`<DocsProvider>`) und Headless-Komponente `<BluefoxDocs />` |
| `@bluefox/docs`       | Framework-unabhängige Web Component `<bluefox-docs>`                                                                  |
| `@bluefox/core`       | Low-Level-WebAssembly-Renderer (`Renderer`, Web-Worker-Client, PDF-Export, Textsuche)                                  |

## Vollständiger React-19-Viewer (`<DocsApp />`)

```sh
npm install @bluefox/docs-react @bluefox/docs @bluefox/core react react-dom
```

```tsx
import { DocsApp } from "@bluefox/docs-react";
import "@bluefox/docs-react/styles.css";

export function ViewerPage() {
  return (
    <div style={{ height: "100dvh" }}>
      <DocsApp syncDocumentTitle />
    </div>
  );
}
```

## Headless-React-Wrapper (`<BluefoxDocs />`)

Betten Sie einen Dokument-Canvas ohne Menüs oder Werkzeugleisten ein:

```tsx
import { BluefoxDocs } from "@bluefox/docs-react";

export function EmbeddedDoc({ file }: { file: File }) {
  return (
    <div style={{ height: "80vh" }}>
      <BluefoxDocs
        source={file}
        zoom="fit-width"
        onPagesChange={({ pageCount, complete }) =>
          console.log(`${pageCount}${complete ? "" : "…"} pages`)
        }
      />
    </div>
  );
}
```

## Low-Level-Engine (`@bluefox/core`)

Nutzen Sie `@bluefox/core` direkt im Browser oder in Node.js 20+, oder führen Sie die Engine mit `@bluefox/core/worker` außerhalb des Main-Threads aus:

```ts
import { init, Renderer, loadFontsFor } from "@bluefox/core";

await init();

const renderer = new Renderer();
await loadFontsFor(renderer, docxBytes, async (family) => {
  return fetchFontFamily(family);
});

using doc = renderer.openDocx(docxBytes);
using page = doc.renderPage(0, 96 * (globalThis.devicePixelRatio ?? 1));
canvasCtx.putImageData(page.toImageData(), 0, 0);

const pdfBytes = doc.writePdf();
```

## Vite-Bundler- & CSP-Konfiguration

Schließen Sie `@bluefox/core` in `vite.config.ts` vom Dependency-Pre-Bundling aus, damit Vite die `.wasm`-Asset-URL beibehält:

```ts
export default {
  optimizeDeps: { exclude: ["@bluefox/core"] },
};
```

Für Anwendungen unter einer strikten Content Security Policy:

```text
script-src 'self' 'wasm-unsafe-eval';
worker-src 'self' blob:;
connect-src 'self' https://cdn.compatifont.com;
```

## Browser-Anforderungen

Erfordert WebAssembly SIMD128 (Chrome 91+, Firefox 89+, Safari 16.4+, Node.js 20+). Auf Smartphones oder in Tabs mit wenig Arbeitsspeicher öffnen Sie Dateien mit `{ limits: "mobile" }` und nutzen `createRecyclableWorkerRenderer` aus `@bluefox/core/worker`, damit WebAssembly-Speicher beim Schließen von Dokumenten an das Betriebssystem zurückgegeben wird.
