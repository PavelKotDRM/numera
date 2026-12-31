# Verification of Numera 0.9.1

December 31, 2026 · rule set `1.8.1` · Rust 1.101.0.

## Content MathML and indices

- The [original cases](../tests/fixtures/content_named_calls.tsv) cover 53 spellings in Russian, English and Simplified Chinese. All 159 recovered the same expression tree, value, reading and notation after XML export and import for each Content profile and each of the `source` and `value` modes. Parsing the spoken form also produced the expected XML. [Reader and writer tests](../tests/content_mathml.rs) cover edited XML, unknown dictionaries, ordinary unmarked operators, local calls and explicit arguments.
- The [LaTeX tests](../tests/notation.rs) cover `x_2`, `x_{2}`, math alphabets, compound indices and escaped underscores. The [desktop tests](../src/gui/tests.rs) measure the positions of the base, subscript and exponent in egui frames, switch between five representations and exercise the shortcut from a literal identifier in each UI language. The [Russian examples](math-ru.md#как-ввести-нижний-индекс) are checked in both directions.
- All [83 decimal comma examples](../tests/fixtures/formula_decimal_commas.tsv) kept the original number literals in speech and all five written representations. Decimal indices also preserve the distinction between `x_{1{,}20}` and `x_{1,20}`.
- Two supplementary CLI runs produced 23,830 and 38,979 readable formulas. Every reading recovered its original tree. Re-importing plain text, LaTeX, Unicode, Presentation MathML and Content MathML gave 314,045 matching trees. Additional combinations of indices, operators, function heads and constructors gave 55,657 and 106,281 successful re-imports across spoken and written formats. These figures count successful input parses and exclude rejected inputs.
- The [schema check](../scripts/validate_mathml.ps1) passed for 2,428 exports and 60 displayed formulas using the [W3C MathML 3 schemas](https://www.w3.org/Math/XMLSchema/mathml3/).

## Local checks

| Check | Result |
| --- | --- |
| Windows x64 | 268 tests passed in both debug and static CRT release builds, including 29 GUI tests. The release run used `PROPTEST_CASES=20000`. |
| Technical text | All 15 tests passed in 40 fresh serial processes and 40 fresh parallel processes on Windows, for 1,200 successful checks. |
| Core library | 210 tests passed with no default features in release mode. The packaged source was also extracted and tested independently. |
| Linux x64 | 265 tests passed in Ubuntu 24.04 with `PROPTEST_CASES=1024`. The isolated run also checked the CLI examples, token and socket permissions, and socket cleanup on shutdown. |
| Cross-platform output | All 4,102 JSON Lines responses for 586 inputs matched byte for byte between Windows and Linux. Each input was rendered, recovered from speech and re-imported from five written formats. |
| macOS ARM64 | Cross-compilation checks passed for all targets and features. The local run did not execute a macOS binary or a hosted workflow. |
| Server | Authenticated JSON Lines and JSON-RPC batches matched the CLI on 348 source requests and 342 XML imports per route. A separate gRPC client recovered 12 indexed and named expressions over HTTP/2 with TLS. HTTPS checks covered TLS 1.2 and 1.3. |
| API schemas | The Draft 2020-12 validator accepted 771 valid requests, rejected 38 invalid requests and checked 809 replies. |
| Project checks | Formatting, Clippy with warnings denied, separate CLI, GUI and HTTP builds, rustdoc, both generated galleries, 7 Python tests and all 2,125 named character references passed. |

The distinction between two spellings of a native operator depends on the [class attributes](notation-v1.md#content-export-profiles) in newly generated XML. Old or edited XML without that distinction follows the ordinary Content interpretation.

---

# Archived verification of Numera 0.9.0

December 31, 2026 · rule set `1.8.0` · Rust 1.101.0.

## Formula readings

The [83 source cases](../tests/fixtures/formula_decimal_commas.tsv) that lost their decimal commas in version 0.8.0 now recover the original expression trees. The [regression test](../tests/formula_reading.rs) checks the spoken round trip and re-imports plain text, LaTeX, Unicode, Presentation MathML and Content MathML. A [randomized property](../tests/properties.rs) also exercises mixed decimal spellings. Earlier readings that did not distinguish a point from a comma cannot reveal the original spelling. The [Russian guide](math-ru.md) explains the choices for source and value mode.

Two supplementary CLI sweeps generated 25,719 and 41,814 inputs across the three languages, including intentionally invalid combinations. For all 23,830 and 38,979 successful readings, parsing the words recovered the original expression tree, including every numeric literal. No separator normalization was used for comparison.

Re-importing the five written representations of those 62,809 expressions yielded 314,045 successful parses. Plain text, LaTeX, Unicode and Presentation MathML preserved all trees. In 159 Content MathML cases, the semantic representation normalized a named construct, for example `subset(x,y)` to `x⊆y`, `grad(x)` to `∇{x}` or `transpose(x)` to `x^T`. All 159 were independent of decimal punctuation. Use the original source or the AST when an alias itself matters. [Notation details](notation-v1.md) and [boundary tests](../tests/notation.rs) cover grouped exponents, postfix operators and nested collections.

## Server and administration

The [server tests](../tests/server.rs) exercise HTTP/1.1 and HTTP/2, HTTPS, client certificates, WS and WSS, REST, JSON-RPC, JSON Lines, gRPC, raw TCP, TLS and local IPC. They check shared quotas, malformed requests, authentication, disabled routes, listener cleanup and rollback after a failed restart. The [console tests](../tests/server_cli.rs) check configuration files, localized help, credential handling and live edits. GUI tests cover switching workspaces, editing, validation, rollback, applying changes, stopping and keeping file credentials out of the editor.

An independent Python client generated bindings from [numera.proto](../api/numera.proto) and called all five methods with grpcio 1.86.1 over TLS. REST and JSON-RPC were exercised over TLS 1.2 and 1.3, and JSON Lines over TCP with TLS. The [Russian server guide](server-ru.md) includes setup and examples.

## Local checks

| Check | Result |
| --- | --- |
| Windows x64 | 259 tests passed in debug, serial release and static-CRT release builds. The static release and the standalone library release (203 tests) each ran 20,000 cases per property across 22 properties. |
| Linux x64 | Cross-built binaries ran on Ubuntu 24.04 in a local container without external networking. All 256 tests in 30 test executables passed with 1,024 cases per property. The CLI completed all 52 samples. The service and console both cleaned up their Unix sockets on SIGTERM. The token file and socket had mode `0600`. |
| Desktop | Windows screenshots were checked for all three languages. The Linux tests exercised synthetic GUI frames. Native macOS windows and the Linux AT-SPI session were not checked locally. |
| Validation | Draft 2020-12 JSON Schemas covered 771 valid requests, 38 expected rejections and 809 replies. The [MathML validator](../scripts/validate_mathml.ps1) checked 1,732 exports in both profiles and 60 displayed formulas against the [W3C MathML 3 schemas](https://www.w3.org/Math/XMLSchema/mathml3/). |
| Tooling | Formatting, Clippy with warnings denied, independent CLI, GUI and HTTP builds, API documentation, generated galleries, XML entities and seven Python tooling tests passed. Cargo Audit checked 524 locked dependencies against 1,712 RustSec advisories with no findings. |

The [macOS release job](../scripts/ci_build.py) now runs the Rust test harness serially. [Workflow tests](../scripts/test_ci_build.py) check the flags for both Apple architectures and the other hosts. The 250 ms conversion deadline and the test assertions remain in force. In 80 fresh Windows processes, 40 serial and 40 parallel, all 1,120 technical text checks passed. A cross-check of all targets for Apple Silicon succeeded. A native macOS run on the hosted runner is still required to confirm the timing fix.

---

# Archived verification of Numera 0.8.0

December 31, 2026 · rule set `1.7.0` · Rust 1.101.0 · Windows x64.

The [Russian formula guide](math-ru.md) shows the new readings. The [offline gallery](examples.html) uses the same renderer as the desktop app. The [regression tests](../tests/formula_reading.rs) cover adjacent signs, nested delimiters, primes, derivatives, operator scope and earlier saved readings.

| Check | Result |
| --- | --- |
| Rust suites | The full suite passed 231 tests in both debug and static-CRT release builds. The standalone library release passed 193 tests. Each release run used 20,000 cases per property across 21 properties. |
| Readings | Two supplementary CLI runs compared the expression trees recovered from 23,830 and 38,979 generated readings across Russian, US English and Simplified Chinese. All structures and values matched. In 83 examples the recovered number used a decimal point in place of a comma. The original source remained available. |
| Examples and interface | Verified all 90 gallery readings and their inverse parses, along with the Russian guide examples. The 26 automated desktop tests exercised the interface with synthetic egui frames, including language changes, reading, evaluation and copying. Both generated HTML pages passed their consistency checks. |
| API and tooling | Validated 768 accepted requests, 38 expected rejections and all 806 responses. Formatting, Clippy with and without optional features, documentation with warnings treated as errors and five Python verification tests passed. |
| Timing | Over 103,600 warm core conversions, the median was 3.4 μs and the 99th percentile was 39.0 μs. The 99th percentile for 4,500 large cases was 215.1 μs. |

The Windows x64 and source archives are local, unsigned builds. The package check covers internal hashes, 52 JSON Lines examples, command-line and loopback HTTP output, and a spoken round trip for `x--1/2`. This verification used automated desktop tests on Windows. The earlier Linux and macOS results below apply to earlier versions.

---

# Archived verification of Numera 0.7.0

December 30, 2026 · rule set `1.6.0` · Rust 1.101.0 · Windows x64 and Ubuntu 24.04 x64.

The [telephone guide](phones-ru.md) shows the spoken forms and round trips. The [coverage matrix](catalog-v1.md) and [language references](sources-v1.md) document the 18 input types across seven sections. In **Codes** choose **Phone** to dictate an unformatted number. In prose, an unlabelled integer remains an integer.

## Local checks for 0.7.0

| Check | Result |
| --- | --- |
| Release tests | Windows x64 with the static CRT and native Ubuntu x64 each passed 220 tests with all features. The standalone library suite passed 182 tests. Windows used 20,000 cases per property across 21 properties, including phone numbers, calendar fields in prose, grammar, arithmetic and mathematical notation |
| Width regression | Reproduced the previous Russian integer footer at x = 943.2 on a 924-point viewport using DejaVu Sans. Measuring the controls against the active font moved the right edge to 888.0, leaving the intended 36-point margin. The original boundary assertion remains in force in `gui::tests::quick_examples_and_navigation_fit_all_three_interfaces`. A separate wide-font test exercises the notation and phone selectors across three interface languages |
| Phone dictation | Tested grouping, international and trunk prefixes, area codes, leading zeros, extensions, alternatives, invalid input and unlabelled numbers in prose. An independent set of 12,000 CLI checks compared readings and recovered numbers for all triples 000–999 and pairs 00–99, across three languages and three layouts |
| Language and agreement | Changed the reading language on examples of all 18 types. Verified preservation of amounts, currencies, significant zeros, decimal separators, Russian case and gender, units, clock preferences, time zones, bindings, edited drafts and original input on return |
| Date, time and money | Round-tripped 8,640 minute readings across the 12- and 24-hour clocks in three languages. Exercised 2,400 combinations of 100 minor-unit amounts, two whole amounts, four currencies and three languages. Checked noon, midnight, offsets, Russian date inflection, scales, and both readings of 2 in Chinese |
| Interfaces | Checked the live Windows desktop with a separate dictionary directory, including the initial angle, the same phone number in both directions across languages, rubles and kopecks, number formats and formula previews. Started the Linux desktop under Xvfb and verified that AT-SPI exposed all seven sections, the dictionary editor entry point and JSON |
| Schemas | Draft 2020-12 validation passed for 765 valid requests, 38 expected rejections and 803 replies. The shared catalog has 241 forward and 70 reverse profiles |
| Reference material | Reproduced the offline gallery of 30 formulas and the dictionary of 2,505 units, 14,384 spellings and 597 OKEI codes. The MathML 3 schemas accepted 1,376 exported expressions and 60 formula displays |
| Quality | Passed formatting, Clippy with and without default features, documentation with warnings treated as errors, isolated builds of the CLI, HTTP and GUI features, five Python verification tests and 2,125 named character references. The offline audit checked 434 dependencies against 1,711 cached advisories |
| Local packages | Checked the internal hashes of all three packages. Tested CLI and HTTP on Windows and Linux including all 52 JSON Lines examples, 18 guide commands on Windows, the extracted source tree and both generated HTML pages |

The local packages are unsigned. The Linux package was cross-compiled and tested separately on Ubuntu. The native Ubuntu build also ran `cargo test --release --locked --all-features` through the [CI script](ci.md). The Apple Silicon target passed type checking only. No macOS build was linked or launched, and no workflow or release was published to GitHub.

---

# Archived verification of Numera 0.6.0

December 30, 2026 · rule set `1.5.0` · Windows x64, MSVC · Rust 1.101.0.

The [seven desktop sections](units-ru.md#выбор-режима) cover all 18 input types. Text keeps `ВП14-12М2` intact. Markings reads it as “ВП четырнадцать двенадцать М два” with the built-in rules. The [example dictionary](../examples/dictionaries.json) is optional.

## Local checks for 0.6.0

| Check | Result |
| --- | --- |
| Rust suites | 199 tests passed with all features and 167 without default features. The CLI, HTTP service and GUI also compiled individually |
| Optimized Windows x64 | 199 passed with the static CRT. The 19 property tests used `PROPTEST_CASES=20000` for 380,000 generated cases, including angular equations, grouped markings and dictionary templates |
| Navigation | Exercised all seven sections and their examples in Russian, English and Chinese. Checked widths from 520 to 1,110 points, restoration of drafts and validation errors, reading language, direction, syntax, context, scientific notation and the formula gallery |
| Text and models | Verified separate scopes for numeric codes, mathematical names, prose and factory models. Checked spaced fields, Greek indices, leading zeros, dotted numbers, dashes, adjoining quantities and Cyrillic headings. A 16,371-byte sample preserved all 321 CRLF lines and the exact source in both readers across three languages |
| [User dictionaries](dictionaries-ru.md) | Tested create, edit, rename, search, preview, enable, precedence, delete, import, export, persistence, invalid changes and conflicting writes. A factory override cannot shadow a term or unit in Text. Local dictionaries stay outside copied request JSON |
| Angles | Verified “альфа равна тридцати градусам” in prose and formulas. Read degrees in all three languages, parsed the readings back to expressions and checked LaTeX, Unicode, Presentation MathML and Content MathML round trips. Evaluated `sin(30°)` to within 10⁻¹⁰ of 0.5 |
| Catalog and schema | 241 forward and 70 reverse profiles. Independent Draft 2020-12 validation passed for 593 valid requests, 38 expected rejections and 631 responses |
| Formula and unit data | The [W3C MathML 3 XSD](https://www.w3.org/Math/XMLSchema/mathml3/) accepted 1,376 exports and 60 formula displays. The two offline pages reproduced from source. Unit tests cover 2,505 entries, 14,384 spellings and 597 OKEI codes |
| Windows desktop | Opened a test copy using isolated dictionaries. Checked the default angle, model readings with and without the example, grouped and digit-by-digit reading, phone numbers, switching sections and restoring a saved library. Visually inspected fractions, exponents, integrals, derivatives, macro and Content MathML examples |
| Archives | Verified internal hashes in both binary packages and the source ZIP. Exercised the packaged Windows CLI and HTTP service, all 46 JSON Lines queries and 13 commands from the Russian guides. The extracted source passed the no-default-features tests and both HTML checks |
| Quality | Formatting, Clippy, rustdoc with warnings treated as errors, five Python verification tests and 2,125 named character references passed. An offline Cargo audit checked 434 dependencies against 1,711 cached advisories |
| Targets | Built all three executables for Windows x64 and cross-compiled all three for Linux x64. Linux x64 and Apple Silicon passed `cargo check --all-targets --all-features` |

These local builds are unsigned. Linux execution and AT-SPI, macOS linking and execution remain unverified for this version. No remote build or publication was performed. See [CI instructions](ci.md) for reproduction steps.

---

# Archived verification of Numera 0.5.0

December 30, 2026 · rule set `1.4.0` · Windows x64, MSVC · Rust 1.101.0.

This build adds the [measurement dictionary](units.html) and readings of [technical prose and model numbers](units-ru.md) in Russian, US English and Simplified Chinese. It includes the [formula gallery](examples.html), both Content MathML profiles and local LaTeX macros.

## Local checks for 0.5.0

| Check | Result |
| --- | --- |
| Rust suites | 171 passed with all features and 148 without default features. CLI, HTTP and GUI passed separate compilation checks |
| Optimized Windows x64 | 171 passed with the static CRT. The 17 property tests used `PROPTEST_CASES=20000` for 340,000 generated cases, including alphanumeric fields and unit round trips |
| Measurements | [Dictionary tests](../tests/unit_dictionary.rs) cover 2,505 entries, 14,384 distinct default spellings in all three languages, both isolated and in prose, and the 597 distinct identifiers in [okei.tsv](../src/measure/okei.tsv). The identifiers comprise 545 main entries and 52 additional entries in Annex A. The spelling count includes aliases, names and explicit code forms |
| Agreement and inverse conversion | Seven quantities per language per entry, 52,605 checks with the unit key. Also tested recovery without context, ambiguous Chinese boundaries, case-sensitive prefixes, explicit alternate meanings, scientific quantities and composed units |
| Technical text | [Reading tests](../tests/technical_text.rs) cover model numbers, separators, dimensions, leading zeros, Greek letters and typographic variants. All 39 readings in the [guide](units-ru.md) match the text engine |
| Catalog and schema | 235 forward and 70 reverse profiles. Independent Draft 2020-12 validation passed for 580 valid requests, 31 expected rejections and 611 replies |
| Formula compatibility | [Content MathML fixtures](../tests/fixtures/content.tsv) and macro, operator and evaluation suites passed. The [W3C MathML 3 XSD](https://www.w3.org/Math/XMLSchema/mathml3/) accepted 1,376 exported documents plus 60 displays from 30 gallery entries |
| Offline pages | Both checked-in HTML files reproduce from the Rust generators. A local JavaScript harness exercised every page of the dictionary in all three languages plus search, exact symbol case and empty results. Browser rendering of the local HTML files was not inspected |
| Windows application | The extracted GUI displayed the exact requested model reading on one line. Checked a technical paragraph in all three languages, lookup of a Cyrillic abbreviation with Chinese output, and conversion back to `2 kWh`. The gallery displayed integrals, derivatives and macros. A LaTeX macro converted through Content MathML evaluated to 49 |
| Packaged interfaces | Verified archive hashes, ran the Windows CLI and HTTP checks, all 42 JSON Lines requests and the Russian guide commands. A 16,350-byte paragraph preserved the complete source and line count in all three languages. The extracted source passed 148 library tests and both offline page checks |
| Quality | Formatting, Clippy, rustdoc with warnings treated as errors, Python verifier tests and workflow syntax passed. Offline Cargo audit checked 431 dependencies against a local cache of 1,711 advisories |
| Targets | Built all three Windows x64 executables and cross-compiled Linux x64 with cargo-zigbuild 0.25.0 and Zig 0.17.1. Linux x64 and Apple Silicon passed `cargo check --all-targets --all-features` |

These are local unsigned builds. Linux runtime behavior and accessibility, macOS linking and execution remain unverified. No remote build or publication was performed. See [CI instructions](ci.md) for reproduction steps.

---

# Archived verification of Numera 0.4.0

December 30, 2026 · rule set `1.3.0` · Windows x64, MSVC · Rust 1.101.0.

This build adds Content MathML conversion, LaTeX declarations and the [interactive example gallery](examples.html). See the [notation guide](notation-v1.md) for accepted syntax, the two Content profiles and resource limits.

## Local checks for 0.4.0

| Check | Result |
| --- | --- |
| Rust test suites | 144 passed with all features and 124 without default features. CLI, HTTP and GUI also passed separate compilation checks |
| Optimized Windows x64 | 144 passed with the static CRT. The 15 property tests used `PROPTEST_CASES=20000` for 300,000 generated cases |
| Semantic vocabulary | The [139 reference expressions](../tests/fixtures/content.tsv) exercise 150 element names from the [Content MathML 3 grammar](https://www.w3.org/TR/MathML3/appendixa.html). They cover 135 expected results and four expressions without a computed result. Tests cover three readings, reverse conversion and both Content profiles |
| Independent MathML checks | The [W3C MathML 3 XSD](https://www.w3.org/Math/XMLSchema/mathml3/) accepted 1,376 exported formula and answer documents plus 60 visible expressions and answers on the example page. A separate [test](../tests/strict_export.rs) checks the Strict vocabulary and semantics |
| Character references | Tested all 2,125 semicolon-terminated names from the offline table, including two-code-point sequences. DTDs and external entities remain disabled |
| LaTeX | Checked variables, optional and delimited arguments, operator declarations, environments, nested scope, derivatives, limits, recursion and resource bounds |
| Desktop and guide | Checked the live Windows gallery and tested all 30 cards across the three languages, five editor tabs and both reading directions. Verified the generated HTML, JavaScript syntax and copyable expressions programmatically. Browser rendering of the local HTML file was not inspected |
| Catalog and JSON Schema | 232 forward and 70 reverse profiles. Independent Draft 2020-12 validation passed for 571 valid requests, 27 expected rejections and 598 CLI replies |
| Quality | Formatting, Clippy, rustdoc with warnings treated as errors, Python verifier tests, workflow syntax and offline gallery reproduction passed. Cargo audit passed against the local advisory cache |
| Targets | Built all three Windows x64 executables and cross-compiled Linux x64 with cargo-zigbuild 0.25.0 and Zig 0.17.1. Linux x64 and Apple Silicon passed `cargo check --all-targets --all-features` |

The builds are local and unsigned. Linux execution and accessibility inspection, macOS linking and runtime checks remain unverified for this version. No remote build or publication was performed. See [CI instructions](ci.md) to reproduce the checks.

---

# Archived verification of Numera 0.3.0

December 30, 2026 · rule set `1.2.0` · Windows x64, MSVC · Rust 1.101.0.

The [calculation guide](evaluation.md), [notation guide](notation-v1.md) and [Russian walkthrough](math-ru.md) include executable examples. These results describe the bounded mathematical grammar and evaluation methods documented there.

## Local checks for 0.3.0

| Check | Result |
| --- | --- |
| `cargo test --locked --offline --all-features` | 113 passed with no failures or ignored tests, including the desktop, CLI, HTTP and documentation |
| `cargo test --locked --offline --no-default-features` | 95 passed for the core library and its tests |
| Portable Windows x64 release tests | 113 passed with static CRT linking and `PROPTEST_CASES=20000`. The 13 properties exercised 260,000 generated cases |
| Catalog | 202 forward and 70 reverse profiles. Tests also reject the remaining 688 combinations of three languages, 16 input classes, 10 forms and two directions |
| Mathematical notation | Tested the 89 entries in the TeX command table, pairing delimiters where needed. Separate cases cover all 24 Greek letters in both cases and seven alternate forms, structured formulas and direct Content MathML imports |
| Calculations | Compared exact and approximate values, formula and answer trees, export in all three formats and recovery from readings. Independent generated cases cover polynomials, sums, determinants and quantified predicates over integers |
| Desktop | Checked the live Windows preview for fractions, integrals, mixed derivatives and a matrix. Automated tests cover language changes, retained bindings, answer selection, clipboard contents and editor examples |
| JSON Schema Draft 2020-12 | Independent validation of both schemas, 386 valid requests, 21 rejected requests and 407 CLI replies |
| Formatting, lint and API documentation | `cargo fmt`, direct `rustfmt` checks of the language packs, Clippy for all targets with and without default features, and rustdoc passed with warnings treated as errors where applicable |
| Packages | Verified member paths and checksums for Windows x64, Linux x64 and source archives. Ran the packaged Windows CLI and HTTP service, checked all batch examples, and passed the five Python verifier tests |

The Windows builds are local and unsigned. The Linux x64 programs were cross-compiled using cargo-zigbuild 0.25.0 and Zig 0.17.1. The Linux and Apple Silicon targets passed `cargo check --all-targets --all-features`. Linux execution, AT-SPI inspection and native macOS linking and execution remain unverified for this version. No remote build, publication or signing was performed. See [CI instructions](ci.md#reproduce-the-checks-locally) to repeat the checks.

---

# Archived verification of Numera 0.2.0

December 30, 2026 · rule set `1.1.0` · Windows x64, MSVC · Rust and Cargo 1.101.0, edition 2024.

This report covers the [working catalog](catalog-v1.md), [formula dictionary](math-v1.md) and [notation subset](notation-v1.md). It documents local checks. Catalog approval, a v1 release and remote publication are separate steps. No commit, push, tag or GitHub-hosted run was performed for this delivery.

## Results

| Check | Local result |
| --- | --- |
| `cargo test --locked --all-features` | 88 passed, including three executable documentation examples. No failures or ignored tests |
| `cargo test --locked --no-default-features` | 73 passed without the desktop, HTTP or CLI features |
| `cargo test --locked --release --all-features` | 88 passed with 20,000 generated cases for each of 11 properties, 220,000 total |
| Portable Windows release with static CRT | 88 passed, including CLI and loopback HTTP integration |
| `cargo fmt --all -- --check` and explicit `rustfmt` over macro-registered languages | Passed |
| `cargo clippy --locked --all-targets --all-features -- -D warnings` and the no-default-features variant | Passed |
| `cargo doc --locked --all-features --no-deps` | Passed with `RUSTDOCFLAGS=-D warnings` |
| Individual features | `cargo check --locked --no-default-features --all-targets --features` passed separately for `cli`, `http` and `gui` |
| JSON Schema Draft 2020-12 | Independent validator accepted both schemas, 252 structurally valid requests and 273 CLI replies. All 21 invalid requests were rejected |
| `cargo audit --deny warnings` | RustSec checked 431 dependencies against 1,711 advisories. Zero reported vulnerabilities and zero warnings. No advisory exclusions |
| Linux x64 release tests | All 85 unit and integration tests passed under QEMU with 1,024 cases per generated property. The three documentation tests ran on Windows |
| Workflow configuration | actionlint 1.7.12 passed both workflows. The parsed Dependabot file passed [SchemaStore validation](https://www.schemastore.org/dependabot-2.0.json) |
| Package verification | Five Python tests covered checksums, paths, execute bits, invalid archive members and Linux accessibility dependencies. The verifier rejected an altered binary before execution and identified all three retired dependencies in the old Linux archive |

### Coverage and diagnostics

- `tests/catalog.rs` compares the independently specified readings in `tests/fixtures/golden.tsv` and exact notation in `tests/fixtures/notation.tsv` with the registered capabilities. The 16 classes and three reading languages cover 172 forward and 67 reverse combinations. The remaining 625 of the 864 combinations of language, class, form and direction are checked for rejection. Each fixture row cites [source keys](sources-v1.md).
- `tests/numeric.rs`, `tests/languages.rs`, `tests/calendar.rs`, `tests/measure.rs` and `tests/expressions.rs` check spelling, named scales, signs, all six Russian cases, ordinal suffixes, Chinese scale boundaries, dates, offsets, four currencies, 17 units, names, operator readings, precedence and rejections. Ambiguity cases include `03/04/2025`, `两千米` and `minus one hundred twenty thirds`.
- `tests/notation.rs` compares ASTs, readings, values and serialized LaTeX and MathML. Coverage includes nested and signed power bases, namespaces, inert annotations, unsupported commands, forbidden XML constructs and parser limits. Numeric classes revalidate their input without evaluating arbitrary expressions.
- `tests/properties.rs` checks round trips, zeros, floats, generated expressions, repeated MathML grouping, random strings and malformed formulas. A separate `typed_json_keeps_bits` run exercised 100,000 random pairs of finite `f32` and `f64` values. A regression prevents rounding `f32` twice through an intermediate `f64`.
- `tests/limits.rs` and unit tests cover source size, digits, identifier length, context, numeric ranges, precision, formula bytes, XML and AST limits, operators, rational components and JSON size. Tests also exercise the logical memory budget, cooperative deadline, candidate limit, HTTP timeout and release of permits.
- `tests/localization.rs` checks independent reading and UI choices, language metadata, malformed fields, nested language scopes, recovery after unwinding and isolation between threads. The test-only language pack exercises partial support, its own grammar and a custom context field. The compiler checks the 367 keys and numbered placeholders in each of the three translations.
- `tests/transports.rs` compares the library, a CLI process, batch CLI and HTTP, including an actual TCP server on a random loopback port. It covers authentication, throttling, language negotiation, clarification, MathML and recovery after a line exceeds the input limit. `tests/docs.rs` executes documented requests, checks exact JSON responses and verifies all twelve batch examples.
- `src/gui/tests.rs` renders the registered examples and checks dark, light and system preferences, widths from 520 to 1110, UI language changes, JSON editing, typed values, formula restoration, syntax switching and clarification. The copy tests observe the platform commands for the main result and both markup formats without replacing the user's clipboard.

## Platforms

| Platform | Verified scope |
| --- | --- |
| Windows x64 `x86_64-pc-windows-msvc` | Built and ran all three programs. Inspected both color themes, interface and reading language changes, MathML import and the live fraction preview. Restored the system theme and Russian UI. Verified static CRT packages separately |
| Linux x64 `x86_64-unknown-linux-gnu` | Checked all targets. Linked all three release ELF programs and tests with cargo-zigbuild 0.25.0 and Zig 0.17.1. Ran them under QEMU with Xvfb and software OpenGL. Physical desktop, Wayland and screen reader speech remain unverified |
| Apple Silicon `aarch64-apple-darwin` | Checked all targets and built the Rust library archive. Native macOS linking, signing and execution remain unverified locally |
| GitHub-hosted runners | Prepared [CI and delivery workflows](ci.md) with a fresh verification job per OS. No remote run was requested for this local delivery |

The desktop app uses eframe 0.38.1 with the glow backend. Chinese requires an available font with CJK coverage. The app persists only theme and UI language settings in eframe storage. It keeps editor input and results in memory.

### Linux runtime verification

The local test used QEMU 11.2.0 with a Linux 6.18.58.1 x86-64 kernel and Debian 13.8 userspace in memory. The guest had no external network interface. The transport tests used loopback. The GUI exposed Numera, LaTeX and MathML through the AT-SPI cache under Xvfb with both Mesa softpipe and llvmpipe. The packaged binary passed the same [accessibility check](../scripts/check_atspi.py) used by the Linux verification job.

On Linux with the [CI prerequisites](ci.md#reproduce-the-checks-locally), run the archive checks from the repository root.

```sh
python scripts/verify_package.py --native --atspi target/Numera-0.2.0-linux-x64.tar.gz target/Numera-0.2.0-source.zip
```

## Performance

The [catalog](catalog-v1.md) records the prototype and target. The command `cargo run --locked --release --no-default-features --example benchmark` measured a warmed, single-threaded Windows x64 process. Each standard profile used 200 passes over 239 cases. Times are in microseconds.

| Profile | Requests | p50 | p95 | p99 | Requests per second |
| --- | ---: | ---: | ---: | ---: | ---: |
| Core | 47,800 | 3.20 | 9.00 | 13.90 | 244,081 |
| JSON decoding, conversion and response encoding | 47,800 | 4.60 | 11.20 | 16.30 | 177,029 |
| Large inputs and arithmetic | 4,500 | 144.40 | 197.90 | 218.10 | 9,135 |

The last profile reads and recovers 1024 digits and squares a rational with a 600-digit numerator in all three languages. Standard core p99 was below the 20 ms target. These measurements exclude startup, window drawing, network and proxy latency.

## Dependency health and resource limits

`rustup check` confirmed stable Rust 1.101.0, the minimum specified in `Cargo.toml`. The project tracks `Cargo.lock`. Before releasing, check the [stable channel](https://blog.rust-lang.org/releases/), run `cargo update`, review the lock changes, audit the result and recheck all targets. An MSRV change requires a manifest and changelog update. Local builds use the selected toolchain. The [CI policy](ci.md) covers stable toolchain refreshes and runner image rotation.

The Linux GUI uses AccessKit and AT-SPI with zbus 6.11.0. The lock file and the Linux package no longer contain [zvariant](https://rustsec.org/advisories/RUSTSEC-2026-0370.html), [zbus_names](https://rustsec.org/advisories/RUSTSEC-2026-0371.html) or [zvariant_derive](https://rustsec.org/advisories/RUSTSEC-2026-0372.html). The previous lock file contained 446 dependencies.

The [AccessKit migration](https://github.com/AccessKit/accesskit/issues/881) has yet to reach a compatible release. The root Cargo manifest temporarily pins a [third-party AccessKit port](https://github.com/intergrado/accesskit/tree/562c67db4d5458aaa33d6169e706507e7814350e) and an [upstream AT-SPI snapshot](https://github.com/odilia-app/atspi/tree/f17d9336d570e04059874953deec0dd44091d7ee) by full Git revision. The port changes Rust code in the two Linux adapters. The shared `accesskit` and `accesskit_consumer` sources match the registry versions and use the same Git origin to preserve type identity. The package notices include these revisions and the workspace licenses.

Cargo [applies patches at the workspace root](https://doc.rust-lang.org/cargo/reference/overriding-dependencies.html). An embedding workspace that enables the GUI must apply the same overrides to reproduce this dependency set. The library alone uses `default-features = false`. Once compatible registry releases are available, remove the overrides, update the lock file and repeat the audit, platform builds and Linux accessibility test.

The 250 ms core deadline is cooperative. The 8 MiB budget estimates working data. Use OS and proxy controls for hard process limits, connection setup timeouts and resource isolation between clients. See the [HTTP contract](api-v1.md).

## Reproduction

See the [README](../README.md) for standard build instructions. Additional checks on Windows require the indicated Rust targets, cargo-audit and uv. Use a separate PowerShell session in the project root.

```powershell
cargo build --locked --release --bins
$env:PROPTEST_CASES = '20000'
cargo test --locked --release --all-features
Remove-Item Env:PROPTEST_CASES
uv run scripts/validate_schemas.py target/release/numera.exe
cargo check --locked --all-features --all-targets --target aarch64-apple-darwin --target x86_64-unknown-linux-gnu
cargo tree --locked --target x86_64-unknown-linux-gnu --edges normal,build -i zbus
cargo audit --deny warnings
python -m unittest discover -s scripts
```

Packaging requires Python 3.11 or later and completed release binaries. `python scripts/package.py x86_64-pc-windows-msvc source` creates a host ZIP and a source ZIP under `target`. For Linux, after `cargo zigbuild --target x86_64-unknown-linux-gnu --release --locked`, run `python scripts/package.py x86_64-unknown-linux-gnu`. Each archive contains `SHA256SUMS.txt`. Packaging compares the extracted bytes with the input files and stays local.

### Portable Windows archive

The portable Windows x64 build uses [static CRT linking](https://doc.rust-lang.org/reference/linkage.html#static-and-dynamic-c-runtimes). `dumpbin /dependents` confirmed that all three portable executables are independent of `VCRUNTIME140.dll`. They still require the operating system's standard components. The GUI also needs OpenGL and fonts. The local executables are unsigned.

```powershell
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = "-Ctarget-feature=+crt-static"
cargo build --locked --release --bins --target x86_64-pc-windows-msvc
cargo test --locked --release --all-features --target x86_64-pc-windows-msvc
python scripts/package.py --static-crt x86_64-pc-windows-msvc source
python scripts/verify_package.py --native target/Numera-0.2.0-windows-x64.zip target/Numera-0.2.0-source.zip
```

The native verifier compares shipped schemas with the executable, runs the batch examples, checks exact arithmetic and compares the CLI with an isolated HTTP process. The source archive is also tested from its own extraction directory with `cargo test --locked --no-default-features`.

### Earlier baseline

Build 0.1.0 used rules 1.0.0. Its local report recorded 69 full tests, 58 core-only tests, 180,000 generated cases, 179 catalog combinations and 203 schema-validated replies. Core p99 was 11.90 µs across 35,800 calls. The current benchmark includes the additional notation conversions and a larger response format.
