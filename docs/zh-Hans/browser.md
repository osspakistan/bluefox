---
slug: "browser"
title: "浏览器与 React"
description: "使用 @bluefox/docs-react、@bluefox/docs 和 @bluefox/core，通过 WebAssembly 在浏览器中直接渲染 Microsoft Word (.docx) 文档。"
section: "SDK"
order: 6
---

Bluefox 的浏览器软件包以 WebAssembly 的形式在用户的浏览器中运行它的引擎。Web 应用可以用它们打开 Word (`.docx`) 文件、绘制页面、搜索内容并导出为 PDF，文件始终不会上传到服务器。本站的 [Word 转 PDF 工具](https://github.com/osspakistan/bluefox) 就是这样工作的。

本页列出各个软件包，并展示完整的 React 查看器和无头 React 组件。接着介绍底层引擎 `@bluefox/core`，最后说明 Vite 和 Content Security Policy 的设置，以及 Bluefox 所需的浏览器。

## 软件包

| 包名 | 用途 |
| --- | --- |
| `@bluefox/docs-react` | 完整的 React 19 查看器（`<DocsApp />`）、可组合原语（`<DocsProvider>`）以及无头组件 `<BluefoxDocs />` |
| `@bluefox/docs` | 与框架无关的 `<bluefox-docs>` Web Component |
| `@bluefox/core` | 底层 WebAssembly 渲染引擎（`Renderer`、Web Worker 客户端、PDF 导出、文本搜索） |

## React 19 完整查看器（`<DocsApp />`）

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

## 无头 React 封装组件（`<BluefoxDocs />`）

嵌入不含菜单或工具栏界面的纯文档画布：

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

## 底层引擎（`@bluefox/core`）

可直接在浏览器或 Node.js 20+ 中使用 `@bluefox/core`，也可通过 `@bluefox/core/worker` 在主线程之外运行：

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

## Vite 打包配置与 CSP 设置

在 `vite.config.ts` 中将 `@bluefox/core` 排除在依赖预构建之外，以便 Vite 保留 `.wasm` 资源 URL：

```ts
export default {
  optimizeDeps: { exclude: ["@bluefox/core"] },
};
```

对于启用严格内容安全策略（CSP）的应用，请添加如下配置：

```text
script-src 'self' 'wasm-unsafe-eval';
worker-src 'self' blob:;
connect-src 'self' https://cdn.compatifont.com;
```

## 浏览器要求

需要支持 WebAssembly SIMD128（Chrome 91+、Firefox 89+、Safari 16.4+、Node.js 20+）。对于手机端或低内存标签页，请使用 `{ limits: "mobile" }` 打开文件，并搭配 `@bluefox/core/worker` 中的 `createRecyclableWorkerRenderer`，以便在文档关闭时将 WebAssembly 内存归还给操作系统。
