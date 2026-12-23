# Repository import · v0.6.1

Open the [Playground](https://unrattle.online/playground/) (GitHub Pages mirror: [wnzai.github.io/unrattle/playground](https://wnzai.github.io/unrattle/playground/)). On Android use the browser's Install app or Add to Home screen action. Allow the first online visit to finish caching, then reload offline. Storage eviction or clearing site data requires another online visit. Only the Playground shell, examples and converter are cached. Save your ZIP before leaving. The home page and GitHub imports require connectivity.

## Offline kit and automation

Download **unrattle-offline-pwa-and-node** from the CI run. Extract the artifact, run `python3 -m http.server 8770 --bind 127.0.0.1` there and visit `http://127.0.0.1:8770/playground/`. The separate [Android test APK](../android/README.md) is available from the same CI run. The same kit includes a headless command for Node 22.13+.

```sh
node playground/pack.mjs ./my-folder result.zip
node playground/pack.mjs ./source.zip converted.zip
node playground/pack.mjs https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency words.zip
```

From a checkout build with `sh scripts/build-wasm.sh` first and use `site/playground/pack.mjs`. The native CLI also accepts public HTTPS GitHub repository URLs (`https://github.com/<owner>/<repo>`) and `/tree/<ref>/<subdir>` URLs via `codeload.github.com` ZIP archives (up to 256 MiB, with zip-slip and entry-count limits), automatically discovering and batch-converting Rattle crates alongside its single-file `.rt` URL and local directory interface. The kit refuses existing output files. A blocked conversion exits nonzero with a report-only ZIP. Input failures also exit nonzero. Extract successful results into a new directory, review MIGRATION.md and all generated sources, then use `cargo run --offline` for trusted binaries or `cargo check --offline` for libraries. Conversion checks syntax. It cannot guarantee compilation, infer arbitrary dependencies or transfer proofs. Cargo runs without isolation.

## Scope and limits

- Paste a public HTTPS GitHub repository or `/tree/REF/path` URL. Use a SHA or single-component branch and simple ASCII URL paths. The importer resolves a commit, lists its tree, then fetches relevant files at that SHA. Select one crate for a monorepo. No private credentials, redirects, submodules or build scripts are used. API rate limits apply. Network imports contact api.github.com and raw.githubusercontent.com, revealing the requested paths and your IP. Local files are processed locally. Share links contain source code.
- The importer reads UTF-8 .rt, .rs, .antt and the root BUILD.bazel. Hidden directories and target are skipped. Use src/main.rt or src/lib.rt, their Rust equivalents, or a single top-level source. Simple Bazel deps assignments outside the supported standard library are flagged for manual review. Starlark is never evaluated. Other files, including assets and existing manifests, are omitted.
- Up to 256 source files including BUILD.bazel, 1 MiB combined. Network timeout 60 seconds. Up to 12 directory components and 8 MiB per metadata response (16 MiB total). Cancel stops pending imports before conversion. Synchronous WASM conversion itself cannot be interrupted.
- ZIP input accepts stored and deflated entries. Limits are 16 MiB input, 4,096 entries, 32 MiB declared expansion and 512 characters per path. Source CRC and expanded length are verified in memory. Links, ambiguous paths, encrypted sources and ZIP64 are unsupported. Browser folder pickers expose files through browser APIs and cannot reliably identify filesystem links.
- Reproduce the two pinned live imports with `sh scripts/check-repositories.sh` after the WASM build. The Anthropic word count must match the vendored output. The Rust Book chapter 12 listing must compile both files and print the query. The upstream example has an unfinished search function and emits unused-variable warnings.
