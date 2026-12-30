# Adding a language

Numera has two independent language choices. The reading pack supplies grammar, vocabulary and examples. The interface catalog supplies commands, field labels, explanations and diagnostics. Both ship inside the binary and work offline. Changing either one requires rebuilding.

| Setting | Rust | JSON | Example |
| --- | --- | --- | --- |
| Reading | `Locale` | `locale` | `ru-RU` reads 2 as “два” |
| Interface | `UiLanguage` | `ui_language` | `en-US` explains missing grammatical information in English |

Use `numera catalog` to enumerate `languages`, `ui_languages` and `entries`. A choice in one list does not require the same choice in the other list. Use [BCP 47 language tags](https://www.rfc-editor.org/rfc/rfc5646.html). Explicit API identifiers use the exact registered spelling.

## Add a translation

1. Copy [en-US.lang](../locales/en-US.lang) to `locales/<tag>.lang`. Use UTF-8. Set `native_name` to the language's own name.
2. Translate the value after the first ` = ` on each line. Keep each key exactly once. Use `\n` for a line break. Blank lines and lines beginning with `#` are ignored. Preserve literal CLI options, field names, JSON tokens and mathematical commands.
3. Preserve the set of numbered placeholders. Slots start at `{0}` and may be reordered or repeated. Each slot contains one argument. Braces are reserved for these slots. For a new message add a lowercase, underscore-separated key to the English catalog and supply the matching translation in every other catalog.
4. Run `cargo test --locked --all-features`. [The generator](../build_support/messages.rs) discovers catalog files, compares keys and placeholders, generates typed accessors and registers each language for the CLI, desktop selector, schema and JSON API. A missing, extra, duplicate or empty key breaks the build. No handwritten language enum is needed.
5. Check menu width, line wrapping, clipboard labels and font coverage in both themes. Scripts outside the existing font set may require additional fonts or shaping support. Test a valid reading, a clarification, an ambiguous input and a diagnostic.

Application code calls `crate::tr().empty_input()` or a typed method such as `crate::tr().resource_limit(field)`. Keep API field names, enum variants, error codes, rule IDs and JSON keys stable. Native vocabulary, examples, grammar fixtures and translations intentionally use the relevant language. Operating system errors can include technical details in the system locale.

The desktop app restores a saved UI language, then tries the [system locale](https://docs.rs/sys-locale/latest/sys_locale/fn.get_locale.html), then English. CLI users can select `--ui-language`. HTTP supports [Accept-Language](https://www.rfc-editor.org/rfc/rfc9110.html#name-accept-language). A valid explicit request value takes precedence. System and header matching try the exact tag and then a matching primary language. The library defaults to English. `UiLanguage::with_current` restores the previous language when a synchronous call exits or unwinds. Pass `Request.ui_language` explicitly to worker threads and asynchronous tasks.

## Add a reading pack

Start with the complete [test pack](../src/languages/demo.rs) or an existing [English](../src/languages/en.rs), [Russian](../src/languages/ru.rs) or [Chinese](../src/languages/zh.rs) implementation. The private-use `qaa` fixture exists only in unit tests. It uses a one-digit vocabulary, shares the math parser, registers a custom field, allows forward-only code reading and omits unsupported classes. The [registry tests](../src/languages/tests.rs) exercise this path.

1. Create `src/languages/<module>.rs`. Give it a `pub(super) static PACK: Pack`. Add one row inside `languages!` in [the registry](../src/languages/mod.rs). For example, a French module named `fr.rs` would use `Fr => "fr-FR", fr;`. The macro generates the wire identifier, parsing, enumeration, schema variant and pack lookup.
2. Supply `Numbers` with ten distinct digit names, signs, separators, spacing, optional telephone pronunciation, normalization and cardinal reading and parsing functions. Set `max_digits` to the supported significant integer width, from 1 through 38. Verify named scales, zero, signs, leading zeros and fractional precision. The engine handles up to 1024 literal digits independently of named scales.
3. Supply `Alphabet` and `Math` with letter names, operators, functions, parentheses and templates. Roots and fractions use three text fragments around two operands. `radicand_first` and `denominator_first` control operand order. Provide all 31 Greek base and variant names and the mathematical terms in [math.rs](../src/languages/math.rs). Choose distinct closing phrases for nested operators. Exercise the same normalization in reading and reverse parsing tests, including connected Chinese-style text if the language omits spaces.
4. Define `Rules.forms` for each class and direction. An empty list disables that conversion. A nonempty list starts with `Form::Words`. The parse list must be a subset of the render list. Register `Form::Latex`, `Form::Mathml`, `Form::ContentMathml` and `Form::Unicode` only on supported mathematical classes. Provide an example for each enabled direction. The CLI, GUI, catalog and schemas all use this registry.
5. Define `Rules.fields` to return the accepted context keys, allowed values, localized reasons and examples. Add labels for custom keys in [the UI map](../src/gui/labels.rs) and translation catalogs. Unknown context keys are rejected.
6. Implement `Rules.convert` for the new grammar. `engine::shared_dispatch` provides common paths for integers, decimals, ratios, powers, scientific notation, codes, identifiers and expressions. Supply custom handling for other classes or language-specific morphology. Use `regional: None` for a new independent grammar. The three existing regional families have specialized agreement, date, time, currency and unit logic. For measurement support, add localized names and inflections to the [unit table](../src/measure/units.tsv), [prefixes](../src/measure/prefixes.tsv), `Unit::label`, morphology and search. [Technical text](../src/text.rs) reuses the number and alphabet data plus localized phrases for dimensions, slashes and number signs. Check the [dictionary generator](../examples/units.rs) when changing the installed languages. An unregistered language never inherits an unrelated language's rules.
7. Add a column named with the new tag before `references` in [golden.tsv](../tests/fixtures/golden.tsv). Put an em dash in unused cells. Add rows when the new grammar needs its own examples. Add a matching column to [spoken_eval.tsv](../tests/fixtures/spoken_eval.tsv) for spoken formulas if evaluation is enabled. Check [notation.tsv](../tests/fixtures/notation.tsv), add source keys in [the register](sources-v1.md) and update the [matrix](catalog-v1.md) and rule version. The tests compare the set of verified combinations against the advertised catalog. Add language-specific negative cases and tests for ambiguities, direction changes and boundaries.

## Recheck the build

```sh
cargo test --locked --no-default-features
cargo test --locked --all-features
cargo build --locked --bin numera
cargo run --locked -- catalog
cargo run --locked -- schema
python scripts/validate_schemas.py
```

The last command needs `jsonschema>=4.23,<5`. The [CI guide](ci.md) covers installation and release builds. The schema and catalog must each fit the HTTP response limit. A substantial expansion should review shared definitions and response sizes before adding more full grammars.
