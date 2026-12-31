# Numera API v1

Rules `1.8.0` are included in local build `0.9.0`. See `src/api.rs` for the shared types. Each conversion is independent. A batch groups several requests on the same transport. Run `numera schema` or call `GET /v1/schema` to obtain the independent Draft 2020-12 JSON Schema documents under `request` and `response`. Pass the selected document to a validator. Binary packages also include `api/request.schema.json` and `api/response.schema.json`.

## Request

| Field | Type and purpose |
| --- | --- |
| `locale` | Required reading locale, `ru-RU`, `en-US` or `zh-CN` |
| `kind` | Required input class from the [coverage matrix](catalog-v1.md) |
| `input` | Required UTF-8 string, signed JSON integer in i64 range or object with exactly one `f32` or `f64` field. Reverse parsing takes a string |
| `ui_language` | Interface language for messages, questions and labels. Independent of `locale`. The three shipped language tags are supported |
| `direction` | `render` by default, `parse` to recover a value |
| `form` | `words` by default. Depending on class and direction, alternatives include `digits`, `ordinal`, `mixed`, `collective`, `numeric`, `latex`, `mathml`, `content_mathml`, `unicode` and `evaluate`. On reverse requests this selects the spoken form or direct formula evaluation |
| `mode` | `source` by default. `value` normalizes the notation |
| `syntax` | Optional `latex`, `mathml`, `content_mathml`, `unicode` or `text` for the [mathematical classes](notation-v1.md). Selects the input grammar in `render` or the output representation in `parse` |
| `float` | Binary numbers only. Defaults to `{"policy":"shortest"}`. For fixed precision use e.g. `{"policy":"fixed","places":2}` |
| `context` | String keys and string values, initially empty. See `numera catalog` or `GET /v1/catalog` for fields per profile |
| `dictionaries` | Optional array of [user dictionaries](#user-dictionaries). A nonempty array takes precedence over a local library for one request |

Unknown names and repeated fields are rejected. The schema checks data types, ranges, applicable forms, context field names and enumerated values. The engine checks required attributes, UTF-8 byte lengths, morphology, calendar validity and agreement with the source. JSON Schema may treat `1.0` and `1` as the same integer. For floating-point semantics, send a string or the explicit object `{"f64":1.0}`.

Use strings for integers outside i64, significant zeros, negative zero and locale-specific separators. Typed floats apply to `decimal`, `unit`, `currency` and `percent`. A typed percentage is already in percentage points. A percentage string must include `%`. A currency amount or measurement without a symbol needs `context.currency` or `context.unit`.

The CLI and library use English for messages by default. The CLI accepts `--ui-language`. HTTP supports the `Accept-Language` request header. An explicit `ui_language` in a valid JSON request takes precedence over the transport preference. Invalid JSON, unsupported endpoints and other errors before a request is decoded use the transport language. Serde, the operating system and command-line parsing may contribute technical details in their own language. Keys, error codes, field values and machine-readable rules remain stable.

### Tasks and input types

`numera catalog` and `GET /v1/catalog` expose an ordered `sections` array. Every item has a `section` and a nonempty `kinds` array. The first kind is its desktop default. The groups are `text`, `markings`, `numbers`, `measurements`, `calendar`, `codes` and `mathematics`. Rust callers can use `Section::ALL`, `Section::kinds()` and `Kind::section()`. Pass the individual `kind` on conversion. The existing `mode` field still selects spelling precision.

### Phone numbers

Select `kind=code` and `context.purpose=phone`. Send strings to retain a leading plus and zeros. The default `form=words` reads Russian phone numbers in groups and English and Chinese phone numbers by digits. The `alternatives` field includes other readings when they differ. Select `form=digits` for explicit digit dictation. With the default `purpose=code`, an ordinary code still reads digit by digit in all languages.

```json
{"locale":"ru-RU","kind":"code","input":"+7 (495) 123-04-00 доб. 005","context":{"purpose":"phone"}}
```

The original input remains in `source`. The output `value` is `+74951230400;ext=005`. The same string is returned for `form=numeric` and when parsing the generated words. The optional extension uses the separator `;ext=`. This is a dial string. No country code is inferred and no carrier or number allocation is checked.

```json
{"locale":"en-US","kind":"code","direction":"parse","input":"plus one two oh two five five five oh one oh oh","context":{"purpose":"phone"}}
```

```json
{"locale":"zh-CN","kind":"code","direction":"parse","input":"加八六幺三八零零幺三八零零零转幺零五","context":{"purpose":"phone"}}
```

These queries return `+12025550100` and `+8613800138000;ext=105`. Russian commas are significant. For example, `сто, два` encodes `1002`, while `сто два` encodes `102`. See the [Russian phone guide](phones-ru.md) for grouping and accepted variants.

### Technical text and measurements

In `kind=text`, short equations such as `x+2=5` and inline expressions enclosed in `$…$`, `$$…$$`, `\(…\)` or `\[…\]` use the formula reader. Keep the two delimiters on one line. Inline readings use the punctuation of the enclosing sentence. Use `kind=expression` for a standalone reading or to parse words back into notation.

`kind=text` reads prose, units, terms and angles. `kind=marking` adds model fields. Both support `direction=render` and preserve input and line breaks in `value`. Text takes `form=words`. Marking also accepts `form=digits`. The following requests yield “ВП14-12М2, альфа равна тридцати градусам” and “ВП четырнадцать двенадцать М два, двести двадцать вольт, пятьдесят герц.” respectively.

```json
{"locale":"ru-RU","kind":"text","input":"ВП14-12М2, α=30°"}
```

```json
{"locale":"ru-RU","kind":"marking","input":"ВП14-12М2, 220 В, 50 Гц."}
```

For requests created with 0.5, migrate factory markings to `kind=marking` and remove `context.purpose`. `kind=code` accepts numbers and optional `purpose=code` or `purpose=phone`. `kind=identifier` follows mathematical identifier syntax. For `14-12` in English, `marking` yields “fourteen twelve”, `code` yields “one four one two” and `expression` treats the separator as subtraction.

`kind=unit` accepts standalone symbols, measured quantities and numbers qualified by `context.unit`. Both `2 кВт·ч` and `2 千瓦时` yield the canonical `2 kWh` and read as “two kilowatt-hours” in English. Use `applied_context.unit` when parsing the response back. Distinct unit boundaries, especially in Chinese, may otherwise produce `ambiguous`. For `2 pc` the following context selects pieces and returns `2 pcs`.

```json
{"locale":"en-US","kind":"unit","input":"2 pc","context":{"unit":"ОКЕИ:796"}}
```

### User dictionaries

Use `numera check-dictionary examples/dictionaries.json` to validate a file. `render`, `parse`, `request` and `batch` accept `--dictionary PATH`. The CLI loads a UTF-8 array or single object once per command. Use `read_dictionaries(reader)` or `parse_dictionaries(bytes)` followed by `DictionarySet::compile(&list)` and `set.convert(&request)` in Rust. Plain `convert` uses only dictionaries provided inline.

HTTP accepts an inline array only. Entries apply to this request. The service never loads client-supplied paths or stores the library. An empty array selects the local default in a CLI or desktop session. A nonempty array replaces it, including when its dictionaries are disabled. The following example produces “limit switch fourteen twelve М two”.

```json
{"locale":"en-US","kind":"marking","input":"ВП14-12М2","dictionaries":[{"name":"Shop","entries":[{"kind":"marking","key":"ВП","ru":"выключатель путевой","en":"limit switch","zh":"行程开关"}]}]}
```

- A dictionary has a unique `name`, optional `enabled` (default true) and `entries`. Each entry supplies `key`, `ru`, `en` and `zh`. Values are literal, single-pass replacements.
- `term` (default) expands whole abbreviations in prose. `marking` matches a complete marking or a field. `pattern` matches a model template with numbered fields such as `РД{1}-{2}К{3}`. Each field takes digits or a Greek letter. Include every placeholder exactly once in each translation. Exact entries take precedence. Factory rules run only for `kind=marking`.
- `unit` supports a symbol, quantity and reverse unit reading. Optional `forms` accepts `gender`, `ru_few`, `ru_many`, `ru_decimal`, `ru_accusative` and `en_plural`. See the [complete sample](../examples/dictionaries.json).
- Maximum file size is 2 MiB. A library may contain 64 dictionaries and 4,096 entries in total. Names and keys take up to 128 UTF-8 bytes and readings up to 512. The 32 KiB request limit also applies to an inline array. See the [desktop guide](dictionaries-ru.md) for examples and precedence.

### Unit lookup

Run `numera units 'кВт' -l zh-CN` or post `{"locale":"zh-CN","query":"кВт","offset":0}` to `POST /v1/units` with the JSON content type. The lookup payload is distinct from a conversion request. `locale` is required. `query` defaults to an empty string and allows up to 128 UTF-8 bytes. `offset` is a nonnegative entry index starting at zero. Pass `--offset` on the CLI.

A page carries `locale`, `total`, `offset`, `next` and up to 64 `items`. Use the returned `next` offset with the same search until it is `null`. Each item has a reusable `code`, localized singular `name`, `aliases` accepted directly, `context_aliases` requiring `context.unit` set to that item's code, and string `okei` identifiers with leading zeros preserved. Search accepts a name in any of the three languages, spelling or OKEI code. Case-sensitive symbol matches rank first. Search cannot change the interpretation of a conversion request.

The Rust library exports `units(locale)`, `search_units(locale, query)` and `unit_page(locale, query, offset)`. The [offline dictionary](units.html) uses the same data. The [catalog](catalog-v1.md#measurements-and-symbols) describes additional productive unit expressions.

### Exchange LaTeX, MathML and Unicode

```json
{"locale":"en-US","kind":"expression","input":"\\frac{x^{2}+1}{2}","syntax":"latex","form":"mathml"}
```

```json
{"locale":"zh-CN","ui_language":"en-US","kind":"expression","input":"<math><msqrt><mi>x</mi></msqrt></math>","syntax":"mathml","form":"latex"}
```

```json
{"locale":"ru-RU","kind":"fraction","input":"три четвёртых","direction":"parse","syntax":"latex"}
```

The first request returns MathML in `text`. The second returns `\sqrt{x}`. The last recovers `value="3/4"` and `text="\frac{3}{4}"` in display notation. Select `form=words` to read a formula. Choose `form=unicode` to obtain linear Unicode text. Conversion and reading are independent of evaluation. `syntax=mathml` accepts either Presentation or Content input. Select `syntax=content_mathml` to require Content, or `form=content_mathml` to return a semantic tree in `text`. Standard Content elements, Strict Content applications and local references are described in the [notation guide](notation-v1.md#mathml).

### Macros and semantic input

The optional `context.macros` string contains LaTeX declarations for this request. The formula can also contain local declarations. JSON requires two backslashes for each literal backslash. The original source remains in `source`. The expanded expression determines all four representations, the reading and the answer.

```json
{"locale":"ru-RU","kind":"expression","syntax":"latex","form":"evaluate","input":"\\sq{3+4}","context":{"macros":"\\newcommand{\\sq}[1]{(#1)^2}"}}
```

```json
{"locale":"en-US","kind":"expression","syntax":"content_mathml","form":"evaluate","input":"<apply><int/><bvar><ci>x</ci></bvar><lowlimit><cn>0</cn></lowlimit><uplimit><cn>1</cn></uplimit><apply><power/><ci>x</ci><cn>2</cn></apply></apply>"}
```

```json
{"locale":"zh-CN","kind":"expression","form":"evaluate","input":"<math><apply><bind><csymbol cd=\"fns1\">lambda</csymbol><bvar><ci>x</ci></bvar><apply><csymbol cd=\"arith1\">power</csymbol><ci>x</ci><cn>2</cn></apply></bind><cn>5</cn></apply></math>"}
```

These requests give `49`, `1/3` and `25`. Select `evaluation.notation.content_mathml` for the computed answer when available. External symbols preserve their dictionary and name. To compute a named function, provide its definition in `context.bindings`.

Select `context.content_profile` independently of the input syntax. The default `standard` profile accepts and emits named Content operators. Choosing `strict` builds [Strict Content MathML](notation-v1.md#content-export-profiles) for both the expression and its answer. For example, this request returns `1/3`. The expression uses `calculus1.defint` and the answer uses `arith1.divide`.

```json
{"locale":"ru-RU","kind":"expression","syntax":"latex","form":"evaluate","input":"\\int_0^1\\sq{x}\\,dx","context":{"content_profile":"strict","macros":"\\newcommand{\\sq}[1]{{#1}^2}"}}
```

### Evaluate a formula or its reading

```json
{"locale":"ru-RU","kind":"expression","input":"∫₀¹ x² dx","syntax":"unicode","form":"evaluate"}
```

```json
{"locale":"en-US","kind":"expression","input":"f′(2)","form":"evaluate","context":{"bindings":"f(t)=t^3"}}
```

```json
{"locale":"zh-CN","kind":"expression","input":"积分下限零上限一被积函数艾克斯的二次方对艾克斯积分结束","direction":"parse","form":"evaluate"}
```

These requests return `1/3`, `12` and `1/3`. Both directions support `context.bindings` for scalar, vector and function definitions and `context.variables` for coordinate order. In `parse` with `form=evaluate`, the result in `text` is the answer regardless of `syntax`. See [calculation coverage](evaluation.md) for examples and the limits of symbolic and numerical methods.

### Clarification example

Submit an ordinal request without the agreement features.

```json
{"locale":"ru-RU","kind":"ordinal","input":"4","form":"mixed"}
```

The current rules return a list of required fields.

```json
{
  "status": "needs_context",
  "fields": [
    {
      "field": "case",
      "reason": "Choose the grammatical case of the numeral",
      "allowed": ["nominative","genitive","dative","accusative","instrumental","prepositional"],
      "examples": ["nominative"]
    },
    {
      "field": "gender",
      "reason": "Choose the gender of the associated word",
      "allowed": ["masculine","feminine","neuter"],
      "examples": ["feminine"]
    }
  ],
  "applied_context": {},
  "rules_version": "1.8.0"
}
```

Ask for the values identified by `fields[].field`. An empty `allowed` list accepts free text. Examples provide hints. Resubmit the original request with the missing `context` values. A later question can depend on an earlier answer, such as animacy in the accusative case. Omit gender when selecting plural.

```json
{"locale":"ru-RU","kind":"ordinal","input":"4","form":"mixed","context":{"case":"dative","gender":"masculine"}}
```

```json
{
  "status": "complete",
  "text": "4-му",
  "value": "4",
  "source": "4",
  "alternatives": [],
  "applied_context": {"case":"dative","gender":"masculine"},
  "rules": ["ru-RU.ordinal.mixed","mode.source"],
  "rules_version": "1.8.0"
}
```

`source` retains the input string or the decimal representation after rounding a typed value. `value` is a string. Mathematical classes include `notation.latex`, `notation.mathml` (Presentation), `notation.content_mathml` and `notation.unicode`. `alternatives` lists `label` and `text` pairs.

For expressions, `ast` is the source tree. Nodes use the `type` tags `number`, `identifier`, `symbol`, `unary`, `binary`, `group`, `fraction`, `root`, `call`, `apply`, `postfix`, `subscript`, `binomial`, `derivative`, `large`, `quantifier`, `collection` or `matrix`. In a derivative, repetitions in `variables` indicate higher orders. Large operators carry optional bounds, a body and differential names. Matrices carry a style and rows of expressions. Clients should read the generated schema for the full union.

In evaluation mode `value` holds the computed answer. Approximations have an ≈ prefix in `text` and the `math.approximate` rule. `ast` and `notation` continue to describe the input. The optional `evaluation` object contains the answer's own `ast`, `notation`, `approximate` flag and, where available, `words` in the selected locale.

To request citation agreement explicitly, send `"context":{"profile":"citation"}`. For known nouns, the engine verifies gender, animacy and inflection. For an unknown lemma, supply `noun_form` and any requested grammatical features. Avoid carrying `applied_context` over to a different number. It may include fields derived for the previous value.

### Ambiguity and errors

A failure has `status=error` and an `error` object with `code`, `message`, `rules_version`, and optionally `field` and `candidates`. For example, `03/04/2025` with `kind=date` yields `2025-04-03` and `2025-03-04`. Merge the selected candidate's `context` into the original request and retry. For `两千米`, use `unit` to disambiguate. When a candidate has no context, submit the selected `value` in the `render` direction. The client decides which interpretation to use.

| Code | Meaning and response |
| --- | --- |
| `invalid_format` | Check the JSON, separators, symbols and input type |
| `invalid_context` | Check the applicable fields and allowed values |
| `context_conflict` | Resolve contradictory attributes or a conflict with the source |
| `ambiguous` | Present alternatives together with the reason for each |
| `unsupported` | Select a construct from the catalog |
| `undefined` | Undefined operation, such as division by zero |
| `limit_exceeded` | Check `field` and the [resource table](catalog-v1.md). Reduce size, complexity or request frequency |
| `unauthorized`, `internal` | Check authentication or service health |

### Binary precision

The `shortest` policy round-trips the binary value when parsed back into the same type. `fixed` takes 0–18 decimal places and rounds to nearest, breaking ties in favor of an even final digit. For example, `1.125` becomes `1.12` with two places. An `f64` cannot retain the original spelling `1.1250`. NaN and infinities are rejected. Currency strings with more than two fractional digits fail. Use `fixed` to request rounding of a typed binary value before monetary conversion.

```json
{"locale":"en-US","kind":"decimal","input":{"f32":1.125},"float":{"policy":"fixed","places":2}}
```

## Transports

| Method and path | Purpose |
| --- | --- |
| `POST /v1/convert` | One UTF-8 request with `Content-Type: application/json` |
| `POST /v1/units` | [Unit lookup](#unit-lookup) with `locale` and optional `query`, `offset` |
| `GET /v1/schema` | An object containing `rules_version`, `request` and `response` |
| `GET /v1/catalog` | `limits`, reading `languages`, `ui_languages`, `sections` and `entries` by `locale` and `kind`. Each profile lists fields and a `parse` flag for reverse support. Entries include examples and available syntaxes |
| `GET /health` | Process status and rule version |
| `POST /v1/rpc` | JSON-RPC 2.0 over `application/json` |
| `POST /v1/batch` | Newline-delimited requests with `application/x-ndjson` or `application/jsonl` |
| `GET /v1/ws` | WebSocket upgrade on HTTP/1.1 |

`200` covers `complete` and `needs_context`. Format errors use `400`, authentication `401`, route or method errors `404` or `405`, timeout `408`, conflicts and ambiguity `409`, size or core limits `413`, unsupported content type `415` and other semantic failures `422`. Rate or concurrency limits return `429`. Internal handler failures return `500`.

### Running the service

`numera-http` and `numera-http serve` start HTTP/1.1 and HTTP/2 on `127.0.0.1:8787`. Cleartext HTTP/2 uses [prior knowledge](https://www.rfc-editor.org/rfc/rfc9113.html#section-3.3). Run `numera-http --help` for flags or see the [Russian server guide](server-ru.md) for all settings. Use `init --config FILE` to create a profile, `show` to inspect it and `check` to validate files and limits without binding. Select a profile with `--config FILE` or `NUMERA_CONFIG`. Environment settings override the profile, then explicit flags take precedence. Paths inside the profile are relative to its directory. The `gui` and `console` commands manage their own process without remote administration routes. With no subcommand, Numera starts `console` when all three standard streams are terminals and `serve` otherwise.

Use `--bind IP:PORT`, `--tcp-bind IP:PORT`, `--local PATH` or `NUMERA_BIND`, `NUMERA_TCP_BIND` and `NUMERA_LOCAL` to choose listeners. `off` disables an IP listener and port zero selects an available port. Use `--tls-cert` and `--tls-key` for a PEM certificate chain and matching unencrypted private key. This enables TLS 1.2 and 1.3 on all IP listeners, with ALPN for HTTPS. `--tls-client-ca` requires a trusted client certificate on every TLS connection. The matching environment variables are `NUMERA_TLS_CERT`, `NUMERA_TLS_KEY` and `NUMERA_TLS_CLIENT_CA`. Restart to pick up renewed files.

The token is optional on loopback and local IPC, compulsory on all other addresses. Generate a random secret with `numera-http token PATH`. Use `--token-file PATH`, `NUMERA_TOKEN_FILE` or a secret injected as `NUMERA_TOKEN`. File and environment secrets are mutually exclusive. Use 32–256 printable ASCII characters without spaces. `--require-token` prevents unauthenticated startup even on loopback. Once configured, every route including health requires one `Authorization: Bearer <token>` header. Keep the token out of URLs and logs.

Use HTTPS for network access. The service warns on external plaintext HTTP and refuses external raw TCP without TLS. Apply address filtering and per-client quotas at the network edge. See the [OWASP REST Security Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/REST_Security_Cheat_Sheet.html#https).

### Limits and access

The instance defaults to 60 calls in a 60-second window, 8 simultaneous operations, 64 open connections and 60 seconds of idle time. Use `--rate-per-minute`, `--max-in-flight`, `--max-connections` and `--idle-seconds` to adjust them. The service catalog reports the active limits. The counters cover all listeners, including unsuccessful authentication, WebSocket upgrade and batch items. Rate exhaustion returns `429` and `Retry-After: 60`. The HTTP handler and TLS handshake each have a 5-second timeout. The cooperative core deadline remains 250 ms. Requests are limited to 32 KiB per HTTP body, gRPC input message, WebSocket message or stream line. Each conversion result is limited to 128 KiB. Batches allow up to 16 calls within the request limit.

### Calls and streaming connections

* [JSON-RPC 2.0](https://www.jsonrpc.org/specification) supports `convert` and `units` with `params` as a request object or one positional object. Use `health`, `catalog` and `schema` without arguments. A minimal conversion is `{"jsonrpc":"2.0","id":1,"method":"convert","params":{"locale":"ru-RU","kind":"expression","input":"1,20+2.30"}}`. A valid notification omits `id` and gets no response. HTTP returns `204` for notifications alone. Invalid parameters use `-32602`, other conversion failures use `-32000` and internal errors use `-32603`. Numera errors include details in `data`. The service also accepts nonempty arrays of calls.
* JSON Lines on `/v1/batch` uses UTF-8 conversion requests, one per nonblank line. Each response line contains the corresponding outcome or error in input order. The CLI's `batch` command can process a larger file as a stream.
* WebSocket and WSS use `/v1/ws`. Send one conversion or JSON-RPC message as UTF-8 text. Supply bearer authorization during upgrade. If present, `Origin` must match one of the exact HTTP(S) origins in `--ws-origins` or `NUMERA_WS_ORIGINS` (comma-separated, empty by default). A missing Origin is permitted for native clients. Binary messages close the connection with code `1003`.
* [Protobuf service `numera.v1.Numera`](../api/numera.proto) shares the HTTP/2 port. Unary methods are `Convert`, `Units`, `Health`, `Catalog` and `Schema`. Send bearer credentials in `authorization` metadata. Use the `text` input for decimal spelling and precision. `ConvertReply` carries a typed outcome. Transport failures use gRPC status codes.
* TCP and local IPC use UTF-8 JSON Lines with LF or CRLF. On protected listeners, first send `Authorization: Bearer <token>` followed by LF and wait for `{"status":"authenticated"}`. Then send one conversion or JSON-RPC message per line. Local endpoints use a new absolute Unix socket path (mode `0600`) or a Windows named pipe such as `\\.\pipe\Numera` with remote clients disabled.
* Use `--no-grpc`, `--no-websocket`, `--no-json-rpc` or `--no-batch` to disable optional features. Disabling batches removes the HTTP JSON Lines endpoint and disallows JSON-RPC arrays while retaining single requests on streams.

### Command-line conversion

The CLI accepts `--context` with a JSON object and repeatable `--set key=value` flags. Interactive mode sends questions to stderr and reads answers from stdin. Each batch line uses the same contract, including after a size or format error. The exit code prioritizes failures over clarification requests.

## Rust

```rust
use numera::{Context, Kind, Locale, Options, Outcome, Syntax, parse_words, read_expression};

fn main() -> Result<(), numera::Error> {
    let o = Options { kind: Kind::Unit, ..Options::default() };
    let ctx = Context::from([("unit".to_owned(), "km".to_owned())]);
    if let Outcome::Complete(a) = parse_words("两千米", Locale::Zh, o, ctx)? {
        assert_eq!(a.value, "2 km");
    }
    let expr = read_expression(r"\sqrt{x^2+1}", Syntax::Latex, Locale::Ru,
                               Options::default(), Context::new())?;
    if let Outcome::Complete(a) = expr {
        assert!(a.ast.is_some());
    }
    Ok(())
}
```

## Versioning

`/v1` specifies the major wire contract. Additional optional response fields and catalog entries can be introduced compatibly. Clients should ignore unfamiliar response fields and check `rules_version`. Incompatible request changes require a new major API version. The Rust package may introduce source-level changes in a minor release until 1.0. Dictionary, standard and example changes are recorded in the [changelog](../CHANGELOG.md). Use the same build, `Cargo.lock` and rule version for reproducibility.
