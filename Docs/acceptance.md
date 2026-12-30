# Verification of Numera 0.2.0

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
