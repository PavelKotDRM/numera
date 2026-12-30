# Technical specification for numerical and mathematical notation in Russian, English and Chinese (Rust)

**Status** — Draft specification. Section 8 lists the outstanding parameters.

**Goal** — Create a Rust system that converts numbers and supported mathematical expressions into standard verbal and mixed representations and parses written-out numerals back into values.

## 1. Scope

**Initial locales** — `ru-RU`, `en-US` and `zh-CN`. The first release uses Simplified Chinese and ordinary readings. Financial forms and Traditional Chinese are future extensions. The architecture must accommodate additional locales. The goal is complete coverage of the classes and constructions described below in all three locales. No finite specification can guarantee coverage of every possible notation in an unrestricted formal language or in an author's private notation. Publish a catalog of recognized constructs and readings before implementation. An unknown construct must produce a diagnostic error so the catalog can be extended without guessing a result.

**Input classes for the first release** — Signed arbitrary-precision integers within resource limits, exact decimal strings and binary `f32`/`f64` values, common and mixed fractions, percentages, ratios, powers of ten and scientific notation, dates, times, currencies, units of measurement, ordinal numbers and codes, and mathematical expressions in text and supported LaTeX notation. Define semantics, readings, grammatical context and explicit resource limits for each class. Read non-numeric identifiers in expressions according to the symbol rules. Never interpret them as numbers by mistake.

**Output classes** — Cardinal and ordinal words, permitted grammatical and stylistic variants, numerical and alphanumeric notation, digit-by-digit readings and verbal readings of mathematical expressions. Mixed forms follow locale rules. For instance, the Russian endings in `4-й` and `4-ый` depend on gender, case and the standard rules for attaching endings. They cannot be substituted freely. Parsing words back into numerical values is in scope.

## 2. User scenarios and inputs

The input consists of the original string or typed value, locale, input class, result form and reading mode. An optional `context` object contains applicable attributes. These include gender, case, animacy, grammatical number, a noun and its inflected form or lemma, style, calendar, time zone, currency code, unit, intended use of a number or code, and identifier pronunciation rules. Define fields, allowed values and dependencies in a schema for each class and locale. Reject unrelated fields with an explanation.

**Clarification** — The core first parses the input and identifies the features needed for the requested form. When information is missing, return a structured `needs_context` response listing field names, reasons, allowed values and examples. Do not infer gender or case. The GUI displays the fields and resubmits after entry. The CLI outputs machine-readable diagnostics and accepts flags or JSON context, with a separate interactive prompt mode. HTTP returns a typed JSON response and the client repeats the request with the missing `context` fields. The library returns the corresponding result type.

Return a basic form that is independent of these attributes without asking for clarification. Apply defaults only through an explicitly selected profile and expose them in `applied_context`. For an unknown word, accept an inflected form or indicate the forms required. Do not guess its declension. Report conflicting attributes as a distinct error.

**Precision** — Decimal strings are the primary path for exact numbers. Reading the **original notation** is the default. Preserve trailing and leading zeros, the sign of negative zero and supplied separators where they affect the reading. A separate **value mode** permits normalization, so `12.50` and `12.5` become equal. Specify explicit binary-to-decimal conversion and rounding policies for `f32` and `f64`. The original spelling of a decimal literal cannot be recovered from a binary float. Follow a documented grammar for exponents and local formats.

**Output** — A structured result includes the value or AST for reverse parsing, primary text, labeled alternatives, applied rules and context. Provide typed errors for invalid format, conflicting context, ambiguity, exceeded limits and unknown constructs. Never silently choose a single number for an ambiguous verbal expression.

## 3. Locale profiles and sources

For every locale, build a matrix covering input type × conversion direction × result type × context. Mark each combination as supported, unsupported or ambiguous. Document magnitude and length limits, place values and grouping, numeral spelling and reading, morphology, mixed representations, capitalization, applicable standards, exceptions and tests for each supported combination.

