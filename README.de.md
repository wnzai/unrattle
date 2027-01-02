<div align="center">

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · **Deutsch** · [Français](README.fr.md)

<br />

<a href="https://unrattle.online/?lang=de">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/banner-dark.svg" />
    <img src="docs/assets/banner-light.svg" width="100%" alt="UnRattle — Rattle-Lock-in durchbrechen und .rt + BUILD.bazel in Millisekunden zu Standard-Rust-Cargo konvertieren" />
  </picture>
</a>

<br />

### **Anthropics Rattle sperrt deinen Code hinter `.rt` und Bazel ein. UnRattle bricht das Schloss in Millisekunden auf.**

**Du möchtest Beispielcode aus Anthropic Rattle ausführen, ohne Bazel zu installieren? Füge einen GitHub-Unterordner-Link ein und erhalte ein Standard-Rust-Projekt für `cargo run` — die Konvertierung dauert Millisekunden (~1–2 s inklusive GitHub-Download, ohne Cargo-Kompilierung).**

**Reines Rust / WASM · Keine Installation · Kein Upload — `26/26 (100 %)` offizielle `first_programs` bytegleich, `84/97` ausführbare Upstream-Programme mit `0` Build-Fehlern und `0` Ausgabeabweichungen, `690` Crates (`76.595` Zeilen) in `3,92 s`.**

`.rt`-Datei, Ordner, ZIP oder GitHub-URL hineinziehen und sauberes `Cargo.toml` + `src/*.rs` + `MIGRATION.md` exportieren — formale Beweise und `unsafe` werden exakt mit `Datei:Zeile` blockiert, nie still verworfen.

