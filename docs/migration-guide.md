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

## Unsupported categories, migration examples and recovery paths

Strict mode never silently drops proofs, weakens concurrency bounds, or emits `unsafe`. When conversion stops (exit status `1`, nothing written), run `--audit` to inspect every blocker in `MIGRATION.md`, then apply the corresponding manual migration below:

### 1. AnTT proof files & verification contracts (`proofs/*.antt`, `#[total]`, `#[never_panics]`, `requires`/`ensures`)
- **Why rejected:** Generated Rust does not inherit Rattle's formal verification guarantees.
- **Recovery:** Keep `proofs/*.antt` beside the crate as a specification reference. Remove or replace verification clauses with explicit Rust tests or runtime checks (or use `--checked` for the supported unsigned equality subset), and run independent verification (e.g. unit/property tests, Kani, or Verus).

### 2. Pinned references & `pin` parameters (`&pin mut self`, `fn finish(pin self)`)
- **Why rejected:** Rust has no built-in `&pin` syntax or `Future::finish` method, and polling an unpinned future requires `std::pin::pin!`.
- **Migration example:**
  ```rust
  // Before (Rattle):
  // fn poll(&pin mut self, cx: &mut Context<'_>) -> Poll<()> { ... }
  // fn finish(pin self) {}

  // After (standard Rust):
  fn poll(self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<()> {
      // use self.get_mut() when Self: Unpin, or pin-project for !Unpin fields
      todo!()
  }
  ```

### 3. `async` `Send` precise-liveness across `.await` (`many_awaits`)
- **Why rejected:** `rustc` keeps a reassigned `mut` local holding a `!Send` value (`Rc`, `MutexGuard`, `*mut`/`*const`) in the future's `Send` check across `.await` even if it was moved out before `.await`. Automatically splitting bindings can alter drop order relative to intervening `Drop` locals.
- **Migration example (review drop order first):**
  ```rust
  // Before (Rattle):
  // let mut unshared = Rc::new(1u32);
  // let a = *unshared; drop(unshared);
  // step().await;
  // unshared = Rc::new(2u32);

  // After (standard Rust, preserves + Send):
  {
      let unshared = std::rc::Rc::new(1u32);
      let _a = *unshared;
  } // dropped before .await
  step().await;
  {
      let unshared = std::rc::Rc::new(2u32);
      let _b = *unshared;
  }
  ```

### 4. `dyn Trait` with `async fn` in trait (`language/hidden/stores`)
- **Why rejected:** Rust traits declaring `async fn` (without `where Self: Sized`) are not dyn-compatible.
- **Migration example:** Return `std::pin::Pin<Box<dyn std::future::Future<Output = T> + '_>>` (or adopt the `async-trait` crate) and pin-box concrete futures in each impl.

### 5. `unsafe` code & `#[unsafe(...)]` attributes
- **Why rejected:** UnRattle requires human review of every safety invariant and proof obligation.
- **Recovery:** Run `--audit` to resolve all other blockers first, isolate the `unsafe` block behind a minimal safe Rust module boundary with documented `// SAFETY:` invariants, and test under Miri where applicable.

### 6. `BUILD.bazel` `debug_assertions`, `crate_features`, `crate_env` & external `deps`
- **Why rejected:** Those settings change conditional compilation or require external Cargo dependencies outside the input tree.
- **Recovery:**
  - `debug_assertions`: configure `[profile.dev]` / `[profile.release]` (or `[profile.dev.package.<dep>]`) `debug-assertions = false/true` in `Cargo.toml` and test both profiles.
  - `crate_features`: add `[features]` (`default = ["loud"]`, `loud = []`) in `Cargo.toml` and pass `--features`.
  - `crate_env` / `env!`: emit `println!("cargo:rustc-env=KEY=VAL");` from a `build.rs` script, or switch to `std::env::var`.
  - External `deps`: convert each external Rattle crate separately and add it under `[dependencies]` as a `path = "..."` dependency.

### 7. Plain Rattle files without `#![dialect(Rust)]`, named impl aliases, and C FFI
- **Why rejected:** Plain Rattle uses linear drop semantics (`#[derive(Drop)]`), named impl aliases (`impl Trait for T as Alias`), or C `cc_deps` that do not map 1:1 to standard Rust.
- **Recovery:** Migrate named impl aliases to newtype wrapper structs (`struct Alias(T);`), migrate C FFI via `build.rs` + `cc`/`bindgen`, and add `#![dialect(Rust)]` only after verifying Rust overflow, drop, and panic semantics match your program.

### Symbolic links

Local inputs, ZIP archives, and GitHub trees containing symbolic links are rejected. The error names the entry and asks you to replace it with a regular file, then retry the import.

### Import path depth

CLI and Playground accept source paths up to 256 segments. Deeper paths are rejected with the entry path and a next step to move the source closer to the selected root.
