# Numera changelog

## 0.9.1 · December 31, 2026 · local working build

Rule set `1.8.1` keeps the distinction between an explicit function and its mathematical shorthand in Content MathML.

- Restored all 159 named call cases across Russian, English and Simplified Chinese. Standard and Strict Content preserve operator references, explicit application, collection constructors and subscripts through export and re-import.
- Rendered `x_2` as `x₂` in plain and Unicode formula output. Added compact readings for simple subscripts and explicit boundaries for compound indices. Earlier readings with an end marker are still accepted.
- Recognized inline subscripts in sentences and grouped LaTeX math alphabets. Escaped underscores remain part of a name. Evaluation accepts equivalent indexed variable spellings.
- Moved the `x_2` desktop example to the formula editor and added a one-click shortcut from the identifier editor. The literal name example now uses `user_id`.
- Added checks for subscript positions in the desktop preview, nested calls, decimal indices, Strict moment parameters and imported XML without Numera classes.

## 0.9.0 · December 31, 2026 · local working build

Rule set `1.8.0` preserves the decimal separator of each number in a Russian formula in source mode. [Server configuration and administration](Docs/server-ru.md) are available in Russian, English and Simplified Chinese.

- Kept decimal commas, points, signs and trailing zeros through speech, plain notation, LaTeX, Unicode and both MathML variants. Added a fixture with the 83 reported cases. Earlier Russian readings with unnamed fractional scales now imply a comma. Explicit separator words remain available.
- Plain expression output now spells stacked fractions as `frac(a;b)` to retain their structure on re-import. Ordinary division and the numeric fraction type keep their existing notation.
- Preserved the order of factorials, primes, powers and subscripts in repeated conversion. Kept indices inside exponents and distinguished local calls from built-ins with a different number of arguments in Content MathML.
- Improved the wording and reverse parsing of functions, logarithms, derivatives, integrals, intervals and numbered matrix rows. Preserved unnumbered legacy readings.
- Added the desktop Server page and the `numera-http` configuration, validation, token generation and interactive administration commands. Both use the same local JSON profiles, lifecycle and status counters.
- Added HTTPS, client certificate verification, HTTP/2, WebSocket and WSS, JSON-RPC 2.0, JSON Lines batches, gRPC with Protobuf, raw TCP with optional TLS, Unix sockets and Windows named pipes. Limits and authentication are shared across listeners.
- Serialized the macOS release test harness to reduce timing failures under load. Kept the production conversion deadline. Expanded the archive verifier with authenticated requests, mixed decimal spelling and Protobuf contract checks.

## 0.8.0 · December 31, 2026 · local working build

Rule set `1.7.0` updates formula readings in Russian, US English and Simplified Chinese.

- Counted consecutive parentheses, signs and scope endings. A grouped argument retains one audible pair. Repeated differentiation variables keep their multiplicity and order in both the reading and Unicode output.
- Added sentence case, pauses and final punctuation to formula and answer readings. Quoted strings and literal names retain their spelling. Earlier readings remain valid input.
- Improved Russian agreement for roots, limits, inequalities and sets. Added short readings for squares, cubes, simple signed exponents and trigonometric arguments in degrees.
- Kept factorials and other postfix marks attached to the correct operand in spoken powers. Fixed set recognition after inclusion operators and preserved tuple and interval arguments.
- Capitalized generated words at sentence boundaries in technical prose. Fixed a unit parsing error where `2 кг. 3 кг.` could turn the second quantity into an exponent.
- Added inline formula readings in Text. Short equations and expressions enclosed in `$…$` or `\(…\)` share the surrounding sentence's punctuation.

## 0.7.0 · December 30, 2026 · local working build

Rule set `1.6.0` keeps the seven desktop sections and 311 conversion profiles.

- Added Russian phone dictation by groups and a digit-by-digit choice, US English zero and oh, Mandarin 幺 and 一, area codes in parentheses, leading zeros and extensions. The Codes section has a visible Phone switch. Plain numeric codes retain digit readings.
- Added conservative phone detection to prose. Formatted international and domestic numbers and labelled telephone fields can be read in running text.
- Corrected clock readings, especially American time and exact noon and midnight. Accepted single-digit hours, compact AM/PM and short UTC offsets in spoken form. Existing saved readings remain valid.
- Reused the calendar and clock rules in technical prose, including Russian agreement in phrases like “с восьми часов до девятнадцати часов”. Explicit ratios and scales keep their mathematical reading.
- Added standalone currency subunits, qualified US and euro cents, and Chinese readings for amounts below a yuan and whole-yuan amounts with an explicit fraction.
- Preserved amounts, grouping and decimal separators, units and clock settings when changing the reading language. Generated readings can be refreshed without overwriting an edited draft.
- Sized notation and phone selectors against the active font. Verified the Linux DejaVu Sans regression at a width of 924 points. Added tests for wide fonts, reversible readings and the three language packs.