[![Stars](https://img.shields.io/github/stars/wnzai/unrattle?style=for-the-badge&color=2563eb&labelColor=0b0b0e)](https://github.com/wnzai/unrattle) [![Release](https://img.shields.io/github/v/release/wnzai/unrattle?style=for-the-badge&color=2563eb&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/releases/latest) [![Downloads](https://img.shields.io/github/downloads/wnzai/unrattle/total?style=for-the-badge&color=0284c7&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/releases) [![License](https://img.shields.io/badge/License-MIT-10b981?style=for-the-badge&labelColor=0b0b0e)](LICENSE) [![Rust](https://img.shields.io/badge/Pure-Rust_%2F_WASM-1d4ed8?style=for-the-badge&logo=rust&logoColor=white&labelColor=0b0b0e)](src) [![Playground](https://img.shields.io/badge/Playground-Try_Online-0ea5e9?style=for-the-badge&logo=webassembly&logoColor=white&labelColor=0b0b0e)](https://unrattle.online/playground/) [![CI](https://img.shields.io/github/actions/workflow/status/wnzai/unrattle/ci.yml?branch=main&style=for-the-badge&label=CI&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/actions/workflows/ci.yml)

**[▶ Browser-Playground starten](https://unrattle.online/playground/)** &nbsp;·&nbsp; **[🌐 Offizielle Website](https://unrattle.online/?lang=de)** &nbsp;·&nbsp; **[📦 v0.6.36 Release](https://github.com/wnzai/unrattle/releases/tag/v0.6.36)** &nbsp;·&nbsp; **[⚡ Warum UnRattle](#why-unrattle)**

**[Ohne Installation testen (schneller in Festlandchina)](https://unrattle.pages.dev/playground/) · [Erster Start und Warnungen](docs/first-run.md)**

```sh
curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.36/scripts/install.sh | sh -s -- v0.6.36
export PATH="$HOME/.local/bin:$PATH"
unrattle https://github.com/anthropics/rattle/tree/main/rattle/tests/first_programs/word_frequency --run
```

<sub>Wird nach <code>~/.local/bin</code> installiert; füge <code>export PATH="$HOME/.local/bin:$PATH"</code> deiner Shell-Konfiguration (z. B. <code>~/.zshrc</code> oder <code>~/.bashrc</code>) hinzu, damit es dauerhaft gilt.</sub>

[Warum UnRattle](#why-unrattle) · [Schnellstart](#schnellstart) · [Online-Editor](#online-editor) · [Messergebnisse](#messergebnisse) · [Unterstützte Funktionen](docs/support-matrix.md) · [Migrationsleitfaden](docs/migration-guide.md) · [Android APK](android/README.md) · [FAQ](#häufig-gestellte-fragen-faq)

<br />

<a href="https://unrattle.online/playground/?lang=de&example=word_frequency">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/demo-dark.gif" />
    <img src="docs/assets/demo-light.gif" width="960" alt="UnRattle Live-Konvertierungsbühne: Scan-Strahl wandelt .rt und BUILD.bazel in Standard-Rust Cargo.toml + src/*.rs mit Echtzeit-Zähler und Strict-Modus file:line-Blockern" />
  </picture>
</a>
<br />
<sub>Aufgenommen von <a href="https://unrattle.online/?lang=de">unrattle.online</a>: <b>Word Frequency</b> legt <code>#![dialect(Rust)]</code> und <code>BUILD.bazel</code> ab und läuft bytegleich, <b>Nested Crate</b> wird zur Cargo-Path-Abhängigkeit, und <b>Proof Blocker</b> markiert Zeilen 3 und 5 von <code>contract.rt</code>. Klicken für Live-WASM.</sub>

</div>

### 🤖 Installation in einem Satz für deinen KI-Agenten

Einfach in Claude Code, Codex oder einen anderen Coding-Agenten einfügen:

```text
Installiere UnRattle aus dem offiziellen GitHub-Release unter https://github.com/wnzai/unrattle (führe scripts/install.sh aus, das die SHA-256 prüft), konvertiere dann das aktuelle Rattle-Verzeichnis im Strict-Modus in ein neues Cargo-Projekt daneben, ohne es auszuführen, und fasse MIGRATION.md zusammen.
```

## Reproduzierbares Beispiel: `word_frequency` (`.rt` → Cargo ZIP) & Blockaden pro Zeile

1. **Direkt im Browser testen (ohne Installation):** Öffne [`word_frequency` im Playground](https://unrattle.online/playground/?lang=de&example=word_frequency), prüfe erzeugtes Rust, `MIGRATION.md` und `Cargo.toml`, klicke auf **Download Cargo ZIP**, entpacke es und starte `cargo run --offline`.
2. **Oder starte die CLI direkt auf der Upstream-Datei** aus [`anthropics/rattle`](https://github.com/anthropics/rattle) (`3237c14`):

```sh
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

Verifizierte Ausgabe (stimmt Byte für Byte mit [`expected.txt`](tests/fixtures/official/first_programs/word_frequency/expected.txt) überein; gezeigt sind die ersten 4 Zusammenfassungszeilen, gefolgt vom Top-5-Häufigkeitshistogramm und der Zeile `Used only once`):

```text
Words: 31
Sentences: 4
Average word length: 3.94
Longest word: lighthouse
...
```

3. **Bei erkannten Beweisen oder Verifikationsattributen stoppt UnRattle und markiert die blockierenden Zeilen** (im strikten Modus wird nichts geschrieben; erkannte Blocker stehen in `MIGRATION.md`):

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-blocker-dark.png" />
    <img src="docs/assets/playground-blocker-light.png" width="960" alt="Live UnRattle Playground markiert Zeile 3 (#[total]) und Zeile 5 (ensures) in contract.rt als Blocker" />
  </picture>
  <br />
  <sub>Live v0.6.10 Playground mit <code>rejected/contract</code> (strikter Modus): Zeilen 3 und 5 werden als Blocker hervorgehoben; es werden keine Dateien geschrieben.</sub>
</div>

```text
contract.rt:3: Unsupported Rattle attribute "#[total]"; Rust cannot enforce its verification obligations. [rejected]
contract.rt:5: ensures clause needs migration because strict conversion cannot preserve formal contracts: "result ≡ specs.larger x y" [rejected]
```

> **Beweise werden nicht übernommen.** Der erzeugte Rust-Code trägt keine formalen Garantien von Rattle. AnTT-Dateien, Ghost-Syntax, Verifikationsattribute und komplexe Beweise müssen manuell migriert werden; UnRattle meldet erkannte Blocker mit Datei, Zeile und Grund, ohne sie zu übersetzen oder still zu verwerfen.

**[v0.6.36 CLI](https://github.com/wnzai/unrattle/releases/tag/v0.6.36) · [Website](https://unrattle.online/?lang=de) ([GitHub-Pages-Mirror](https://wnzai.github.io/unrattle/?lang=de)) · [Repo- / ZIP-Import](docs/repository-import.md) · [Android APK (Release-Signatur)](android/README.md) · [Schnellstart](#schnellstart) · [Installation](docs/installation.md) · [Unterstützte Funktionen](docs/support-matrix.md) · [Messergebnisse](#messergebnisse) · [Offline-Demo](demo/index.html) · [Änderungsprotokoll](CHANGELOG.md) · [Diskussionen](https://github.com/wnzai/unrattle/discussions)**

## `unrattle <target>` · v0.6.36

Ohne `--out` entsteht neben der Eingabe ein neues Verzeichnis (`hello` → `hello-rs`, `foo.rt` → `foo-rs`), bei einer URL im Arbeitsverzeichnis. Existiert das Ziel bereits, wähle mit `--out` ein anderes. Nach der Konvertierung prüft `--check` die Kompilierbarkeit und `--run` startet das Programm. Bei einem Cargo-Fehler bleibt das Projekt erhalten und der Rückgabewert ist 1. Beide Optionen schließen `--audit` aus.

```sh
unrattle new hello
unrattle hello --run
unrattle hello --check --out hello-checked
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

> **Prüfe und starte nur vertrauenswürdigen Code. Cargo läuft offline ohne Sandbox.** Lokale Dateien bleiben im Browser. Nur GitHub-Importe kontaktieren api.github.com + raw.githubusercontent.com.

- CLI · `curl` · HTTPS · `/tree/<ref>/<dir>` (GitHub API + `raw.githubusercontent.com` bei Bedarf; 60/Std. anonym, `GITHUB_TOKEN` erhöht das Limit) · Repo-Wurzel `github.com/<owner>/<repo>` (`codeload.github.com` ZIP, ≤ 256 MiB) · `blob`/`raw` `.rt` (≤ 1 MiB)
- WebAssembly · UTF-8 · ≤ 256 × (`.rt`, `.rs`, `.antt`, `BUILD.bazel`) · ≤ 1 MiB
- `word_frequency` → `Words: 31` · `Sentences: 4` · `Average word length: 3.94`
- [`modules`](tests/fixtures/samples/modules) → ZIP → `cargo run --offline` → `total: 7.14`

## Online-Editor

Der [Online-Editor](https://unrattle.online/playground/?lang=de) nutzt denselben Konverter wie die CLI, kompiliert zu WebAssembly. Füge Rattle-Code ein, um sofort Rust, `MIGRATION.md` und abgelehnte Zeilen zu sehen. Lade das Cargo-Projekt als `.zip` herunter. Es wird nichts hochgeladen.

Bearbeite links Rattle-Code. Rechts aktualisieren sich Rust, `MIGRATION.md` und `Cargo.toml`. Abgelehnte Zeilen werden markiert. Der Editor nutzt wie die CLI `unrattle::project::migrate` (`wasm/`). Für die drei Modi gibt es 14 Beispiele, 6 Programme aus `first_programs` und 5 absichtlich abgelehnte Eingaben. Code lässt sich im URL-Fragment teilen. Die Oberfläche unterstützt acht Sprachen und übernimmt Browsersprache und Systemdesign. Eine Auswahl im Menü oder über `?lang=de` wird gespeichert.

**Apple M5 · Chrome (headless) · WebAssembly**

- macOS arm64 (Rust 1.88, Binaryen 134) · `unrattle_wasm_bg.wasm` · 802,367 B → **313 KB** (312,882 B, gzip -9, 1 KB = 1,000 B) + 2,776 B JS
- `rattle/library/std` · 76,975 LOC · 1.61 s · **21.0 ms / 1,000 LOC** (CLI 30.2 ms)
- Bericht, `Cargo.toml` und Quelltexte stimmen in allen drei Modi Byte für Byte mit der CLI überein. Geprüft wurden 213/213 Durchläufe mit allen Testdaten in der CI und 2,070/2,070 mit den 690 ursprünglichen Crates.

### Messungen reproduzieren

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.130
cargo build --release --offline --locked
sh scripts/build-wasm.sh                      # prints raw and gzip sizes
node wasm/tests/parity.mjs site/playground/pkg target/release/unrattle tests/fixtures/samples/*
node site/playground/tests/bench.mjs "<chrome>" site/playground/pkg /tmp/rattle/rattle/library/std audit
python3 -m http.server 8770 --directory site &
node site/playground/tests/e2e.mjs "<chrome>" http://127.0.0.1:8770/ target/release/unrattle
```

<a id="why-unrattle"></a>

## Warum UnRattle?

Das offizielle [`anthropics/rattle`](https://github.com/anthropics/rattle) zielt auf `x86_64-linux` mit Bazel, und Community-Ports (wie PR #1704 für Windows/ARM64/macOS) nennen unbewiesene OS-Schichten. Für unterstützten `#![dialect(Rust)]`-Code bietet UnRattle einen lokalen Ausweg zu Standard-Cargo (reine Syntaxprüfung; mit `cargo` bauen und testen, Beweise werden nicht übernommen):

| Kriterium | In Rattle / Bazel bleiben | Manuell umschreiben | **UnRattle (WASM + CLI + Android)** |
| --- | --- | --- | --- |
| **Zielplattformen** | Offiziell `x86_64-linux` (Community-Ports unbewiesen) | Beliebiges Rust-Ziel | **Standard-Cargo-Projekt für macOS, Linux, Windows & ARM64** |
| **Was installiert werden muss** | Bazel + Rattle-Checkout + C++/Rust-Toolchain | Editor + Handarbeit | **Nichts im Browser (WASM)** · oder **1 Offline-CLI** |
| **Download-Größe** | Bazel + komplettes Rattle-Repo + Cache | N/A | **313 KB** gzip WASM · **871 KB** macOS-CLI · **996 KB** Linux-CLI · **547 KB** APK |
| **Konvertierungszeit** | Setup + kalter Bazel-Build (Minuten) | Stunden bis Tage | **3,92 s** für **690 Crates (76.595 Zeilen)** · WASM **21,0 ms / 1k Zeilen** |
| **Offizielle `first_programs`** | Nur Rattle-Toolchain | Manuelle Tests | **26/26 (100 %)** direkt zu lauffähigem Rust, **bytegleich** |
| **Upstream-Korpus** | Nur Rattle-Toolchain | Fehleranfällig | **84/97** bytegleich · **0** Build-Fehler · **0** Abweichungen |
| **Beweise & `unsafe`** | Nur in Rattle | Leicht still verloren | **Exakter `Datei:Zeile`-Bericht** — Strict-Modus schreibt nichts |
| **Datenschutz & Offline** | Lokale Toolchain | Lokal | **0 B Upload** · 100 % lokales WASM, Offline-CLI & Offline-APK |
| **Lock-in & Portabilität** | Gebunden an `.rt` + `BUILD.bazel` | Standard-Cargo | **Ein-Klick-ZIP `Cargo.toml` + `src/*.rs`** — läuft überall |

<sub>Alle Werte sind real und reproduzierbar: Upstream gemessen auf <code>anthropics/rattle@3237c14</code> mit <code>sh scripts/measure-upstream.sh</code>; Release-Größen via <code>gh release view v0.6.36</code>; WASM-gzip via <code>sh scripts/build-wasm.sh</code>.</sub>

<a id="quick-start"></a>

## Schnellstart

Zum Bauen des erzeugten Projekts sind `cargo` und Rust ab 1.88 erforderlich. [rustup](https://rustup.rs)

**1. Installation**

Der Konverter besteht aus einer einzigen ausführbaren Datei ohne weitere Abhängigkeiten. Unter Linux x86_64 und macOS mit Apple Silicon prüft das Skript die SHA-256-Summe und installiert nach `~/.local/bin`.

```sh
curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.36/scripts/install.sh | sh -s -- v0.6.36
export PATH="$HOME/.local/bin:$PATH"
unrattle --version
```

Die [Installationsanleitung](docs/installation.md) beschreibt die Windows-Installation und die SHA-256-Prüfung.

**2. `unrattle new`**

Erstelle ein Beispiel oder verwende ein eigenes Crate mit `src/main.rt` oder `src/lib.rt`. Version v0.6.36 enthält `unrattle new` und Korrekturen für die Migration. [Aus dem Quellcode](docs/installation.md#install-from-source)

```sh
unrattle new hello
```

**3. `unrattle convert`**

```sh
unrattle convert hello --out hello-rs
cd hello-rs && cargo run
```

Bei einer Blockade schreibt das Programm keine Dateien und zeigt für jedes Problem `file:line: reason [rejected]` an. Der Rückgabewert ist 0 bei Erfolg, 1 bei blockierter Konvertierung und 2 bei Bedienungs- oder E/A-Fehlern. Das Ziel von `--out` muss außerhalb der Eingabe liegen und neu oder leer sein. Bestehende Dateien werden nie überschrieben.

## Drei Modi

| Befehl | Ergebnis |
| --- | --- |
| `unrattle convert <file-or-dir> --out <dir>` (strict, Standard) | Schreibt das Cargo-Projekt und `MIGRATION.md` nur, wenn alle Eingaben geeignet sind. Bei Hindernissen erscheint der Bericht auf stderr. Das Programm endet mit einem Fehlercode und schreibt keine Dateien. |
| `unrattle convert <file-or-dir> --out <dir> --checked` | Ergänzt den strikten Modus um Laufzeitprüfungen für unterstützte Gleichheitsverträge mit vorzeichenlosen Ganzzahlen. Sie greifen nur bei ausgeführten Aufrufen und bleiben in Release-Builds aktiv. |
| `unrattle convert <file-or-dir> --out <dir> --audit` | Erzeugt ausschließlich `MIGRATION.md` nach den strikten Kriterien einschließlich aller Hindernisse. Nach Abschluss der Prüfung ist der Rückgabewert `0`. |
| `unrattle new <dir>` | Erstelle ein Beispiel oder verwende ein eigenes Crate mit `src/main.rt` oder `src/lib.rt`. |
| `unrattle --help`, `unrattle --version` | Hilfe und Version |

Die Prüfung gilt nur für einfache freie Funktionen. Unterstützt werden `requires { x ≡ 7 }` für einen einfachen vorzeichenlosen Ganzzahlparameter und `ensures { result ≡ 7 }` für einen vorzeichenlosen Ganzzahlrückgabewert, wenn der Funktionsrumpf nur aus einem Ganzzahlliteral oder Bezeichner besteht. Die Konstante muss in den jeweiligen Typ passen. Beidseits von `≡` sind Leerzeichen erforderlich. Andere Verträge blockieren die Konvertierung.

## Ein- und Ausgabe

Nur ein Teil des Rust-Dialekts wird unterstützt. Jede `.rt`-Datei muss `#![dialect(Rust)]` deklarieren. (`.rt` / `.rs`)

Im Stammverzeichnis oder in `src/` sollte `main.rt`, `lib.rt`, `main.rs` oder `lib.rs` liegen. Gibt es an einem der beiden Orte direkt nur eine Quelldatei, darf sie anders heißen. Ein solcher Einstiegspunkt mit `main` auf oberster Ebene ergibt ein ausführbares Programm, sonst eine Bibliothek. Cargo-Ziele verwenden projektrelative Pfade. Modulpfade bleiben relativ zur Quelle und `.rt` wird zu `.rs`. Der Paketname entspricht dem Verzeichnisnamen oder bei ungültigem Namen `migrated-rattle`.

Eine einzelne Datei ist ein eigenständiges Ziel. Enthält sie `mod name;`, wird sie abgelehnt. Konvertiere das Crate-Verzeichnis mit der passenden Datei `name.rt`, `name.rs` oder `name/mod.*`. Symbolischen Links auf Quelldateien wird gefolgt. AnTT-Dateien werden im gesamten Baum gesucht. Bei einer Einzeldatei wird nur diese geprüft.

Verschachtelte Bibliotheken wie `name/src/lib.rs` werden nicht als Abhängigkeiten konvertiert. Verweise wie `name::item` und folgende Einstellungen in einer benachbarten `BUILD.bazel` werden abgelehnt, weil sie die Programmsemantik verändern.

`crate_edition` · `crate_features` · `crate_env` · `debug_assertions`

Die Ausgabe umfasst die folgenden Dateien. Beide Profile prüfen auf Überläufe und brechen bei einer Panic ab.

`Cargo.toml` · `src/…` · `MIGRATION.md`

```toml
[profile.dev]
overflow-checks = true
panic = "abort"

[profile.release]
overflow-checks = true
panic = "abort"
```

Der Bericht nennt erhaltene Attribute, umgesetzte Dialektmarker, eingefügte Assertions und abgelehnte Konstrukte mit eingaberelativem Pfad, Zeile und Grund. Beispiel im strikten Modus · `tests/fixtures/contracts.rt`

```text
contracts.rt:1: #![dialect(Rust)] removed; edition is set in Cargo.toml. [lowered]
contracts.rt:4: requires clause needs migration because strict conversion cannot preserve formal contracts: "x ≡ 7" [rejected]
```

## Grenzen und manuelle Migration

- Beweise werden nicht übernommen. Für den erzeugten Rust-Code gelten Rattles formale Garantien nicht. Der Modus mit Prüfungen kontrolliert nur eine bestimmte Vertragsform und nur tatsächlich ausgeführte Aufrufe.
- AnTT-Dateien und komplexe Beweise müssen manuell migriert werden. Der Konverter nennt Datei, Zeile und Grund, ohne sie zu übersetzen.
- Ghost-Syntax, Verifikationsattribute wie `#[total]`, unsafe-Code und der numerische Rückgabestatus von `main` werden ebenfalls nur gemeldet.
- Nur die Syntax wird geprüft. Baue und teste auf den Zielplattformen und prüfe Abhängigkeiten, Makros, Modulauflösung und Unterschiede in der Standardbibliothek.

## Offline-Tests

Rust ab 1.88. Alle Abhängigkeiten liegen bei, sodass der Build offline funktioniert. Die Abhängigkeiten liegen in `vendor/`. Über `.cargo/config.toml` wird crates.io dorthin umgeleitet. Die 18 Integrationstests in `tests/cli.rs` bauen und starten die Projekte offline. Sie vergleichen die Standardausgabe von 26 unveränderten Originalen und 12 thematischen Beispielen bytegenau mit `expected.txt`. Bei 10 Ablehnungen müssen Zeile und Grund stimmen und Dateien ausbleiben. Weitere Tests prüfen Hilfe, Version, Aufruffehler, Rückgabewerte, `new` und Überschreibschutz.

```sh
cargo fmt --check
cargo test --offline --locked -- --nocapture
```

[CI](.github/workflows/ci.yml) · [26/26 first_programs](tests/fixtures/official/README.md) · [12 · UnRattle-Beispiele](tests/fixtures/samples) · [10 · Bewusst abgelehnte Beispiele](tests/fixtures/rejected) · [Unterstützte Funktionen](docs/support-matrix.md)

<a id="upstream-measurements"></a>

## Messergebnisse

Apple M5 · release · [anthropics/rattle](https://github.com/anthropics/rattle) · `3237c1496bb7566637d2bacf51c67d8c984d4e56`

`rattle/tests` + `rattle/examples` · `src/main.*` / `src/lib.*`

| Korpus | Ergebnis |
| --- | --- |
| Offizielle Einstiegsprogramme (`tests/first_programs`, 26) | **26/26 (100%)** direkt in lauffähiges Standard-Rust konvertiert mit bytegleicher Ausgabe zu `expected.txt` (**0** Build-Fehler, **0** Ausgabeabweichungen) |
| Alle lauffähigen Programme mit `expected.txt` und `src/` (97) | **84/97 (86%)** erfolgreich konvertiert mit bytegleicher Ausgabe, **0** Build-Fehler, **0** Abweichungen; die übrigen **13** enthalten formale Beweise, `unsafe` oder Rattle-exklusive Nicht-Rust-Semantik und werden gezielt mit Datei und Zeile blockiert |
| Alle Crate-Verzeichnisse (`src/main.*` / `src/lib.*`, 690) | **201/690 (29%)** bestehen die strikte Konvertierung; die meisten übrigen sind reguläre Rattle-Crates mit formalen Verträgen und Beweisen |

Jedes der 13 blockierten lauffähigen Programme wird bewusst abgewiesen statt stillschweigend defektes Rust zu erzeugen (z. B. `language/futures/many_awaits` frühzeitig in `src/main.rs:41` und `language/hidden/stores` in `src/main.rs:56`).

- CLI · 690 Crates · 76.595 Zeilen · **3,92 s** · 51,2 ms / 1.000 Zeilen (inkl. Prozessstart)
- CLI · `rattle/library/std` · audit · 76.975 Zeilen · 2,33 s · 30,2 ms / 1.000 Zeilen

```sh
git clone https://github.com/anthropics/rattle.git /tmp/rattle
cargo build --release --offline --locked
sh scripts/measure-upstream.sh /tmp/rattle target/release/unrattle
```

[Installation](docs/installation.md) · [Architektur](docs/architecture.md) · [Unterstützte Funktionen](docs/support-matrix.md) · [Migrationsleitfaden](docs/migration-guide.md) · [Pages](site/README.md)

## [Website](https://unrattle.online/?lang=de) · [Offline-Demo](demo/index.html)

Die Website lädt nur Ressourcen desselben Ursprungs. Die statische Demo lässt sich direkt von der Festplatte öffnen und zeigt `tests/fixtures/` mit den tatsächlichen Ergebnissen ohne Live-Konvertierung. Die folgenden Links beschreiben Vorschau, Pages-Bereitstellung und Erzeugung von Logo, Terminalaufnahme und Vorschaubild für soziale Netzwerke.

[site/index.html](site/index.html) · [1280×640 · docs/assets/](docs/assets/) · [scripts/brand/](scripts/brand/) · [site/README.md](site/README.md#brand-assets)

## Häufig gestellte Fragen (FAQ)

<details>
<summary><strong>Lädt UnRattle meinen Code auf irgendeinen Server hoch?</strong></summary>

Nein. Sowohl die native CLI als auch der Browser-Playground laufen zu 100 % lokal — im Playground läuft exakt dieselbe Rust-Konverter-Engine als WebAssembly direkt im Browser. Netzwerkzugriffe entstehen nur, wenn du explizit eine öffentliche GitHub-URL zum Import einfügst (`api.github.com` und `raw.githubusercontent.com`).

</details>

<details>
<summary><strong>Wie werden formale Beweise, Verträge (<code>requires</code> / <code>ensures</code>) und <code>unsafe</code> behandelt?</strong></summary>

UnRattle entfernt Beweise niemals stillschweigend und erzeugt kein fehlerhaftes Rust. Im standardmäßigen `strict`-Modus stoppen formale Verträge, Rattle-Verifikationsattribute (z. B. `#[total]`), `.antt`-Beweisdateien, Ghost-Syntax oder `unsafe`-Blöcke die Konvertierung mit exakten `Datei:Zeile`-Diagnosen und schreiben keine einzige Datei. Nutze `--audit` für den vollständigen `MIGRATION.md`-Bericht oder `--checked`, um unterstützte vorzeichenlose Gleichheitsverträge in Laufzeit-Assertions zu übersetzen.

</details>

<details>
<summary><strong>Lässt sich das erzeugte Rust-Cargo-Projekt komplett offline bauen und ausführen?</strong></summary>

Ja. UnRattle erzeugt ein standardkonformes, eigenständiges `Cargo.toml` (mit aktivierten Overflow-Checks und `panic = "abort"`) sowie `src/*.rs` ganz ohne Bazel- oder Rattle-Abhängigkeiten. Projekte mit der Standardbibliothek laufen direkt über `cargo run --offline`.

</details>

<details>
<summary><strong>Liefern Browser-Playground (WASM) und CLI identische Ergebnisse?</strong></summary>

Ja, bytegenau. Beide werden aus derselben Rust-Kernbibliothek gebaut, und die CI prüft bei jedem Lauf mit `wasm/tests/parity.mjs` die Byte-für-Byte-Parität zwischen WASM-Modul und nativer CLI über die gesamte Test-Suite.

</details>

<details>
<summary><strong>Überschreibt UnRattle jemals vorhandene Dateien?</strong></summary>

Nein. `--out` muss auf ein neues oder leeres Verzeichnis außerhalb des Eingabebaums zeigen, und bei jedem Blocker im `strict`- oder `checked`-Modus beendet sich UnRattle mit einem Fehlercode ungleich Null, ohne Teilausgaben zu schreiben.

</details>

## Dokumentation

| Dokument | Beschreibung |
| --- | --- |
| [Architektur](docs/architecture.md) | Konverter-Pipeline, Crate-Aufbau und Design-Invarianten |
| [Unterstützungsmatrix](docs/support-matrix.md) | Unterstützte Konstrukte, offizielle Beispiele und bewusste Ablehnungen |
| [Migrationsleitfaden](docs/migration-guide.md) | Anleitung zur Migration blockierter Rattle-Features nach Standard-Rust |
| [Installation & Releases](docs/installation.md) | Offline-Quellcode-Build, vorgefertigte Binaries und SHA-256-Prüfung |
| [Repository-Import](docs/repository-import.md) | Import lokaler Ordner, ZIP-Archive und öffentlicher GitHub-Repositories |
| [Website & Playground](site/README.md) | Lokale Vorschau, GitHub-Pages-Workflow und Brand-Assets |
| [Changelog](CHANGELOG.md) | Versionsverlauf und wichtige Änderungen |
| [Sicherheitsrichtlinie](SECURITY.md) | Offline-Garantien und Meldung von Sicherheitslücken |

## Mitwirken & Community

Pull Requests sind herzlich willkommen — ob neue Upstream-Rattle-Syntaxbeispiele, Regressionstests, Fehlerbehebungen oder Übersetzungen für Dokumentation und UI. Hinweise findest du in [CONTRIBUTING.md](CONTRIBUTING.md).

Führe vor dem Öffnen eines PR diesen lokalen Prüfbefehl aus:

```sh
cargo fmt --check && cargo test --locked
```

- Fragen & Ideen: [GitHub Discussions](https://github.com/wnzai/unrattle/discussions)
- Fehlerberichte & Feature-Wünsche: [GitHub Issues](https://github.com/wnzai/unrattle/issues)

## Verwandte Projekte & Danksagung

### Weitere Projekte von `@wnzai`

- **[Magpie-Rust](https://github.com/wnzai/magpie-rust)** — Ultraleichtes lokales Pure-Rust-Gateway für Claude Code / Codex / OpenCode (bidirektionale Protokollbrücke, Budget-Schleifenschutz und Ein-Tippen-Notaus am Smartphone).
- **[Curtain](https://github.com/wnzai/curtain)** — Zeigt und schwärzt, was Computer-Use-Agenten auf deinem Mac-Bildschirm sehen (lokale Audit- und Maskierungsschicht für Skydive / Claude Computer Use).
- **[Parachute](https://github.com/wnzai/parachute)** — Schwärzt sensible Texte und Screenshots lokal vor dem Senden an KI und scannt Webseiten nach versteckten Prompt-Injections.
- **[PortaPlug](https://github.com/wnzai/portaplug)** — Konvertiert OpenAI/Codex-Plugins nahtlos für den Einsatz in Claude Code, Cursor und OpenCode.

### Dank an Upstream

- **[`anthropics/rattle`](https://github.com/anthropics/rattle)** — Rattle-Sprache, Compiler und offizieller Apache-2.0-Testkorpus (`tests/first_programs`) für die bytegleiche Verifikation.
- **Rust- & WebAssembly-Ökosystem** — `rustc`, `cargo` und `wasm-bindgen`, die identische Offline-CLI und lokales Browser-WASM aus einem einzigen Pure-Rust-Crate ermöglichen.

Community · [LINUX DO](https://linux.do/)

[Weitere Tools ↗](https://github.com/wnzai) · [PixelPatch](https://github.com/wnzai/pixelpatch) · [Kerf3D](https://github.com/wnzai/kerf3d)

## ⭐ Star History

<a href="https://www.star-history.com/?repos=wnzai%2Funrattle&type=date&legend=top-left">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&theme=dark&legend=top-left" />
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&legend=top-left" />
    <img alt="Star History Chart for wnzai/unrattle" src="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&legend=top-left" />
  </picture>
</a>

## Lizenz

UnRattle steht unter der MIT-Lizenz. Für die ursprünglichen Testdaten gilt weiterhin Apache-2.0. [MIT](LICENSE) · [Apache-2.0](tests/fixtures/official/)

---

<sub>Unabhängiges Open-Source-Projekt; nicht mit Anthropic verbunden oder von Anthropic unterstützt.</sub>
