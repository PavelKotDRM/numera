# Numera development plan

The [specification](tz_chislitelnye_rust.md) defines the original scope. The work proceeds from a bounded reference catalog to the shared engine, interfaces and verification. The local delivery includes workflow definitions. Publishing to a remote repository or package registry and approving a v1 release are separate decisions.

## Initial working build 0.1.0

| Step | Deliverable | Verification |
| --- | --- | --- |
| 1. Research | Establish the toolchain, prototype the stack, document the grammar and direction matrix and resolve conflicting examples | Check dependencies, dimensions and a test build against sections 1–4 of the specification |
| 2. Core | Define requests, results, original spelling, value, precision, diagnostics and resource policy | Unit tests for grammar, numeric bounds, typed floats and clarification retries |
| 3. Languages | Implement ru-RU, en-US and zh-CN, numeric and applied classes, the expression AST and limited evaluator | Reference cases, generated inputs, round trips, collisions and unknown input |
| 4. Interfaces | Provide Rust API, CLI with batches, HTTP with schemas and a desktop app | Compare shared requests across entry points and start the programs |
| 5. Acceptance | Record rule versions, instructions, metrics, packages and verification results | Check the matrix, formatting, Clippy, dependency audit, boundary cases and rejections |

The [catalog](catalog-v1.md), [formula dictionary](math-v1.md) and [source register](sources-v1.md) document the implemented scope. The probe in `examples/probe.rs` exercised eframe, Axum and large values. The first release candidate supported 179 combinations. The [API contract](api-v1.md) covers the shared protocol. The desktop app gained persistent dark, light and system theme settings.

## Mathematical formats and language modules in 0.2.0

| Step | Deliverable | Verification |
| --- | --- | --- |
| 6. Define exchange formats | Record the W3C and AMS subset, modes, XML limits and language module contract | Review [notation](notation-v1.md), accepted inputs and explicit rejections |
| 7. Implement notation | Share one tree for LaTeX and MathML. Add conversions for ten mathematical classes | Compare re-imported trees, readings and exact values. Reject active or malformed input |
| 8. Separate language modules | Register packs with shared algorithms, dictionaries, custom rules and capabilities | Register a test language and check that disabled directions stay unavailable |
| 9. Update interfaces | Add desktop syntax switching, preview and copying. Expose both formats through CLI, batches and HTTP | Compare results and test theme changes, preview and clipboard output |
| 10. Update reference data | Extend the fixtures, schemas, examples and [language guide](languages.md) | Check all 239 combinations, documented examples and packaged samples |
| 11. Localize the application | Select messages independently of readings. Cover English, Russian and Simplified Chinese | Test the desktop app, CLI and JSON responses. Check translation keys and placeholders during compilation |
| 12. Translate repository text | Write documentation, the specification and operational messages in English. Retain native examples, dictionaries and translations | Review repository files, execute examples and check local links |
| 13. Prepare GitHub delivery | Add native build jobs, artifact verification, rolling hosted images, action updates and gated release | Lint the workflow files and exercise Windows build, test and package checks locally |
| 14. Verify and package | Assemble the integrated programs and source archive with reproduction instructions | Separate local measurements and cross-builds from future hosted checks in the [verification report](acceptance.md) |
| 15. Update Linux accessibility | Migrate the AT-SPI adapter to zbus 6 and remove the three unmaintained crates | Audit the lock file with warnings denied, rebuild the applications, run the Linux tests and check the accessibility tree |

See the [changelog](../CHANGELOG.md) for rule revisions and [CI guide](ci.md) for the future GitHub checks. No remote run, push, tag or release is part of this local delivery.
