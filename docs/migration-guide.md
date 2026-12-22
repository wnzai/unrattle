# Migrate a Rattle project

Start with a separate output directory. The CLI requires a new or empty output location. Prefer a directory input for projects with modules or AnTT sidecars.

```sh
unrattle convert my-rattle-project --out audit --audit
```

Read `audit/MIGRATION.md` for each file, line and reason. An audit can exit successfully while reporting blockers. Triage AnTT files, complex proofs, ghost code, verification attributes and platform-specific libraries as manual migration work. Keep the original sources as a reference for proof obligations and expected behavior. Eligible `fn main() -> u8` entry points are lowered to `std::process::ExitCode`, while non-`u8` or `#![no_std]` numeric entry points require manual migration.

After addressing blockers, run strict conversion:

```sh
unrattle convert my-rattle-project --out migrated
cd migrated
cargo check
cargo test
```

Strict conversion reports blockers on stderr and writes nothing if blocked. If you need runtime assertions for eligible contracts, run the conversion with `--checked` and review the inserted assertions in the generated code. Recheck dependency declarations and platform-specific APIs, and run representative workloads on the deployment targets. Formal verification requires a separate review and verification step.

For a small example, see [prime_explorer](../tests/fixtures/official/first_programs/prime_explorer/src/main.rt) and the [fixture results](../tests/fixtures/official/README.md).
