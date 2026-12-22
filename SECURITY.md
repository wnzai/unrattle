# Security policy

## Reporting a vulnerability

Use **Report a vulnerability** on the [repository security page](https://github.com/wunianze666-netizen/unrattle/security) if available. If the button is absent, open a [public issue](https://github.com/wunianze666-netizen/unrattle/issues/new) titled “Private security contact requested” with only a request for a private channel. Wait for a maintainer to arrange that channel before sending technical details.

Privately include the affected version, platform, impact and a minimal sanitized reproduction. Do not post private source, credentials, shared-code URLs or vulnerability details in public issues. Test against the latest stable release when possible.

## Trust boundaries

- Local CLI inputs require no network. Explicit GitHub .rt URLs use curl to fetch a public file via HTTPS from raw.githubusercontent.com. Redirects are refused and downloads are limited to 1 MiB and 15 seconds. Pin a reviewed commit before using a remote URL with `--check` or `--run`. Conversion reads input files and follows source symlinks. Check the input tree and link destinations before converting. Reports and generated files can contain source excerpts.
- Running Cargo on generated code can execute arbitrary code. The `--check` and `--run` options pass `--offline` to Cargo. This does not sandbox the program or prevent its own network or filesystem access. Review the project first and isolate untrusted builds and programs. Conversion checks syntax only. It does not establish dependency safety or equivalent behavior.
- The Playground runs WebAssembly locally. Its content security policy restricts scripts to the same origin, allows connections to that origin and raw.githubusercontent.com for explicit public imports and permits WebAssembly compilation. It loads no third-party scripts or fonts. The site stores the language preference locally.
- Sharing places encoded source in the URL fragment. Anyone with the full link can recover the code. Browser history, clipboard tools and extensions may retain it. Avoid sharing sensitive input.
- The installer downloads releases over HTTPS and checks SHA-256. A checksum from the same release detects corruption but cannot independently establish publisher identity. Inspect the installer before executing it.

## Formal guarantees

**Generated Rust does not inherit Rattle’s formal proofs.** Checked mode lowers a narrow subset of contracts to assertions on executed calls. Review `MIGRATION.md`, migrate proofs and AnTT files manually, and build and test for each target platform.
