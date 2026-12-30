# Numera

Numera reads numbers and mathematical expressions in Russian, US English and Simplified Chinese. It also recovers values from supported spoken forms. The desktop app, Rust library, CLI and HTTP service share one conversion engine. The desktop app works offline.

Package `0.2.0` uses rules `1.1.0`. The [working catalog](Docs/catalog-v1.md) defines the grammar, vocabulary and ranges for review.

## Open the desktop app

Extract the archive and run **`numera-gui.exe`** on Windows or **`numera-gui`** on Linux and macOS. The portable Windows x64 package includes the C runtime. To start from source, run `cargo run --locked --release --bin numera-gui`. The desktop app runs independently of the HTTP service.

1. The editor opens on `\frac{x^{2}+1}{2}`. Choose **LaTeX** or **MathML** to convert the current formula. The result pane shows a native preview and the reading. **Text** accepts plain notation such as `sqrt(x^2+1)`.
2. Select **To words** or **From words**, a reading language and a type. Try `12,50`, `3/4` or `90 km/h`. More examples appear below the editor and in **Help**.
3. **As written** keeps significant spelling details. **Value** normalizes them. Russian `12,50` can be read as “двенадцать целых пятьдесят сотых” or “двенадцать целых пять десятых” respectively.
4. If the result asks for context, supply the missing fields and choose **Apply**. For Russian `4` in **Digits and letters**, dative and masculine produce `4-му`.
5. **Copy** takes the main result. **LaTeX** and **MathML** under the result copy the corresponding markup. With **Evaluate**, Copy takes the exact answer while both markup buttons copy the formula. **Details** shows the value, rules, context and syntax tree.
6. The top menu controls the **interface language** independently of the reading language. Choose the **Dark**, **Light** or **System** theme there. The first launch follows the operating system where possible. Numera saves these preferences and keeps inputs, results and editing history in memory only.

The **JSON** editor accepts complete requests, including `f32` and `f64` values. Try a line from [examples/queries.jsonl](examples/queries.jsonl). Changing direction reuses a compatible result. Switching back before editing restores the original request and spelling.

## Examples

| Task | Input | Result |
| --- | --- | --- |
| Russian agreement | `2`, nominative, `книга` | две книги |
| English ordinal | `21` | twenty-first or 21st |
| Chinese fraction | `3/4` | 四分之三 |
| Chinese words to digits | `一万零一` | `10001` |
| English date | `29.02.2024` | February twenty-ninth, two thousand twenty-four |
| Russian currency | `1,02 ₽` | один рубль две копейки |
| English code | `007` | zero zero seven |
| Russian expression | `x+2` | икс плюс два |
| MathML to LaTeX | `<math><msqrt><mi>x</mi></msqrt></math>` | `\sqrt{x}` |
| Exact evaluation | `\frac{1}{2}+\frac{1}{3}` | `5/6` |

All 16 input classes are listed in the [coverage matrix](Docs/catalog-v1.md). See the [formula dictionary](Docs/math-v1.md) and [notation guide](Docs/notation-v1.md) for accepted operators, XML elements, LaTeX commands and the limits of reverse parsing. Ambiguous dates such as `03/04/2025` return candidates. Unsupported constructs return diagnostics.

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
numera render 12,50 -k decimal --plain
numera render 2 --set noun=книга --set case=nominative --plain
numera --ui-language ru-RU render 4 -k ordinal -f mixed --interactive
numera parse 'twenty-one' -l en-US
numera parse 'three quarters' -l en-US -k fraction --syntax latex --plain
numera batch examples/queries.jsonl
numera schema
numera catalog
```

JSON is the default output. `--plain` prints just the primary text on success. `request` and `batch` accept a filename or read stdin. A batch uses UTF-8 JSON Lines with one reply per line. The exit code is `0` for success, `3` for clarification and `2` for errors. Failed lines do not stop the rest of the batch.

## HTTP

Start `numera-http`. By default it binds to `127.0.0.1:8787`. In a separate PowerShell 7 terminal, try a MathML conversion.

```powershell
$body = '{"locale":"en-US","ui_language":"en-US","kind":"expression","input":"<math><msqrt><mi>x</mi></msqrt></math>","form":"latex"}'
Invoke-RestMethod -Uri 'http://127.0.0.1:8787/v1/convert' -Method Post -ContentType 'application/json' -Body $body
```

`GET /v1/schema` returns both schemas. `GET /v1/catalog` lists supported languages, forms, fields, examples and limits. Binding outside loopback requires `NUMERA_TOKEN`. See the [API contract](Docs/api-v1.md) for authentication, limits, HTTP status codes and clarification retries.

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
