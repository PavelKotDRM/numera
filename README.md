# Numera

Numera reads, converts and evaluates mathematical expressions written in LaTeX, Presentation MathML, Content MathML or Unicode. It reads numbers and formulas in Russian, US English and Simplified Chinese, and recovers expressions from their written readings. The desktop app, Rust library, CLI and HTTP service share one conversion engine. The desktop app works offline.

Package `0.9.1` uses rules `1.8.1`. See the [working catalog](Docs/catalog-v1.md), [notation guide](Docs/notation-v1.md), [calculation examples](Docs/evaluation.md) or [краткое руководство на русском](Docs/math-ru.md).

## Open the desktop app

Extract the archive and run **`numera-gui.exe`** on Windows or **`numera-gui`** on Linux and macOS. The portable Windows x64 package includes the C runtime. To start from source, run `cargo run --locked --release --bin numera-gui`. The desktop app runs independently of the HTTP service.

The app opens on **Text** with `α=30°`. Choose a task in the top row. Each input type keeps its draft, reading language and settings until the window closes. Choosing a sample replaces that type's draft.

| Task | Режим | 模式 | Request `kind` |
| --- | --- | --- | --- |
| Text | Текст | 文本 | `text` |
| Markings | Маркировки | 型号与标识 | `marking` |
| Numbers | Числа | 数字 | `integer`, `decimal`, `ordinal`, `fraction`, `mixed_fraction`, `ratio`, `power`, `scientific` |
| Quantities | Величины | 量值 | `unit`, `currency`, `percent` |
| Date & time | Дата и время | 日期和时间 | `date`, `time` |
| Codes | Коды | 编号和电话 | `code` with a code or phone purpose |
| Formulas | Формулы | 公式 | `expression`, `identifier` |

1. Select the reading language and, where available, **To words** or **From words**. In **Numbers** try `12,50` or `3/4`. In **Quantities** enter `90 km/h` or open **Unit dictionary**.
2. **Formulas** opens on `\frac{x^{2}+1}{2}`. Choose **LaTeX**, **MathML**, **Content** or **Unicode** to convert the current formula. **Plain** accepts ordinary notation such as `sqrt(x^2+1)`. Open **All formulas** below the editor to load a typeset example with its definitions. The **Formats** tab includes macros and both standard and Strict Content MathML.
3. **As written** keeps significant spelling details. **Value** normalizes them. Russian `12,50` can be read as “двенадцать целых пятьдесят сотых” or “двенадцать целых пять десятых” respectively.
4. If the result asks for context, supply the missing fields and choose **Apply**. For Russian `4` in **Digits and letters**, dative and masculine produce `4-му`.
5. **Copy** takes the main result. **LaTeX**, **MathML**, **Content** and **Unicode** copy the selected notation. In **Evaluate**, choose **Formula** or **Answer** above the preview. Use **Copy reading** for the answer in words. The symbol ≈ marks a numerical approximation. **Details** shows the values, rules, context and syntax trees.
6. The top menu controls the **interface language** independently of the reading language. Choose the **Dark**, **Light** or **System** theme there. The first launch follows the operating system where possible. Numera saves these preferences and keeps inputs, results and editing history in memory only.

The **JSON** editor accepts complete requests, including `f32` and `f64` values. Try a line from [examples/queries.jsonl](examples/queries.jsonl). Changing direction reuses a compatible result. Switching back before editing restores the original request and spelling.

The reading language controls how to interpret separators. When switching languages, the app preserves the value of a valid numeric field. Russian `1,234` in **Decimal** becomes `1.234` in English. English `1,234` in **Integer** becomes `1 234` in Russian. Switching back restores the original spelling. Prose and formula source keep their own punctuation. Each draft also remembers language-specific grammar such as the gender and case of a Russian ordinal.

## Measurements and technical text