- **Russian** — Cardinal, ordinal and collective numerals where applicable, common fractions and decimals, declension, gender, agreement and alphanumeric ordinal forms. Attach letter endings to ordinals only. The number of letters depends on the form. See [Gramota.ru on Russian letter endings](https://gramota.ru/biblioteka/spravochniki/pismovnik/kogda-nuzhny-bukvennye-narashcheniya-posle-tsifr).
- **US English** — Cardinals and ordinals, decimals and fractions, hyphenation and agreement variants, monetary amounts, dates and number readings. Distinguish the numeral `4th` from the word `fourth`.
- **Mainland Chinese** — Use simplified characters and ordinary readings in v1. Cover groups of four digits, internal zeros, contextual use of 二 and 两, 第 for ordinals, decimal forms and contextual readings of dates, money, units and codes. Treat financial readings and Traditional Chinese as later extensions. Check algorithmic rules against [Unicode CLDR / UTS #35, RBNF](https://www.unicode.org/reports/tr35/tr35-numbers.html).

Use publicly available online sources as the basis for the rules. Record the URL, access date, specific rule and test for each form. CLDR and RBNF provide guidance. Their scope does not guarantee complete grammatical or mathematical coverage. Document conflicts in the relevant profile. A disputed form must not be presented as the only standard. Recommend expert review for contested cases without making it a prerequisite for all development.

## 4. Functional requirements

- Separate parsing, exact representation of value and source spelling, the expression AST, language rules, formatting and reverse parsing. Use the shared numeric module for literals in expressions.
- Before implementation, publish a **catalog of constructs** for each locale covering accepted grammars and Unicode variants, separators, word forms and abbreviations, context-dependent variants, directions and examples. Cover integers, decimals, common and mixed fractions, percentages, ratios, powers of ten and scientific notation. For applied classes, cover dates and times including zone and format, currencies, units and compound units, ordinal designations, numbers, codes and non-numeric identifiers. All classes are mandatory in v1, including reading and reverse parsing of the supported verbal forms. Never guess an unrecognized input. Extend the catalog without changing the general API. The coverage target comprises all constructs in the approved catalog.
- Compile a catalog of mathematical operators, functions, symbols and text/LaTeX syntax. Include basic arithmetic, parentheses, fractions, powers, roots, equality and other constructs identified during research. Parse to an AST with operator precedence. Document how each element is read in the three locales and its behavior in both directions wherever reverse verbal parsing is unambiguous. Reject unrecognized LaTeX, custom macros and proofs explicitly. Evaluation is a separate mode restricted to a safe documented subset.
- Support reverse parsing across all catalog classes, including numerals, dates and times, currencies, units, numbers, codes and verbal forms of identifiers. On collisions, return candidates and the grounds for ambiguity. Do not promise to recover original spelling that the reading cannot distinguish. Store the original notation in forward metadata. Limit reverse expression parsing to constructs explicitly included in the bidirectional subset of the catalog.
- Provide four mandatory interfaces over one core. These are a Rust library, a CLI including batch processing, a JSON HTTP API with schemas and a standalone GUI with input, mode and locale selection, alternatives, context prompts and result copying. Select the GUI stack after prototyping its build and cross-platform behavior. Context, error and rule-version semantics must match across interfaces.
- Support Unicode and mixed-notation rules. For Russian, implement standard letter endings including permitted `4-й` and `4-ый` forms in appropriate contexts. Never attach such endings to cardinals.

**API guideline**

```text
render(input, locale, options, context) -> Result<RenderOutcome, Error>
parse_words(text, locale, options, context) -> Result<ParseOutcome, Error>
read_expression(source, syntax, locale, options, context) -> Result<RenderOutcome, Error>
```

`RenderOutcome` and `ParseOutcome` have `complete` and `needs_context` variants. Keep format errors, limit errors and unsupported grammar distinct. Specify the contract and version stability before release.

## 5. Non-functional requirements

- At project start and before each release, use the **latest stable Rust and current compatible stable crate versions**. Record resolved versions in the application `Cargo.lock`. Run `cargo update`, a vulnerability audit and compatibility checks. The reference point when drafting this specification was Rust 1.100.0 (12 November 2026), edition 2024. Recheck versions before development. See the [Rust release announcement](https://blog.rust-lang.org/2026/11/12/Rust-1.100.0/). State the library MSRV and update policy. Following stable releases must preserve reproducible builds.
- Results must be deterministic within a rule version. Record changes to rules and expected outputs. Extend locales without changing the general interface.
- **Safety** — Declare numerical limits for digits, input and formula lengths, AST nesting, alternative count, time and memory per request, and HTTP request and response size. Return a consistent diagnostic error when a limit is exceeded. Malformed input must not panic. Do not evaluate dangerous or nonterminating constructs. Use safe HTTP deployment defaults, rate limits and appropriate authentication.
- **Documentation** — Supply a versioned catalog, a coverage matrix for all v1 classes, examples for every interface, clarification and error examples, precision policies for `f32` and `f64`, supported GUI platforms and performance metrics. Establish resource limits and performance targets before estimating a schedule.

## 6. Verification and acceptance

For **each approved combination of locale × input class × direction × result**, provide reference inputs and outputs, sources and tests of spelling, grammar, context and ambiguity. Cover numbers and magnitude boundaries, zeros in decimals, `4-й`/`4-ый`, Chinese place values and zeros, dates including ambiguous formats, time and zones, amounts, compound units, numbers and codes, identifiers, formulas and LaTeX, and violations of each limit. Document decisions on conflicting sources and add tests.

Tests must include unit tests, property-based tests, forward and reverse checks for unambiguous semantics, integration tests for all four interfaces, regression cases and hostile input. Check the `needs_context` → clarification → result cycle, matching semantics in GUI, CLI, HTTP and the library, and explicit refusal of unknown constructs.

Acceptance of v1 requires implementation and successful reference checks for **all** catalog classes in the three locales, working implementations of the four interfaces and published limits. An unfinished mandatory class blocks release. It cannot be counted as partially ready.

## 7. Stages and deliverables

1. **Research and scope definition.** Produce a versioned grammar catalog for all classes and formulas in three locales, a forward/reverse matrix, open sources and conflict resolutions, numeric limits and measurable coverage criteria. Approve the catalog before schedule estimation.
2. **Core and context.** Implement exact value and source-notation parsing, typed results, the `needs_context` mechanism, limits and a test harness.
3. **Locales and classes.** Implement every approved form of numbers, dates, times, currency amounts, units, codes, identifiers and expressions in stages. Include reverse parsing and tests at each stage. Intermediate progress does not constitute a v1 release.
4. **Interfaces.** Deliver the Rust library, CLI, JSON HTTP API and GUI over a shared core, with consistent clarification and diagnostic semantics, documentation and examples.
5. **Acceptance and release.** Verify every catalog row, limits, cross-platform builds and dependencies. Publish the rule version.

## 8. Parameters to settle before schedule estimation

**Already decided** — Three locales, four interfaces, reverse parsing of verbal forms, preservation of leading and trailing zeros by default, a separate value mode, all applied classes in v1, Simplified Chinese and ordinary readings for Chinese v1, with financial and traditional forms planned for later.

1. Propose numeric limits for digits, text and expression length, expression depth, alternatives, time and memory after measuring the prototype. Record them in the catalog and tests.
2. Define the exhaustive **v1** list of supported syntactic and verbal constructs, including mathematical operators, functions, date formats, units, currencies and identifiers. Base the list on open sources and then approve it as an acceptance criterion. Complete coverage of arbitrary custom notation and unrestricted LaTeX cannot be guaranteed. Add future constructs through catalog amendments.
3. Choose the GUI technology and detailed HTTP contract after prototyping. Specify where context defaults are allowed. Never guess properties of an unfamiliar word.

**Starting development** — Research and prototyping can begin immediately. Estimate the schedule and claim complete support only after approval of the catalog and limits.
