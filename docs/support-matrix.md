# Support matrix

| Input or feature | Support |
| --- | --- |
| `.rt` with explicit `#![dialect(Rust)]` | Narrow subset, subject to conversion checks. |
| Plain `.rs` files | Accepted by the CLI and subject to the same safety checks. |
| Simple unsigned integer equality contracts | Checked mode handles specific whitespace-delimited `requires { x ≡ 7 }` and `ensures { result ≡ 7 }` forms on plain free functions. The constant must fit the parameter or return type. Postconditions also require an unsigned return type and a single integer literal or identifier as the body. |
| AnTT files, complex proofs, ghost syntax, verification attributes | Manual migration and independent verification required. |
| Numeric Rattle entry point, unsafe code and unsafe attributes such as `#[unsafe(no_mangle)]` | Manual migration required. |
| Platform-specific libraries and Rattle standard-library differences | Review APIs and dependencies, migrate them manually, and test on relevant targets. |

The integration suite assesses six unmodified [upstream fixtures](../tests/fixtures/official/README.md). Four convert and run in strict mode, and their stdout matches upstream's `expected.txt`. Two are rejected for a numeric entry point and for verification attributes, postconditions and a missing standalone Rust dialect declaration, respectively.

See [installation](installation.md) for the binary platform matrix and the [migration guide](migration-guide.md) for project validation.