## 0.6.0 · December 30, 2026 · local working build

Rule set `1.5.0` covers 311 combinations across 18 input classes.

- Organized the desktop into Text, Markings, Numbers, Quantities, Date & time, Codes and Formulas. Each type retains its draft during the session. The catalog exposes the same groups.
- Moved factory model readings to `kind=marking`. Migrate `purpose=marking` and model inputs previously sent through `text`, `identifier` or `code`. Use `form=digits` for individual digits.
- Added a local editor for trilingual dictionaries, ordered precedence, templates, unit forms, preview, import and export. The CLI accepts `--dictionary` and the JSON API accepts an inline `dictionaries` array.
- Corrected Russian degree agreement in `α=30°`. Added degree notation and reverse reading in mathematical expressions, with radians for calculations.

## 0.5.0 · December 30, 2026 · local working build

Rule set `1.4.0` covers 305 combinations across 17 input classes.

- Expanded measurements to 2,505 entries and 14,384 accepted spellings for Russian, US English and Simplified Chinese. Added SI and binary prefixes, rates, powers, named multipliers and all 545 OKEI entries plus 52 international entries in its separate Annex A.
- Added the [offline unit dictionary](Docs/units.html), desktop search, `numera units`, `POST /v1/units` and library lookups. The `unit` field accepts expressions, aliases and explicit OKEI codes. This changes the earlier finite enumeration in the request schema.
- Added forward-only `text` for technical prose, Greek letters and model numbers. `ВП14-12М2` now reads as “ВП четырнадцать двенадцать М два”. Numeric codes retain their existing readings. `purpose=marking` selects grouped fields explicitly.
- Added regression tests for every installed spelling and locale, reusable unit context, ambiguous symbols, numeric limits, generated documentation, application controls and transport consistency.

## 0.4.0 · December 30, 2026 · local working build

Rule set `1.3.0` covers 302 language, kind, form and direction combinations.

- Added `content_mathml` to input, conversion, reverse reading and answer export for all ten mathematical classes. The importer supports Content and Strict Content MathML, local references and dictionary symbols. Expanded calculations include statistics, integer and complex arithmetic, functions, sets and lists.
- Added Strict Content MathML export via `context.content_profile` and a localized desktop selector. Presentation and Content input support 2,125 named character references without an external DTD.
- Added user-defined LaTeX commands and environments, optional arguments, scoped definitions and the `context.macros` field. Expansion stays local to the request.
- Added 30 typeset examples to the desktop and [offline guide](Docs/examples.html). Reworked baselines, integral limits, fractions, paired delimiters, matrix layout and preview sizing.
- Rust callers matching `Form`, `Syntax` or `Expr` exhaustively should handle `ContentMathml` in the first two enums and `Text` in the third. `Notation` gains `content_mathml`. JSON requests using existing spellings still work.

## 0.3.0 · December 30, 2026 · local working build

Rule set `1.2.0` covers 272 language, kind, form and direction combinations.

- Added Unicode as a selectable input and output format. Expanded the LaTeX and Presentation MathML grammars, with additional import support for Content MathML.
- Added all Greek letters, indices, integrals, derivatives, limits, sums, products, infinity, sets, quantifiers, vectors, matrices, systems, factorials and binomials. Controlled formula readings round-trip in Russian, US English and Simplified Chinese.
- Added exact, symbolic and approximate evaluation of supported expressions, including readings supplied as input. Use `context.bindings` and `context.variables` for definitions and coordinate order. The API keeps source and answer representations separate.
- Added a formula menu, native mathematical layout and independent copying of source notation, answer notation and the reading. Updated CLI, HTTP schemas, fixtures and documentation.
- Rust clients with exhaustive matches on `Syntax`, `Form` or `Expr` need to account for the new variants. `Notation` gains `unicode` and `Output` gains optional `evaluation`. Existing wire tags for the other forms remain valid.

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