In **Formula**, `x_2` displays as `x₂` and reads as “Ex subscript two.” LaTeX output uses `x_{2}`. The **Identifier** kind keeps literal underscores in names such as `user_id`. If you type `x_2` there, choose **Open as a formula with a subscript** to switch modes. See the [subscript examples](Docs/math-ru.md#как-ввести-нижний-индекс) and [Content MathML export profiles](Docs/notation-v1.md#content-export-profiles).

**Text** also reads short equations in a sentence. For longer expressions, mark the boundaries with `$…$` or `\(…\)`. For example, `Use $x+2$.` becomes “Use ex plus two.” The sentence keeps its original punctuation.

Use **Text** for prose, abbreviations, measurements and angles. It preserves mixed words like `ВП14-12М2`. Choose **Markings** for a model number or a whole nameplate. **Number groups** reads `14-12` as “fourteen twelve”. **Digit by digit** reads “one four one two”. **Quantities** accepts an isolated unit or a quantity. The [offline dictionary](Docs/units.html) shows all names and example readings side by side. See the [Russian guide to measurements and markings](Docs/units-ru.md) for examples and the [lookup API](Docs/api-v1.md#unit-lookup) for integration.

Choose **Codes → Phone** for [telephone numbers](Docs/phones-ru.md). Russian reads `+7 (495) 123-04-00` as “плюс семь, четыреста девяносто пять, сто двадцать три, ноль четыре, ноль ноль”. Choose **Digit by digit** to dictate every digit. American English accepts *zero* and *oh*, Mandarin 幺 and 一. All three preserve the international plus, zeros and extensions. **Codes → Code** always reads digits individually.

| Input | Русский | English | 中文 |
| --- | --- | --- | --- |
| `α=30°` | Альфа равна тридцати градусам | Alpha equals thirty degrees | 阿尔法等于三十度 |
| `ВП14-12М2` | ВП четырнадцать двенадцать М два | ВП fourteen twelve М two | ВП 十四 十二 М 二 |
| `2 кВт·ч` | два киловатт-часа | two kilowatt-hours | 两千瓦时 |
| `5 Н·м⁻²` | пять ньютонов на квадратный метр | five newtons per square meter | 五牛顿每平方米 |
| `2 µF` | два микрофарада | two microfarads | 两微法拉 |
| `5 公里` | пять километров | five kilometers | 五千米 |

Open **My dictionaries** in **Text**, **Markings** or **Quantities** to create, edit, test, enable and reorder local dictionaries. Each entry has Russian, English and Chinese readings. The [optional example](examples/dictionaries.json) covers a term, factory fields, a numbered template and a unit with grammatical forms. See [руководство по словарям](Docs/dictionaries-ru.md) and [the dictionary API](Docs/api-v1.md#user-dictionaries). Local dictionaries are saved separately from the request and do not travel with copied request JSON.

Search the desktop dictionary by abbreviation, name in any of the three languages or OKEI code. The installed tables contain 2,505 entries and 14,384 input spellings, including explicit code forms. The engine can also read composed units. Conversion distinguishes `mA` from `MA`. To resolve collisions such as `pc`, set `context.unit` to `pcs` or `ОКЕИ:796` for pieces. Numeric values keep their original scale.

## Examples

[Open the offline formula gallery](Docs/examples.html) for 30 examples. Choose a language and expand any card for the input, all four formats and the calculation settings. The gallery needs a browser with MathML support.

$$
\int_0^1 x^2\,\mathrm{d}x=\frac{1}{3}
\qquad
\frac{\partial^2}{\partial x\,\partial y}\left(x^2 y^3\right)=6xy^2
\qquad
\lim_{x\to0}\frac{\sin x}{x}=1
$$

Define a LaTeX command inline, for example `\newcommand{\sq}[1]{(#1)^2}\sq{3+4}`, or put the definition in **LaTeX macros** and use `\sq{3+4}` in the editor. **Evaluate** returns `49`. For the same calculation with semantic input, paste `<apply><power/><apply><plus/><cn>3</cn><cn>4</cn></apply><cn>2</cn></apply>` in **Content**. See the [API examples](Docs/api-v1.md#macros-and-semantic-input).

To export Strict Content MathML, choose **Strict** under **Content MathML profile** in the context settings and copy **Content**. In the API, use `context.content_profile="strict"`. The default **Standard** profile preserves validated source markup in source mode. See [the two export profiles](Docs/notation-v1.md#content-export-profiles) for details.

| Task | Input | Result |
| --- | --- | --- |
| Russian agreement | `2`, nominative, `книга` | две книги |
| English ordinal | `21` | twenty-first or 21st |
| Chinese fraction | `3/4` | 四分之三 |
| Chinese words to digits | `一万零一` | `10001` |
| English date | `29.02.2024` | February twenty-ninth, two thousand twenty-four |
| Russian currency | `1,02 ₽` | один рубль две копейки |
| Russian telephone | `123-04-00 доб. 005` | сто двадцать три, ноль четыре, ноль ноль, добавочный ноль ноль пять |
| US English time | `14:05` | two oh five PM |
| Chinese currency | `0.05 CNY` | 五分 |
| English code | `007` | zero zero seven |
| Russian expression | `x+2` | Икс плюс два. |
| MathML to LaTeX | `<math><msqrt><mi>x</mi></msqrt></math>` | `\sqrt{x}` |
| Exact evaluation | `\frac{1}{2}+\frac{1}{3}` | `5/6` |
| Integral | `∫₀¹ x² dx` | `1/3` |
| Partial derivative | `∂²/∂x∂y{x²*y³}` | `6*x*y^2` |
| Function at a point | `f′(2)` with `bindings=f(t)=t^3` | `12` |
| Limit | `lim_{x→0} sin(x)/x` | `1` |
| Quantified comparison | `∀x∈ℝ:x²≥0` | `true` |
| Linear system | `{x+y=3;x-y=1}` | `x=2, y=1` |

All 18 input classes are listed in the [coverage matrix](Docs/catalog-v1.md). See the [formula dictionary](Docs/math-v1.md) and [notation guide](Docs/notation-v1.md) for accepted operators, XML elements, LaTeX commands and the limits of reverse parsing. Ambiguous dates such as `03/04/2025` return candidates. Unsupported constructs return diagnostics.

## Build from source

Use Rust 1.101.0 or later, edition 2024, and a system linker. On Windows use MSVC and the Windows SDK. The GUI uses eframe and OpenGL. Chinese text requires a system font with CJK coverage. Linux requires a graphical X11 or Wayland session and OpenGL. See the [verification report](Docs/acceptance.md) for the actual platform checks.

The first build needs access to crates.io and GitHub for the [pinned accessibility dependencies](Docs/acceptance.md#dependency-health-and-resource-limits). Run `cargo fetch --locked` once to cache them for subsequent offline builds.

```sh
cargo build --locked --release --bins
cargo run --locked --release --bin numera-gui
cargo run --locked --release --bin numera-http
```

Executables appear in `target/release`. Default features include `gui`, `cli` and `http`. To build just the CLI, run `cargo build --locked --release --no-default-features --features cli --bin numera`. Use the corresponding feature and binary names for the other interfaces. Use `default-features = false` for the library alone.

## Command line

Run `.\numera.exe` in the Windows program directory, `./numera` in a Unix directory or `cargo run --locked --` in the source tree in place of `numera`.

```sh
numera render -k expression -f mathml '\sqrt{x^{2}+1}' --plain
numera render -k expression -f latex '<math><msup><mi>x</mi><mn>2</mn></msup></math>' --plain
numera render -k expression -f evaluate '\frac{1}{2}+\frac{1}{3}' --plain
numera render -k expression -f unicode '\sum_{i=1}^{n} i^2' --plain
numera render -k expression -f evaluate '∫₀¹ x² dx' --plain
numera render -k expression -f evaluate 'f′(2)' --set 'bindings=f(t)=t^3' --plain
numera parse -k expression -l zh-CN -f evaluate '积分下限零上限一被积函数艾克斯的二次方对艾克斯积分结束' --plain
numera render 12,50 -k decimal --plain
numera render 'α=30°' -k text -l ru-RU --plain
numera render 'ВП14-12М2, 220 В, 50 Гц.' -k marking -l ru-RU --plain
numera check-dictionary examples/dictionaries.json
numera render 'ВП14-12М2' -k marking --dictionary examples/dictionaries.json -l ru-RU --plain
numera render '2 мА' -k unit -l en-US --plain
numera render '2' -k unit --set 'unit=кВт·ч' -l zh-CN --plain
numera units '千瓦' -l ru-RU
numera render 2 --set noun=книга --set case=nominative --plain
numera render -l ru-RU -k code --set purpose=phone '+7 (495) 123-04-00' --plain
numera parse -l en-US -k code --set purpose=phone 'five five five oh one oh oh' --plain
numera render -l zh-CN -k code --set purpose=phone '110转105' --plain
numera --ui-language ru-RU render 4 -k ordinal -f mixed --interactive
numera parse 'twenty-one' -l en-US
numera parse 'three quarters' -l en-US -k fraction --syntax latex --plain
numera batch examples/queries.jsonl
numera schema
numera catalog
```

JSON is the default output. `--plain` prints just the primary text on success. `request` and `batch` accept a filename or read stdin. A batch uses UTF-8 JSON Lines with one reply per line. The exit code is `0` for success, `3` for clarification and `2` for errors. Failed lines do not stop the rest of the batch.

## Server

Choose **Server** in the desktop app or run `numera-http gui` to configure listeners, access, TLS and limits. Nothing listens until you click **Start**. The server stays up while you use the converter. The app and CLI read the same JSON settings. See [Настройка и администрирование сервера](Docs/server-ru.md) for all settings, commands and examples.

Run `numera-http` to serve immediately on `127.0.0.1:8787`. In a terminal this also opens the administration console. Enter `help` to see commands. To select a mode explicitly, use `numera-http console` for interactive control or `numera-http serve` for unattended operation. Try a conversion in another PowerShell terminal.

```powershell
$body = '{"locale":"en-US","ui_language":"en-US","kind":"expression","input":"<math><msqrt><mi>x</mi></msqrt></math>","form":"latex"}'
Invoke-RestMethod -Uri 'http://127.0.0.1:8787/v1/convert' -Method Post -ContentType 'application/json' -Body $body
```

HTTP/1.1 and HTTP/2 share a port with WebSocket, JSON-RPC 2.0, JSON Lines batches and [gRPC using Protobuf](api/numera.proto). Configure `--tls-cert` and `--tls-key` for HTTPS, WSS and encrypted TCP. Use `--tls-client-ca` to require client certificates. Additional listeners support JSON Lines over TCP, Unix sockets and Windows named pipes.

The following commands create a fresh local profile with bearer authentication. Store the files in a private directory. Use HTTPS for network access. Every non-loopback listener requires a token, and non-loopback TCP also requires TLS.

```sh
numera-http token access.token
numera-http init --config numera-server.json --token-file access.token --require-token
numera-http check --config numera-server.json
numera-http console --config numera-server.json
```

While the server is running, try `set max_connections 32`, `diff` and `check`. Use `restart` to apply the draft or `revert` to discard the changes without closing connections. Use `save` to persist settings, `status` for the live counters and `show active` for the running configuration. The GUI has the same draft and restart behavior.

For the service endpoints, authentication, limits, HTTP status codes and clarification retries, see the [API contract](Docs/api-v1.md#transports).

## Rust library

Use `numera = { path = "../numera", default-features = false }` with the path to this package.

```rust
use numera::{Context, Locale, Options, Outcome, Syntax, read_expression, render};

fn main() -> Result<(), numera::Error> {
    let answer = render(42, Locale::En, Options::default(), Context::new())?;
    if let Outcome::Complete(data) = answer {
        assert_eq!(data.text, "forty-two");
    }
    let formula = read_expression("<math><msqrt><mi>x</mi></msqrt></math>",
        Syntax::Mathml, Locale::En, Options::default(), Context::new())?;
    if let Outcome::Complete(data) = formula {
        assert_eq!(data.notation.unwrap().latex, r"\sqrt{x}");
    }
    Ok(())
}
```

Use strings for large integers and exact decimals. Other entry points include `convert`, `parse_words`, `parse_request`, `convert_json`, `catalog` and `schemas`. Run `cargo doc --locked --no-deps` for local Rust documentation.

## Development

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-features --all-targets -- -D warnings
cargo test --locked --all-features
cargo test --locked --no-default-features
cargo run --locked --release --no-default-features --example benchmark
```

[Add a language](Docs/languages.md) · [CI, runner updates and releases](Docs/ci.md) · [Plan](Docs/PLAN.md) · [Specification](Docs/tz_chislitelnye_rust.md) · [Sources](Docs/sources-v1.md) · [Checks and metrics](Docs/acceptance.md) · [Changelog](CHANGELOG.md) · [Apache-2.0](LICENSE)
