# Security policy

## Reporting a vulnerability

Use **Report a vulnerability** on the [repository security page](https://github.com/wnzai/unrattle/security) if available. If the button is absent, open a [public issue](https://github.com/wnzai/unrattle/issues/new) titled “Private security contact requested” with only a request for a private channel. Wait for a maintainer to arrange that channel before sending technical details.

Privately include the affected version, platform, impact and a minimal sanitized reproduction. Do not post private source, credentials, shared-code URLs or vulnerability details in public issues. Test against the latest stable release when possible.

## Trust boundaries

- Local CLI conversion requires no network and never uploads source code or filenames. Explicit GitHub imports use `curl` over HTTPS (`api.github.com`, `raw.githubusercontent.com`, and `codeload.github.com`) without redirects and with strict size/time limits. Pin a reviewed commit before using a remote URL with `--check` or `--run`. Conversion reads input files and follows source symlinks. Check the input tree and link destinations before converting. Reports and generated files can contain source excerpts.
- **Update checks (CLI & Playground):** Both the CLI (`unrattle update` and daily interactive TTY reminders) and the browser Playground perform only read-only HTTPS `GET` requests to `https://api.github.com/repos/wnzai/unrattle/releases/latest` (no cookies, no referrer, no source code, no version or machine telemetry), ignore prereleases and drafts, rate-limit automatic checks to once per 24 hours with short timeouts, never block offline work, never pollute CLI pipes/automation, and never silently install binaries or reload unsaved edits. Automatic checks can be disabled permanently (`unrattle update --disable`, `UNRATTLE_NO_UPDATE_CHECK=1`, `UNRATTLE_OFFLINE=1`, or the Playground **Auto-check** toggle).
- **Android APK:** Requests zero permissions (no `INTERNET` permission), disables WebView network loads, and processes local files and ZIPs strictly offline. Tapping **Releases / Updates ↗** only opens `https://github.com/wnzai/unrattle/releases/latest` in the user's system browser via `Intent.ACTION_VIEW`.
- Running Cargo on generated code can execute arbitrary code. The `--check` and `--run` options pass `--offline` to Cargo. This does not sandbox the program or prevent its own network or filesystem access. Review the project first and isolate untrusted builds and programs. Conversion checks syntax only. It does not establish dependency safety or equivalent behavior.
- The Playground runs WebAssembly locally. Its content security policy restricts scripts to the same origin, allows connections to that origin plus `raw.githubusercontent.com` and `api.github.com` for explicit public imports and optional release metadata checks, and permits WebAssembly compilation. It loads no third-party scripts or fonts. The site stores language and update reminder preferences locally in `localStorage`.
- Sharing places encoded source in the URL fragment. Anyone with the full link can recover the code. Browser history, clipboard tools and extensions may retain it. Avoid sharing sensitive input.
- The installer downloads releases over HTTPS and checks SHA-256. A checksum from the same release detects corruption but cannot independently establish publisher identity. Inspect the installer before executing it.

## Formal guarantees

**Generated Rust does not inherit Rattle’s formal proofs.** Checked mode lowers a narrow subset of contracts to assertions on executed calls. Review `MIGRATION.md`, migrate proofs and AnTT files manually, and build and test for each target platform.
