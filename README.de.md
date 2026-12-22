<div align="center">

<img src="docs/assets/logo-mark.svg" width="64" height="64" alt="UnRattle" />

# UnRattle

Wandelt Anthropics Rattle-Sprache (`.rt`, [`anthropics/rattle`](https://github.com/anthropics/rattle), `#![dialect(Rust)]`) in ein ausführbares Standard-Rust-Cargo-Projekt um und markiert erkannte Blocker mit Datei und Zeilennummer.

### **[▶ `word_frequency` im Browser testen (WASM)](https://unrattle.online/playground/?lang=de&example=word_frequency)** · **[🌐 Offizielle Website](https://unrattle.online/?lang=de)**

**26/26 (100%)** offizielle Einstiegsprogramme ([`anthropics/rattle`](https://github.com/anthropics/rattle) `tests/first_programs`) direkt in lauffähiges Standard-Rust konvertiert mit bytegleicher Ausgabe · **0** Kompilierungsfehler · **0** Ausgabeabweichungen · **3,92 s** zum Scannen & Konvertieren von 690 Crates (76.595 Zeilen) ([Details](#messergebnisse)) · **Beweise werden nicht übernommen.**

[![Release](https://img.shields.io/badge/release-v0.6.0-blue?style=flat-square)](https://github.com/wnzai/unrattle/releases/tag/v0.6.0)
[![GitHub Stars](https://img.shields.io/github/stars/wnzai/unrattle?style=flat-square)](https://github.com/wnzai/unrattle/stargazers)
[![CI](https://img.shields.io/github/actions/workflow/status/wnzai/unrattle/ci.yml?label=CI&style=flat-square)](https://github.com/wnzai/unrattle/actions/workflows/ci.yml)
[![WASM](https://img.shields.io/badge/WASM-315_KB_gzip-7356c5?style=flat-square)](wasm)
[![License](https://img.shields.io/badge/license-MIT-287d68?style=flat-square)](LICENSE)

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · **Deutsch** · [Français](README.fr.md)

<a href="https://unrattle.online/playground/?lang=de&example=word_frequency">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-wordfreq-dark.png" />
    <img src="docs/assets/playground-wordfreq-light.png" width="1000" alt="Live UnRattle WebAssembly Playground konvertiert word_frequency (.rt) aus anthropics/rattle zu Standard-Rust mit Cargo-ZIP-Download" />
  </picture>
</a>
<br />
<sub>Live bereitgestellter v0.6.0 Playground (lokales WebAssembly, kein Upload): konvertiert <code>word_frequency/src/main.rt</code> aus Upstream zu Standard-Rust + Cargo ZIP. Klick öffnet genau dieses Beispiel.</sub>

</div>

## Warum UnRattle

Anthropics Rattle stößt auf riesiges Interesse, doch Rattle-Codebasen sind eng an Bazel und den `.rt`-Dialekt gebunden – was Ausprobieren, Teilen und Weiterverwendung in regulären Rust-/Cargo-Workflows erschwert. UnRattle bietet einen sauberen Ausstieg ohne Lock-in zu Standard-Rust:

- **Browser-Playground ohne Installation (WASM, 0 Uploads):** Tab öffnen, `.rt`-Code einfügen, Ordner / ZIP hineinziehen oder öffentliche GitHub-URL importieren und ein lauffähiges Cargo-ZIP exportieren – 100 % lokal im Browser.
- **Offline-CLI als Einzelbinärdatei:** Weder Rattle-Compiler noch Bazel erforderlich. Konvertiert Dateien, Verzeichnisse oder GitHub-URLs offline, optional mit `--check` / `--run`.
- **Kein Lock-in, keine stillen Fehlübersetzungen:** Exportiert ein reguläres Standard-Rust-Cargo-Projekt (`Cargo.toml`, `src/*.rs`, `MIGRATION.md`). Alles, was Rust nicht erhalten kann, wird gezielt mit `Datei:Zeile` blockiert statt stillschweigend kaputt übersetzt zu werden.

### Vergleich auf einen Blick

| Merkmal | In Rattle / Bazel bleiben | Manuell Zeile für Zeile umschreiben | UnRattle (Browser-WASM + CLI + Android) |
| --- | --- | --- | --- |
| Browser-Test ohne Installation | Erfordert Bazel + Rattle-Setup | Keiner | Sofortiger lokaler WASM-Playground (0 Uploads) |
| Konvertierungsgeschwindigkeit | Nicht anwendbar | Stunden bis Tage Handarbeit | **3,92 s** für 690 Crates (76.595 Zeilen) |
| Bytegleiche Verifikation | Nur Rattle-Toolchain | Manuelle Tests nötig | **26/26 (100%)** `first_programs` · **0** Build-/Ausgabefehler |
| Zeilengenauer Blocker-Bericht | Keiner | Fehleranfällige Handprüfung | Exakte `Datei:Zeile`-Meldungen; schreibt im strikten Modus nichts bei Blockern |
| Datenschutz & Offline-Betrieb | Lokale Toolchain | Lokal | 100 % lokales WASM, Offline-CLI & Offline-Android-APK |
| Cargo-Export ohne Lock-in | An `.rt` + Bazel gebunden | Standard-Cargo-Projekt | Ein-Klick-Export als Standard-Rust-Cargo-Projekt / `.zip` |

### Ablauf

```mermaid
flowchart LR
    A[".rt / GitHub-Repo / ZIP"] --> B["UnRattle (WASM oder CLI)"]
    B --> C{"Strikte Prüfung"}
    C -->|"Geeignet"| D["Standard-Rust-Cargo-Projekt"]
    C -->|"Blockiert"| E["Zeilengenauer MIGRATION.md-Bericht (keine Ausgabe)"]
```

## Reproduzierbares Beispiel: `word_frequency` (`.rt` → Cargo ZIP) & Blockaden pro Zeile

1. **Direkt im Browser testen (ohne Installation):** Öffne [`word_frequency` im Playground](https://unrattle.online/playground/?lang=de&example=word_frequency), prüfe erzeugtes Rust, `MIGRATION.md` und `Cargo.toml`, klicke auf **Download Cargo ZIP**, entpacke es und starte `cargo run --offline`.
2. **Oder starte die CLI direkt auf der Upstream-Datei** aus [`anthropics/rattle`](https://github.com/anthropics/rattle) (`3237c14`):

```sh
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

Verifizierte Ausgabe (stimmt Byte für Byte mit [`expected.txt`](tests/fixtures/official/first_programs/word_frequency/expected.txt) überein):

```text
Words: 31
Sentences: 4
Average word length: 3.94
Longest word: lighthouse
```

3. **Bei erkannten Beweisen oder Verifikationsattributen stoppt UnRattle und markiert die blockierenden Zeilen** (im strikten Modus wird nichts geschrieben; erkannte Blocker stehen in `MIGRATION.md`):

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-blocker-dark.png" />
    <img src="docs/assets/playground-blocker-light.png" width="960" alt="Live UnRattle Playground markiert Zeile 3 (#[total]) und Zeile 5 (ensures) in contract.rt als Blocker" />
  </picture>
  <br />
  <sub>Live v0.6.0 Playground mit <code>rejected/contract</code> (strikter Modus): Zeilen 3 und 5 werden als Blocker hervorgehoben; es werden keine Dateien geschrieben.</sub>
</div>

```text
contract.rt:3: Unsupported Rattle attribute "#[total]"; Rust cannot enforce its verification obligations. [rejected]
contract.rt:5: ensures requires migration because strict conversion cannot preserve formal contracts: "result ≡ specs.larger x y" [rejected]
```

> **Beweise werden nicht übernommen.** Der erzeugte Rust-Code trägt keine formalen Garantien von Rattle. AnTT-Dateien, Ghost-Syntax, Verifikationsattribute und komplexe Beweise müssen manuell migriert werden; UnRattle meldet erkannte Blocker mit Datei, Zeile und Grund, ohne sie zu übersetzen oder still zu verwerfen.

**[v0.6.0 CLI](https://github.com/wnzai/unrattle/releases/tag/v0.6.0) · [Website](https://unrattle.online/?lang=de) ([GitHub-Pages-Mirror](https://wnzai.github.io/unrattle/?lang=de)) · [Repo- / ZIP-Import](docs/repository-import.md) · [Android APK (Release-Signatur)](android/README.md) · [Schnellstart](#schnellstart) · [Installation](docs/installation.md) · [Unterstützte Funktionen](docs/support-matrix.md) · [Messergebnisse](#messergebnisse) · [Offline-Demo](demo/index.html) · [Änderungsprotokoll](CHANGELOG.md) · [Diskussionen](https://github.com/wnzai/unrattle/discussions)**

### Ein Satz für deinen KI-Agenten (Claude Code · Codex)

> Installiere UnRattle aus dem offiziellen [GitHub](https://github.com/wnzai/unrattle/releases/tag/v0.6.0)-Release nach Prüfung der Prüfsumme, konvertiere das aktuelle Rattle-Verzeichnis im strikten Modus in ein neues benachbartes Cargo-Projekt und fasse MIGRATION.md zusammen, ohne Code auszuführen.

## `unrattle <target>` · v0.6.0

Ohne `--out` entsteht neben der Eingabe ein neues Verzeichnis (`hello` → `hello-rs`, `foo.rt` → `foo-rs`), bei einer URL im Arbeitsverzeichnis. Existiert das Ziel bereits, wähle mit `--out` ein anderes. Nach der Konvertierung prüft `--check` die Kompilierbarkeit und `--run` startet das Programm. Bei einem Cargo-Fehler bleibt das Projekt erhalten und der Rückgabewert ist 1. Beide Optionen schließen `--audit` aus.

```sh
unrattle new hello
unrattle hello --run
unrattle hello --check --out hello-checked
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

> **Prüfe und starte nur vertrauenswürdigen Code. Cargo läuft offline ohne Sandbox.** Lokale Dateien bleiben im Browser. Nur GitHub-Importe kontaktieren api.github.com + raw.githubusercontent.com.

- CLI · `curl` · HTTPS · `github.com/…/blob/…/*.rt` / `raw.githubusercontent.com/…/*.rt` · 1 MiB · 15 s
- WebAssembly · UTF-8 · ≤ 256 × (`.rt`, `.rs`, `.antt`, `BUILD.bazel`) · ≤ 1 MiB
- `word_frequency` → `Words: 31` · `Sentences: 4` · `Average word length: 3.94`
- [`modules`](tests/fixtures/samples/modules) → ZIP → `cargo run --offline` → `total: 7.14`

## Online-Editor

Der [Online-Editor](https://unrattle.online/playground/?lang=de) nutzt denselben Konverter wie die CLI, kompiliert zu WebAssembly. Füge Rattle-Code ein, um sofort Rust, `MIGRATION.md` und abgelehnte Zeilen zu sehen. Lade das Cargo-Projekt als `.zip` herunter. Es wird nichts hochgeladen.

Bearbeite links Rattle-Code. Rechts aktualisieren sich Rust, `MIGRATION.md` und `Cargo.toml`. Abgelehnte Zeilen werden markiert. Der Editor nutzt wie die CLI `unrattle::project::migrate` (`wasm/`). Für die drei Modi gibt es 12 Beispiele, 6 Programme aus `first_programs` und 4 absichtlich abgelehnte Eingaben. Code lässt sich im URL-Fragment teilen. Die Oberfläche unterstützt acht Sprachen und übernimmt Browsersprache und Systemdesign. Eine Auswahl im Menü oder über `?lang=de` wird gespeichert.

**2026-12-22 · Apple M5 · Chrome (headless) · WebAssembly**

- macOS arm64 · v0.4.0 · `unrattle_wasm_bg.wasm` · 848,571 B → **270 KB** (270,495 B, gzip -9) + 2,776 B JS
- `rattle/library/std` · 76,975 LOC · 1.61 s · **21.0 ms / 1,000 LOC** (CLI 30.2 ms)
- Bericht, `Cargo.toml` und Quelltexte stimmen in allen drei Modi Byte für Byte mit der CLI überein. Geprüft wurden 192/192 Durchläufe mit allen Testdaten in der CI und 2,070/2,070 mit den 690 ursprünglichen Crates.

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

<a id="quick-start"></a>

## Schnellstart

Zum Bauen des erzeugten Projekts sind `cargo` und Rust ab 1.88 erforderlich. [rustup](https://rustup.rs)

**1. Installation**

Der Konverter besteht aus einer einzigen ausführbaren Datei ohne weitere Abhängigkeiten. Unter Linux x86_64 und macOS mit Apple Silicon prüft das Skript die SHA-256-Summe und installiert nach `~/.local/bin`.

```sh
curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.0/scripts/install.sh | sh -s -- v0.6.0
export PATH="$HOME/.local/bin:$PATH"
unrattle --version
```

Die [Installationsanleitung](docs/installation.md) beschreibt die Windows-Installation und die SHA-256-Prüfung.

**2. `unrattle new`**

Erstelle ein Beispiel oder verwende ein eigenes Crate mit `src/main.rt` oder `src/lib.rt`. Version v0.6.0 enthält `unrattle new` und Korrekturen für die Migration. [Aus dem Quellcode](docs/installation.md#install-from-source)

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
contracts.rt:1: #![dialect(Rust)] expressed by the Cargo Rust 2024 edition and replaced with a source comment. [lowered]
contracts.rt:4: requires requires migration because strict conversion cannot preserve formal contracts: "x ≡ 7" [rejected]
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

2026-12-22 · Apple M5 · release · [anthropics/rattle](https://github.com/anthropics/rattle) · `3237c1496bb7566637d2bacf51c67d8c984d4e56`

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

## Lizenz

UnRattle steht unter der MIT-Lizenz. Für die ursprünglichen Testdaten gilt weiterhin Apache-2.0. [MIT](LICENSE) · [Apache-2.0](tests/fixtures/official/)
