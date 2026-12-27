---
slug: "browser"
title: "Navegador y React"
description: "Renderiza documentos de Microsoft Word (.docx) en el navegador con WebAssembly usando @bluefox/docs-react, @bluefox/docs y @bluefox/core."
section: "SDK"
order: 6
---

Los paquetes de Bluefox para el navegador ejecutan su motor como WebAssembly en el navegador del usuario. Una aplicación web puede usarlos para abrir archivos de Word (`.docx`), dibujar sus páginas, buscar en ellos y exportarlos a PDF, y el archivo nunca se sube a un servidor. El [conversor de Word a PDF](https://github.com/osspakistan/bluefox) de este sitio funciona así.

Esta página lista los paquetes y muestra el visor completo para React y el componente de React sin interfaz. Después muestra el motor de bajo nivel, `@bluefox/core`, y termina con los ajustes de Vite y de la Content Security Policy y con los navegadores que necesita Bluefox.

## Paquetes

| Paquete                | Propósito                                                                                                        |
| ---------------------- | ---------------------------------------------------------------------------------------------------------------- |
| `@bluefox/docs-react` | Visor completo para React 19 (`<DocsApp />`), primitivas componibles (`<DocsProvider>`) y `<BluefoxDocs />` sin interfaz |
| `@bluefox/docs`       | Componente web `<bluefox-docs>` independiente de framework                                                      |
| `@bluefox/core`       | Motor de renderizado WebAssembly de bajo nivel (`Renderer`, cliente Web Worker, exportación a PDF y búsqueda de texto) |

## Visor completo para React 19 (`<DocsApp />`)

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

## Envoltorio sin interfaz para React (`<BluefoxDocs />`)

Incrusta un lienzo de documento sin menús ni barras de herramientas:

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

## Motor de bajo nivel (`@bluefox/core`)

Usa `@bluefox/core` directamente en navegadores o en Node.js 20+, o ejecútalo fuera del hilo principal con `@bluefox/core/worker`:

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

## Configuración de Vite y CSP

Excluye `@bluefox/core` del preempaquetado de dependencias en `vite.config.ts` para que Vite conserve la URL del recurso `.wasm`:

```ts
export default {
  optimizeDeps: { exclude: ["@bluefox/core"] },
};
```

Para aplicaciones que se ejecutan bajo una Content Security Policy estricta:

```text
script-src 'self' 'wasm-unsafe-eval';
worker-src 'self' blob:;
connect-src 'self' https://cdn.compatifont.com;
```

## Requisitos del navegador

Requiere WebAssembly SIMD128 (Chrome 91+, Firefox 89+, Safari 16.4+, Node.js 20+). En teléfonos o pestañas con poca memoria RAM, abre los archivos con `{ limits: "mobile" }` y usa `createRecyclableWorkerRenderer` de `@bluefox/core/worker` para que la memoria de WebAssembly se devuelva al sistema operativo al cerrar los documentos.
