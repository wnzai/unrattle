<div align="center">

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Deutsch](README.de.md) · **Français**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-dark.svg" />
  <img src="docs/assets/logo.svg" alt="UnRattle" width="320" />
</picture>

### Une commande transforme Rattle en projet Cargo Rust 2024 exécutable.

Dans le navigateur, déposez un fichier ou un dossier ou importez un lien .rt public de GitHub, vérifiez l’aperçu et téléchargez le ZIP.

Conversion locale hors ligne · `MIGRATION.md` · `#![dialect(Rust)]`

**`unrattle new hello && unrattle hello --run`**

[![CI](https://github.com/wunianze666-netizen/unrattle/actions/workflows/ci.yml/badge.svg)](https://github.com/wunianze666-netizen/unrattle/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/wunianze666-netizen/unrattle?label=Release&color=b4470f)](https://github.com/wunianze666-netizen/unrattle/releases/latest)
[![License](https://img.shields.io/github/license/wunianze666-netizen/unrattle?label=License&color=4a505b)](LICENSE)
[![Rust](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fwunianze666-netizen%2Funrattle%2Fmain%2FCargo.toml&query=%24.package%5B%27rust-version%27%5D&label=Rust&suffix=%2B&color=b4470f)](Cargo.toml)

**[▶ Éditeur en ligne](https://wunianze666-netizen.github.io/unrattle/playground/?lang=fr) · [Démarrage rapide](#quick-start) · [Installation](docs/installation.md) · [Site web](https://wunianze666-netizen.github.io/unrattle/?lang=fr) · [Tableau de compatibilité](docs/support-matrix.md) · [Résultats des mesures](#upstream-measurements) · [Démo hors ligne](demo/index.html)**

[Journal des modifications](CHANGELOG.md) · [Contribuer](CONTRIBUTING.md) · [Sécurité](SECURITY.md)

</div>

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/hero-dark.svg" />
  <img src="docs/assets/hero.svg" alt="word_frequency · 76/97 programmes aux sorties identiques · 10.7 ms pour 1 000 lignes" width="1200" />
</picture>
</div>

<p align="center">
  <a href="https://wunianze666-netizen.github.io/unrattle/playground/?lang=fr"><b>▶ Essayer dans le navigateur</b></a>
  <br />
  <sub>WebAssembly s’exécute dans le navigateur. Votre code reste sur cette page.</sub>
</p>

<p align="center">
  <a href="https://wunianze666-netizen.github.io/unrattle/playground/?lang=fr">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-dark.png" />
      <img src="docs/assets/playground.png" alt="Éditeur en ligne · Source Rattle → Rust · MIGRATION.md" width="900" />
    </picture>
  </a>
</p>

<p align="center">
  <img src="docs/assets/terminal.gif" alt="Session de terminal · unrattle new → convert → cargo run · linear_drop.rt:3" width="860" />
  <br />
  <sub>Session de terminal · <a href="https://github.com/asciinema/agg">agg</a> · <a href="scripts/brand/gif.sh">scripts/brand/gif.sh</a> · new → convert → cargo run = expected.txt · strict → linear_drop.rt:3</sub>
</p>

> Les preuves ne sont pas transférées. Le Rust généré ne bénéficie pas des garanties formelles de Rattle. Le mode avec contrôles ne vérifie qu’une forme précise de contrat et uniquement lors des appels effectués. Les fichiers AnTT et les preuves complexes nécessitent une migration manuelle. Le convertisseur indique le fichier, la ligne et le motif sans les traduire.

## `unrattle <target>` · v0.3.0

Sans `--out`, un dossier est créé à côté de l’entrée (`hello` → `hello-rs`, `foo.rt` → `foo-rs`) ou dans le répertoire courant pour une URL. S’il existe, choisissez un autre chemin avec `--out`. Après conversion, `--check` vérifie la compilation et `--run` lance le programme. Si Cargo échoue, le projet est conservé et le code de sortie vaut 1. Ces options sont incompatibles avec `--audit`.

```sh
unrattle new hello
unrattle hello --run
unrattle hello --check --out hello-checked
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

> **Vérifiez et exécutez uniquement du code de confiance. Cargo fonctionne hors ligne sans bac à sable.** Les fichiers locaux restent dans le navigateur. Seuls les imports GitHub contactent raw.githubusercontent.com.

- CLI · `curl` · HTTPS · `github.com/…/blob/…/*.rt` / `raw.githubusercontent.com/…/*.rt` · 1 MiB · 15 s
- WebAssembly · UTF-8 · ≤ 256 × (`.rt`, `.rs`, `.antt`, `BUILD.bazel`) · ≤ 1 MiB
- `word_frequency` → `Words: 31` · `Sentences: 4` · `Average word length: 3.94`
- [`modules`](tests/fixtures/samples/modules) → ZIP → `cargo run --offline` → `total: 7.14`

## Éditeur en ligne

L’[éditeur en ligne](https://wunianze666-netizen.github.io/unrattle/playground/?lang=fr) exécute le même convertisseur que la CLI, compilé en WebAssembly. Collez du code Rattle pour voir immédiatement le Rust, `MIGRATION.md` et les lignes refusées. Téléchargez le projet Cargo au format `.zip`. Aucun code n’est envoyé.

Modifiez le Rattle à gauche pour actualiser à droite le Rust, `MIGRATION.md` et `Cargo.toml`. Les lignes refusées sont surlignées. L’éditeur utilise `unrattle::project::migrate` de la CLI (`wasm/`). Essayez les trois modes avec 12 exemples, 6 programmes de `first_programs` et 4 cas de refus. Partagez le code dans le fragment de l’URL. L’interface propose huit langues, suit la langue du navigateur et le thème du système et mémorise le choix du menu ou de `?lang=fr`.

**2026-12-22 · Apple M5 · Chrome (headless) · WebAssembly**

- Linux / Pages v0.2.0 · `unrattle_wasm_bg.wasm` · 830,131 B · **266 KB (265,802 B, gzip -9)** · 273 KB (272,852 B, GitHub Pages, gzip) + 2.8 KB (JS, gzip)
- macOS v0.3.0 · 830,131 B → 266 KB (265,859 B, gzip -9)
- `rattle/library/std` · 76,975 LOC · 1.61 s · **21.0 ms / 1,000 LOC** (CLI 10.7 ms)
- Le rapport, `Cargo.toml` et les sources sont identiques à ceux de la CLI à l’octet près dans les trois modes. Résultats sur tous les cas de CI : 177/177 exécutions, et sur les 690 crates d’origine : 2,070/2,070.

### Reproduire les mesures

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

## Démarrage rapide

Pour compiler le projet généré, il faut `cargo` et Rust 1.88 ou ultérieur. [rustup](https://rustup.rs)

**1. Installation**

Le convertisseur est un binaire autonome sans dépendance supplémentaire. Sous Linux x86_64 et macOS avec Apple Silicon, le script vérifie la somme SHA-256 et installe le binaire dans `~/.local/bin`.

```sh
curl -fsSL https://raw.githubusercontent.com/wunianze666-netizen/unrattle/main/scripts/install.sh | sh
export PATH="$HOME/.local/bin:$PATH"
unrattle --version
```

Consultez le [guide d’installation](docs/installation.md) pour Windows et la vérification SHA-256.

**2. `unrattle new`**

Créez un exemple ou utilisez votre propre crate avec `src/main.rt` ou `src/lib.rt`. La version v0.3.0 inclut `unrattle new` et des correctifs de migration. [Depuis les sources](docs/installation.md#install-from-source)

```sh
unrattle new hello
```

**3. `unrattle convert`**

```sh
unrattle convert hello --out hello-rs
cd hello-rs && cargo run
```

Si la conversion est bloquée, aucun fichier n’est écrit et chaque problème apparaît sous la forme `file:line: reason [rejected]`. Le code de sortie vaut 0 en cas de succès, 1 en cas de blocage et 2 pour une erreur d’utilisation ou d’E/S. Le dossier `--out` doit être neuf ou vide et extérieur à l’entrée. Aucun fichier existant n’est écrasé.

## Trois modes

| Commande | Résultat |
| --- | --- |
| `unrattle convert <file-or-dir> --out <dir>` (strict, par défaut) | Le projet Cargo et `MIGRATION.md` ne sont écrits que si toutes les entrées sont compatibles. En cas de blocage, le rapport est envoyé sur stderr et le programme renvoie un code non nul sans écrire de fichier. |
| `unrattle convert <file-or-dir> --out <dir> --checked` | Ce mode étend le mode strict en transformant les contrats d’égalité pris en charge sur les entiers non signés en assertions à l’exécution. Elles ne portent que sur les appels exécutés et restent actives en production. |
| `unrattle convert <file-or-dir> --out <dir> --audit` | Seul `MIGRATION.md` est produit selon les critères du mode strict, blocages compris. L’audit renvoie `0` une fois terminé. |
| `unrattle new <dir>` | Créez un exemple ou utilisez votre propre crate avec `src/main.rt` ou `src/lib.rt`. |
| `unrattle --help`, `unrattle --version` | Aide et version |

Seules les fonctions libres simples sont contrôlées. Sont acceptés `requires { x ≡ 7 }` pour un paramètre entier non signé et `ensures { result ≡ 7 }` pour un retour entier non signé si le corps se limite à un littéral entier ou un identifiant. La constante doit tenir dans le type correspondant. Des espaces sont obligatoires autour de `≡`. Tout autre contrat bloque la conversion.

## Entrées et sorties

Seule une partie du dialecte Rust est prise en charge. Chaque fichier `.rt` doit déclarer `#![dialect(Rust)]`. (`.rt` / `.rs`)

Placez `main.rt`, `lib.rt`, `main.rs` ou `lib.rs` à la racine ou dans `src/`. Si un seul fichier source se trouve directement à l’un de ces emplacements, il peut porter un autre nom. Un tel point d’entrée avec `main` au premier niveau produit un exécutable, sinon une bibliothèque. Les chemins des cibles Cargo sont relatifs au projet. Les modules gardent leurs chemins relatifs aux sources et `.rt` devient `.rs`. Le paquet prend le nom du dossier ou `migrated-rattle` si ce nom est invalide.

Un fichier isolé est une cible autonome et sera refusé s’il contient `mod name;`. Convertissez le dossier du crate avec le fichier correspondant `name.rt`, `name.rs` ou `name/mod.*`. Les liens symboliques vers les sources sont suivis. Les fichiers AnTT sont recherchés dans toute l’arborescence. Pour un fichier isolé, seul ce fichier est examiné.

Les bibliothèques imbriquées comme `name/src/lib.rs` ne sont pas converties en dépendances. Les références comme `name::item` et les réglages suivants d’un fichier `BUILD.bazel` voisin de l’entrée sont refusés car ils modifient la sémantique du programme.

`crate_edition` · `crate_features` · `crate_env` · `debug_assertions`

Le projet contient les fichiers suivants. Les deux profils vérifient les dépassements de capacité et interrompent le processus en cas de panique.

`Cargo.toml` · `src/…` · `MIGRATION.md`

```toml
[profile.dev]
overflow-checks = true
panic = "abort"

[profile.release]
overflow-checks = true
panic = "abort"
```

Le rapport indique les attributs conservés, les marqueurs de dialecte transformés, les assertions ajoutées et les constructions refusées avec le chemin relatif à l’entrée, la ligne et le motif. Exemple en mode strict · `tests/fixtures/contracts.rt`

```text
contracts.rt:1: #![dialect(Rust)] expressed by the Cargo Rust 2024 edition and replaced with a source comment. [lowered]
contracts.rt:4: requires requires migration because strict conversion cannot preserve formal contracts: "x ≡ 7" [rejected]
```

## Limites et migration manuelle

- Les preuves ne sont pas transférées. Le Rust généré ne bénéficie pas des garanties formelles de Rattle. Le mode avec contrôles ne vérifie qu’une forme précise de contrat et uniquement lors des appels effectués.
- Les fichiers AnTT et les preuves complexes nécessitent une migration manuelle. Le convertisseur indique le fichier, la ligne et le motif sans les traduire.
- La syntaxe fantôme, les attributs de vérification comme `#[total]`, le code unsafe et le statut de sortie numérique de `main` sont également signalés sans conversion.
- Seule la syntaxe est vérifiée. Compilez et testez sur les plateformes cibles, puis vérifiez les dépendances, les macros, la résolution des modules et les différences de bibliothèque standard.

## Tests hors ligne

Rust 1.88 ou ultérieur. Les dépendances sont incluses pour permettre la compilation hors ligne. Les dépendances sont fournies dans `vendor/` et `.cargo/config.toml` y redirige crates.io. Les 15 tests d’intégration de `tests/cli.rs` compilent et exécutent les projets hors ligne. Ils comparent la sortie standard de 26 originaux inchangés et de 12 exemples thématiques à `expected.txt` octet par octet. Les 10 refus doivent préciser ligne et motif sans écrire de fichier. Les tests couvrent aussi l’aide, la version, les erreurs d’utilisation, les codes de sortie, `new` et la protection contre l’écrasement.

```sh
cargo fmt --check
cargo test --offline --locked -- --nocapture
```

[CI](.github/workflows/ci.yml) · [26/26 first_programs](tests/fixtures/official/README.md) · [12 · Exemples UnRattle](tests/fixtures/samples) · [10 · Exemples de refus](tests/fixtures/rejected) · [Tableau de compatibilité](docs/support-matrix.md)

<a id="upstream-measurements"></a>

## Résultats des mesures

2026-12-22 · Apple M5 · release · [anthropics/rattle](https://github.com/anthropics/rattle) · `3237c1496bb7566637d2bacf51c67d8c984d4e56`

`rattle/tests` + `rattle/examples` · `src/main.*` / `src/lib.*`

Sur 97 programmes avec `expected.txt` et `src/`, 76 (78%) produisent la sortie attendue, 19 sont refusés avec rapport et 2 échouent à la compilation. Aucune sortie ne diffère. Sur 690 crates avec point d’entrée, 166 (24%) passent en mode strict. La plupart des autres utilisent le langage Rattle classique avec contrats et preuves.

| Rattle | Résultat |
| --- | --- |
| `expected.txt` | 76/97 programmes aux sorties identiques |
| `tests/first_programs` | 26/26 |
| strict | 166/690 |
| Conversion réussie mais compilation impossible à cause des règles de Rust sur `Send` et dyn | `language/futures/many_awaits`, `language/hidden/stores` |

Dans le premier cas, le futur est `Send` uniquement dans Rattle. Dans le second, un trait utilisé comme `dyn` contient une `async fn`. L’analyse syntaxique ne détecte pas ces erreurs. Le temps global inclut le démarrage d’un processus par crate.

- CLI · 690 crates · 76,595 LOC · 2.97 s · 38.8 ms / 1,000 LOC
- CLI · `rattle/library/std` · audit · 76,975 LOC · 0.82 s · 10.7 ms / 1,000 LOC

```sh
git clone https://github.com/anthropics/rattle.git /tmp/rattle
cargo build --release --offline --locked
sh scripts/measure-upstream.sh /tmp/rattle target/release/unrattle
```

[Installation](docs/installation.md) · [Architecture](docs/architecture.md) · [Tableau de compatibilité](docs/support-matrix.md) · [Guide de migration](docs/migration-guide.md) · [Pages](site/README.md)

## [Site web](https://wunianze666-netizen.github.io/unrattle/?lang=fr) · [Démo hors ligne](demo/index.html)

Le site ne charge que des ressources de même origine. La démo statique s’ouvre directement depuis le disque et affiche `tests/fixtures/` et les résultats réels sans conversion en direct. Les liens suivants décrivent l’aperçu local, le déploiement Pages et la création du logo, de l’enregistrement et de l’image de partage.

[site/index.html](site/index.html) · [1280×640 · docs/assets/](docs/assets/) · [scripts/brand/](scripts/brand/) · [site/README.md](site/README.md#brand-assets)

## Licence

UnRattle est sous licence MIT. Les données de test d’origine restent sous Apache-2.0. [MIT](LICENSE) · [Apache-2.0](tests/fixtures/official/)
