/// <reference types="vite/client" />
import type { DetailedHTMLProps, HTMLAttributes } from "react";
import type { DocsChrome, BluefoxDocsElement } from "@bluefox/docs";

declare module "react" {
  namespace JSX {
    interface IntrinsicElements {
      "bluefox-docs": DetailedHTMLProps<
        HTMLAttributes<BluefoxDocsElement>,
        BluefoxDocsElement
      > & {
        chrome?: DocsChrome;
        locale?: string;
        zoom?: string;
        target?: string;
        module?: string;
        wasm?: string;
        dictionaries?: string;
        "read-only"?: string;
        "outline-button"?: string;
        "print-copies"?: string;
      };
    }
  }
}
