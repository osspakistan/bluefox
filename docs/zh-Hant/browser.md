---
slug: "browser"
title: "瀏覽器與 React"
description: "使用 @bluefox/docs-react、@bluefox/docs 與 @bluefox/core，透過 WebAssembly 直接在瀏覽器中渲染 Microsoft Word (.docx) 文件。"
section: "SDK"
order: 6
---

Bluefox 的瀏覽器套件以 WebAssembly 的形式在使用者的瀏覽器中執行它的引擎。Web 應用程式可以用這些套件開啟 Word (`.docx`) 檔案、繪製頁面、搜尋內容並匯出為 PDF，檔案始終不會上傳到伺服器。本站的 [Word 轉 PDF 工具](https://github.com/osspakistan/bluefox) 就是這樣運作的。

本頁列出各個套件，並展示完整的 React 檢視器與無頭 React 元件。接著介紹底層引擎 `@bluefox/core`，最後說明 Vite 與 Content Security Policy 的設定，以及 Bluefox 需要的瀏覽器。

## 套件

| 套件 | 用途 |
| --- | --- |
| `@bluefox/docs-react` | 完整的 React 19 檢視器（`<DocsApp />`）、可組合基本元件（`<DocsProvider>`）以及無頭元件 `<BluefoxDocs />` |
| `@bluefox/docs` | 不限框架的 `<bluefox-docs>` Web Component |
| `@bluefox/core` | 底層 WebAssembly 渲染引擎（`Renderer`、Web Worker 用戶端、PDF 匯出、文字搜尋） |

## React 19 完整檢視器（`<DocsApp />`）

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

## 無頭 React 包裝元件（`<BluefoxDocs />`）

嵌入不含選單或工具列介面的純文件畫布：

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

## 底層引擎（`@bluefox/core`）

可直接在瀏覽器或 Node.js 20+ 中使用 `@bluefox/core`，或透過 `@bluefox/core/worker` 於主執行緒之外執行：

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

## Vite 打包設定與 CSP 組態

請在 `vite.config.ts` 中將 `@bluefox/core` 排除於相依套件預先打包之外，讓 Vite 保留 `.wasm` 資源 URL：

```ts
export default {
  optimizeDeps: { exclude: ["@bluefox/core"] },
};
```

針對啟用嚴格內容安全政策（CSP）的應用程式，請加入以下設定：

```text
script-src 'self' 'wasm-unsafe-eval';
worker-src 'self' blob:;
connect-src 'self' https://cdn.compatifont.com;
```

## 瀏覽器需求

需要支援 WebAssembly SIMD128（Chrome 91+、Firefox 89+、Safari 16.4+、Node.js 20+）。針對手機或低記憶體分頁，請以 `{ limits: "mobile" }` 開啟檔案，並使用 `@bluefox/core/worker` 的 `createRecyclableWorkerRenderer`，讓文件關閉時可將 WebAssembly 記憶體歸還給作業系統。
