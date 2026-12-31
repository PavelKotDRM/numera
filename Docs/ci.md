# GitHub builds, runner updates and releases

The files under `.github` are ready for a future push. This delivery is local. No workflow has been run on GitHub for these changes. The [verification report](acceptance.md) records the local checks.

## Continuous integration

[Build and verify](../.github/workflows/ci.yml) runs for pushes to branches, pull requests, merge queues, manual requests, the release workflow and a weekly schedule.

| Stage | Where it runs | Checks |
| --- | --- | --- |
| Quality | `ubuntu-latest` | Formatting, library tests, reproducible offline formula and unit pages, CLI/HTTP/GUI in isolation, Clippy with and without default features, documentation with warnings as errors, `cargo audit --deny warnings` |
| Build | `ubuntu-latest`, `windows-latest`, `macos-latest` | Update stable Rust, fetch locked dependencies, run native release tests, build all binaries, validate both JSON schemas and responses, create packages and upload artifacts |
| Verify | A new hosted VM on each matching OS | Check archives, hashes and the Protobuf contract, compare schemas and catalog with the binary, run every JSON Lines example, compare CLI, authenticated HTTP, JSON-RPC and batch results and inspect the packaged Linux GUI over AT-SPI |
| Source verification | Linux verification job | Extract the source archive in the runner's temporary directory and run the standalone library tests there |
| Verified builds | `ubuntu-latest` | Require quality, the entire build matrix and the entire verification matrix to succeed |

The workflows use a read-only repository token for CI and disable persisted checkout credentials. The program checks use a loopback address and a temporary port. The GUI is built and its widgets are exercised with synthetic egui frames, so CI can run without an interactive desktop. A native interactive window still warrants a manual check for each OS. Build artifacts are retained for 14 days.

The layout checks cover the transition to two columns at 920 points, including a 924-point frame in each interface language. The notation selector measures the active font and fits its labels to the available column. A second test uses wider glyphs to cover the DejaVu Sans overflow even on machines with different system fonts.

On macOS, `scripts/ci_build.py` passes `--test-threads=1` to the Rust test harness. This reduces scheduling delays between concurrent tests on a shared runner. All tests run once, including tests that explicitly start concurrent requests. The 250 ms conversion deadline and the test harness defaults on Windows and Linux remain unchanged.

The HTTP feature generates gRPC bindings from [the packaged service contract](../api/numera.proto) with `protox` during the build. No system `protoc` is needed. Native tests use temporary certificates and local sockets. The packaged server check clears inherited Numera settings and uses a fresh random bearer credential on an ephemeral loopback port.

