# Numera changelog

## 0.2.0 · December 30, 2026 · local working build

Rule set `1.1.0` adds mathematical notation and separate language registries. No release has been published.

- Made LaTeX and Presentation MathML primary mathematical formats for ten classes. Both representations accompany the reading. Direct format conversion and exact evaluation use the same expression tree. The reference suite now covers 239 combinations.
- Added a native formula preview, reversible syntax switching, markup copying and independently saved interface language and theme settings.
- Separated registered reading packs from interface translations. Included English, Russian and Simplified Chinese messages for the desktop app, CLI and application diagnostics. Added request-level `ui_language` and HTTP language negotiation.
- Added a compile-time demonstration of a partial reading pack and build-time validation of translation catalogs. Documented [language extension](Docs/languages.md).
- Translated the project documentation and the original specification into English. Retained language-specific dictionaries, examples and test data.
- Prepared [GitHub workflows](Docs/ci.md) for native builds, checks on fresh runners, tagged delivery and weekly revalidation of rolling runner images. Configured Dependabot updates for Actions and Rust dependencies.
- Moved Linux screen reader support to zbus 6, removing three unmaintained dependencies. CI now treats RustSec warnings as errors and checks the accessibility dependencies in the Linux package.

## 0.1.0 · December 30, 2026

Initial working build for [catalog review](Docs/catalog-v1.md), using rules `1.0.0`. Catalog approval and v1 publication remained pending.

- Added `ru-RU`, `en-US` and `zh-CN`. The 16 classes covered 179 combinations of language, form and direction. See `tests/fixtures/golden.tsv` for examples and source keys.
- Separated source and value readings for integers and decimals. Added `shortest` and `fixed` for binary inputs, exact typed JSON parsing and a regression test for a one-bit difference.
- Implemented Russian declension, noun agreement, collectives and ordinal suffixes. The nonstandard long `4-ый` is a compatibility form. Masculine nominative defaults to `4-й`. Accusative readings distinguish “двух котов” and “двадцать два кота”.
- Added the English short scale, tens hyphens, and written and alphanumeric ordinals. Chose Simplified Chinese, `零` for zero and `万亿` for trillion, with context-sensitive `二` and `两`.
- Added Gregorian dates, times and offsets, four currencies, 17 simple and compound units, codes and variable names. Ambiguous dates, fractions, names and Chinese unit boundaries produce candidates.
- Added expression trees for text formulas, superscripts and a documented LaTeX subset. Separated reading from exact rational evaluation.
- Connected the Rust API, CLI with JSON Lines, HTTP API with JSON Schema and eframe desktop application to one core. Added persistent system, light and dark themes.
- Documented [request limits](Docs/catalog-v1.md), [sources](Docs/sources-v1.md) and [verification results](Docs/acceptance.md).

Grammar changes require a rule version update, source register review and reference checks. Interface-only changes can update the package version independently.
