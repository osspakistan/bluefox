# @bluefox/locales

Shared BCP-47 locale metadata, a zero-dependency ICU MessageFormat translator, generated TypeScript message-key types, and lazy per-language catalogs for Bluefox (`@bluefox/docs`, `@bluefox/docs-react`, `@bluefox/app`, and the Bluefox editor).

All catalogs are built directly from the single source of truth in the repository root `locales/*.json` directory.

## Usage

```ts
import { createTranslator, matchLanguage } from "@bluefox/locales";

const locale = matchLanguage(navigator.language) ?? "en";
const { default: messages } = await import(`@bluefox/locales/${locale}`);
const t = createTranslator(locale, messages);

t("common.pageOfTotal", { current: 1, total: 12 });
```