The Linux verifier checks the dependency index for AccessKit, AT-SPI and zbus 6 or later. It rejects the three [retired crates](acceptance.md#dependency-health-and-resource-limits). After checking file hashes, it starts the packaged GUI in Xvfb with a private D-Bus session and a temporary home. The [accessibility check](../scripts/check_atspi.py) reads the [AT-SPI cache](https://gnome.pages.gitlab.gnome.org/at-spi2-core/devel-docs/doc-org.a11y.atspi.Cache.html) until Numera, all seven task buttons, My dictionaries, JSON and Server appear. A missing tree, early exit or timeout fails the job.

Once the workflows have been pushed and Actions is enabled, inspect **Actions → Build and verify**. The build summary includes OS, architecture, hosted image identifiers, tool versions and archive hashes. Use **Verified builds** as the required status check in the default branch ruleset after the first successful run. This repository setting is separate from the workflow files.

## What stays up to date

- **Hosted images and runner software.** The workflow uses GitHub's rolling `ubuntu-latest`, `windows-latest` and `macos-latest` labels for both build and verification. GitHub maintains the runner agent, refreshes the images and migrates these labels as new stable images become available. Image rollouts can be gradual. Check `ImageOS` and `ImageVersion` in the job summaries. See [GitHub-hosted runners](https://docs.github.com/en/actions/concepts/runners/github-hosted-runners) and the [runner image release tracker](https://github.com/actions/runner-images).
- **Scheduled verification.** The default branch runs the same matrix every Tuesday at 05:27 UTC, even in a week without commits. This detects regressions after image or stable toolchain changes. A schedule is a target start time and can be delayed by GitHub.
- **Actions.** External actions use full commit SHAs with readable version comments, following [GitHub's security guidance](https://docs.github.com/en/actions/reference/security/secure-use). [Dependabot](../.github/dependabot.yml) checks the workflow pins on Mondays at 04:10 UTC and groups updates to official actions. Review the upstream changes and the CI results before merging. See [automatic action updates](https://docs.github.com/en/code-security/how-tos/secure-your-supply-chain/secure-your-dependencies/auto-update-actions).
- **Rust and dependencies.** Build jobs explicitly update stable Rust. Cargo uses `--locked` for the project. Dependabot checks Cargo on Mondays at 04:30 UTC, grouping minor and patch updates for review. These settings do not auto-merge changes. Update the MSRV and compatibility report deliberately when raising the minimum version.
- **Python.** Builds use the current stable Python 3 available through `actions/setup-python`. The project scripts require 3.11 or newer and the schema check uses `jsonschema>=4.23,<5`.

## Tagged delivery

[Release](../.github/workflows/release.yml) accepts a pushed stable `vX.Y.Z` tag matching `Cargo.toml`. It reuses the full CI workflow for that tag. Publication depends on all jobs passing. Branch pushes, pull requests and scheduled checks cannot create a release.

The publication job uses the `github-releases` environment. Configure reviewers and permitted tags there if an approval gate is desired. Configure tag rules separately to limit who may create version tags. Environment approval rules are repository settings. The workflow itself checks the tag and the package set.

The job downloads the tested Windows x64 ZIP, Linux x64 tarball, macOS tarball for the native runner architecture and source ZIP. It requires exactly four packages, writes and verifies a separate `SHA256SUMS.txt` for those archives, and uses [gh release create](https://cli.github.com/manual/gh_release_create) with the existing tag and generated notes. No binary is rebuilt during publication.

The publish job has write permissions for release content and attestations, plus OIDC token access. For public repositories it generates [artifact provenance](https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations) with [actions/attest](https://github.com/actions/attest). For a private or internal repository, set the Actions variable `NUMERA_ATTESTATIONS=true` only when the GitHub Enterprise Cloud plan supports it. Archive checksums and native verification run regardless. A checksum detects file changes. Use an attestation from a trusted repository to check the publisher and workflow identity.

## Reproduce the checks locally

In a Python environment with Rust and a platform linker available, use the following commands at the repository root. The build script detects the host, runs release tests and schema checks and writes to `target`. Windows uses a statically linked C runtime. Linux also creates the source ZIP.

```sh
python -m pip install 'jsonschema>=4.23,<5'
cargo fetch --locked
python scripts/ci_build.py
```

Pass `--offline` to `ci_build.py` after caching the crates and Git revisions. To reproduce the dependency audit, install `cargo-audit` with `cargo install cargo-audit --locked` and run `cargo audit --deny warnings`. Review the [pinned revisions](acceptance.md#dependency-health-and-resource-limits) when updating GUI dependencies.

Use `--native` only on trusted files. Omit both execution flags to verify hashes and contents on a different OS. The Linux GUI test requires Xvfb, xauth, mcookie, dbus-run-session, gdbus, AT-SPI and Mesa. The [workflow](../.github/workflows/ci.yml) lists the Ubuntu packages.

```sh
# Linux x64
python scripts/verify_package.py --native --atspi target/Numera-0.9.1-linux-x64.tar.gz target/Numera-0.9.1-source.zip
# Windows x64
python scripts/verify_package.py --native target/Numera-0.9.1-windows-x64.zip
# Apple Silicon
python scripts/verify_package.py --native target/Numera-0.9.1-macos-arm64.tar.gz
```

Use `actionlint .github/workflows/ci.yml .github/workflows/release.yml` to check workflow syntax locally. [The Dependabot schema](https://www.schemastore.org/dependabot-2.0.json) can validate the parsed YAML. These checks do not establish that a hosted run occurred.

### Offline guides

Regenerate the guides after changing examples, names, aliases, reading rules or the package version. Run `cargo run --locked --no-default-features --example gallery` and `cargo run --locked --no-default-features --example units`. Add `-- --check` to compare without writing. [Documentation tests](../tests/docs.rs) compare unit names, example readings, spellings and OKEI assignments with the installed catalog in all three languages. The release verifier also checks the packaged lookup endpoint against the CLI.

### Independent MathML checks

The [PowerShell 7 validator](../scripts/validate_mathml.ps1) reads all five XSD files in the [W3C MathML 3 directory](https://www.w3.org/Math/XMLSchema/mathml3/) from a local folder. It disables external resolution, validates the displayed formulas in the offline gallery and checks Presentation and Content output for both profiles. The Rust [strict tests](../tests/strict_export.rs) also check the restricted vocabulary and round trips. The W3C files are not redistributed with Numera.

```powershell
python scripts/generate_entities.py --check
cargo run --locked --no-default-features --example gallery -- --check
./scripts/validate_mathml.ps1 -SchemaDirectory ./target/w3c -Cli ./target/release/numera.exe
```
