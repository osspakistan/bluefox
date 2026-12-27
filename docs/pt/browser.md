---
slug: "browser"
title: "Navegador e React"
description: "Renderize documentos do Microsoft Word (.docx) no navegador com WebAssembly usando @bluefox/docs-react, @bluefox/docs e @bluefox/core."
section: "SDKs"
order: 6
---

Os pacotes do Bluefox para o navegador executam o motor dele como WebAssembly no navegador do usuário. Uma aplicação web pode usá-los para abrir arquivos do Word (`.docx`), desenhar suas páginas, pesquisar neles e exportá-los para PDF, e o arquivo nunca é enviado para um servidor. O [conversor de Word para PDF](https://github.com/osspakistan/bluefox) deste site funciona assim.

Esta página lista os pacotes e mostra o visualizador completo em React e o componente React headless. Depois mostra o motor de baixo nível, `@bluefox/core`, e termina com as configurações do Vite e da Content Security Policy e com os navegadores de que o Bluefox precisa.

## Pacotes

| Pacote                 | Finalidade                                                                                                           |
| ---------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `@bluefox/docs-react` | Visualizador completo em React 19 (`<DocsApp />`), primitivas componíveis (`<DocsProvider>`) e `<BluefoxDocs />` headless |
| `@bluefox/docs`       | Web component `<bluefox-docs>` independente de framework                                                            |
| `@bluefox/core`       | Renderizador WebAssembly de baixo nível (`Renderer`, cliente Web Worker, exportação de PDF e busca de texto)         |

## Visualizador completo em React 19 (`<DocsApp />`)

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

## Wrapper React headless (`<BluefoxDocs />`)

Incorpore um canvas de documento sem menus nem barras de ferramentas:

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

## Motor de baixo nível (`@bluefox/core`)

Use `@bluefox/core` diretamente em navegadores ou no Node.js 20+, ou execute-o fora da thread principal com `@bluefox/core/worker`:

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

## Configuração do Vite e CSP

Exclua `@bluefox/core` do pré-empacotamento de dependências no `vite.config.ts` para que o Vite preserve a URL do asset `.wasm`:

```ts
export default {
  optimizeDeps: { exclude: ["@bluefox/core"] },
};
```

Para aplicações que rodam sob uma Content Security Policy estrita:

```text
script-src 'self' 'wasm-unsafe-eval';
worker-src 'self' blob:;
connect-src 'self' https://cdn.compatifont.com;
```

## Requisitos do navegador

Requer WebAssembly SIMD128 (Chrome 91+, Firefox 89+, Safari 16.4+, Node.js 20+). Em celulares ou abas com pouca RAM, abra os arquivos com `{ limits: "mobile" }` e use `createRecyclableWorkerRenderer` de `@bluefox/core/worker` para que a memória WebAssembly seja devolvida ao sistema operacional quando os documentos forem fechados.
