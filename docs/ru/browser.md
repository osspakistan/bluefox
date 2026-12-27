---
slug: "browser"
title: "Браузер и React"
description: "Отображайте документы Microsoft Word (.docx) прямо в браузере с помощью WebAssembly и пакетов @bluefox/docs-react, @bluefox/docs и @bluefox/core."
section: "SDK"
order: 6
---

Пакеты Bluefox для браузера запускают его движок как WebAssembly в браузере пользователя. Веб-приложение может с их помощью открывать файлы Word (`.docx`), рисовать их страницы, искать по ним и экспортировать их в PDF, и файл никогда не загружается на сервер. [Конвертер Word в PDF](https://github.com/osspakistan/bluefox) на этом сайте работает именно так.

На этой странице перечислены пакеты и показаны полноценный просмотрщик для React и headless-компонент для React. Затем показан низкоуровневый движок `@bluefox/core`, а в конце описаны настройки Vite и Content Security Policy и браузеры, которые нужны Bluefox.

## Пакеты

| Пакет                  | Назначение                                                                                                           |
| ---------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `@bluefox/docs-react` | Полноценный просмотрщик для React 19 (`<DocsApp />`), составные примитивы (`<DocsProvider>`) и headless `<BluefoxDocs />` |
| `@bluefox/docs`       | Независимый от фреймворка веб-компонент `<bluefox-docs>`                                                            |
| `@bluefox/core`       | Низкоуровневый WebAssembly-рендерер (`Renderer`, клиент Web Worker, экспорт в PDF, поиск по тексту)                  |

## Полноценный просмотрщик для React 19 (`<DocsApp />`)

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

## Headless-обёртка для React (`<BluefoxDocs />`)

Встройте холст документа без меню и панелей инструментов:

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

## Низкоуровневый движок (`@bluefox/core`)

Используйте `@bluefox/core` напрямую в браузерах или Node.js 20+, либо запускайте его вне основного потока с помощью `@bluefox/core/worker`:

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

## Настройка сборщика Vite и CSP

Исключите `@bluefox/core` из предварительной сборки зависимостей в `vite.config.ts`, чтобы Vite сохранил URL-адрес ассета `.wasm`:

```ts
export default {
  optimizeDeps: { exclude: ["@bluefox/core"] },
};
```

Для приложений со строгой политикой безопасности контента (Content Security Policy):

```text
script-src 'self' 'wasm-unsafe-eval';
worker-src 'self' blob:;
connect-src 'self' https://cdn.compatifont.com;
```

## Требования к браузеру

Требуется поддержка WebAssembly SIMD128 (Chrome 91+, Firefox 89+, Safari 16.4+, Node.js 20+). Для телефонов или вкладок с ограниченным объёмом оперативной памяти открывайте файлы с параметром `{ limits: "mobile" }` и используйте `createRecyclableWorkerRenderer` из `@bluefox/core/worker`, чтобы память WebAssembly возвращалась операционной системе при закрытии документов.
