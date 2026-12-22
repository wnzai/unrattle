<div align="center">

<img src="docs/assets/logo-mark.svg" width="64" height="64" alt="UnRattle" />

# UnRattle

Convertit le langage Rattle d’Anthropic (`.rt`, [`anthropics/rattle`](https://github.com/anthropics/rattle), `#![dialect(Rust)]`) en projet Cargo Rust standard exécutable et signale les blocages reconnus par fichier et numéro de ligne.

### **[▶ Essayer `word_frequency` dans le navigateur (WASM)](https://unrattle.online/playground/?lang=fr&example=word_frequency)** · **[🌐 Site officiel](https://unrattle.online/?lang=fr)**

**26/26 (100 %)** programmes officiels de démarrage ([`anthropics/rattle`](https://github.com/anthropics/rattle) `tests/first_programs`) convertis directement en Rust standard exécutable avec sortie identique octet par octet · **0** échec de compilation · **0** divergence de sortie · **3,92 s** pour analyser et convertir 690 crates (76 595 lignes) ([détails](#résultats-des-mesures)) · **Les preuves ne sont pas transférées.**

[![Release](https://img.shields.io/badge/release-v0.6.0-blue?style=flat-square)](https://github.com/wnzai/unrattle/releases/tag/v0.6.0)
[![GitHub Stars](https://img.shields.io/github/stars/wnzai/unrattle?style=flat-square)](https://github.com/wnzai/unrattle/stargazers)
[![CI](https://img.shields.io/github/actions/workflow/status/wnzai/unrattle/ci.yml?label=CI&style=flat-square)](https://github.com/wnzai/unrattle/actions/workflows/ci.yml)
[![WASM](https://img.shields.io/badge/WASM-315_KB_gzip-7356c5?style=flat-square)](wasm)
[![License](https://img.shields.io/badge/license-MIT-287d68?style=flat-square)](LICENSE)

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Deutsch](README.de.md) · **Français**

<a href="https://unrattle.online/playground/?lang=fr&example=word_frequency">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-wordfreq-dark.png" />
    <img src="docs/assets/playground-wordfreq-light.png" width="1000" alt="Playground WebAssembly UnRattle en ligne convertissant word_frequency (.rt) d'anthropics/rattle en Rust standard avec téléchargement Cargo ZIP" />
  </picture>
</a>
<br />
<sub>Playground v0.6.0 en ligne (WebAssembly local, aucun envoi) : convertit <code>word_frequency/src/main.rt</code> en Rust standard + Cargo ZIP. Cliquez pour ouvrir directement cet exemple.</sub>

</div>

## Pourquoi UnRattle

Rattle d’Anthropic suscite un engouement massif, mais ses dépôts restent étroitement couplés à Bazel et au dialecte `.rt`, ce qui freine l’expérimentation, le partage et l’intégration dans des flux Rust / Cargo classiques. UnRattle offre une sortie propre et sans enfermement vers Rust standard :

- **Playground navigateur sans installation (WASM, 0 envoi) :** Ouvrez un onglet, collez du code `.rt`, déposez un dossier / ZIP ou importez une URL GitHub publique et exportez un projet Cargo `.zip` prêt à exécuter — 100 % en local dans le navigateur.
- **CLI hors ligne en binaire unique :** Aucun compilateur Rattle ni Bazel requis. Convertissez des fichiers, des répertoires ou des URL GitHub hors ligne, avec `--check` / `--run` en option.
- **Zéro enfermement, zéro conversion silencieusement cassée :** Exportez un projet Cargo Rust standard (`Cargo.toml`, `src/*.rs`, `MIGRATION.md`). Tout ce que Rust ne peut pas préserver est bloqué avec le fichier et la ligne exacts plutôt que traduit à tort en silence.

### Comparaison synthétique

| Critère | Rester sur Rattle / Bazel | Réécriture manuelle ligne par ligne | UnRattle (WASM navigateur + CLI + Android) |
| --- | --- | --- | --- |
| Essai navigateur sans installation | Exige Bazel + environnement Rattle | Aucun | Playground WASM local instantané (0 envoi) |
| Vitesse de conversion | Sans objet | Heures ou jours à la main | **3,92 s** pour 690 crates (76 595 lignes) |
| Vérification octet par octet | Chaîne Rattle uniquement | Tests manuels requis | **26/26 (100 %)** `first_programs` · **0** erreur de build/sortie |
| Rapport de blocages par ligne | Aucun | Revue manuelle faillible | Diagnostic exact `fichier:ligne` ; rien n’est écrit en mode strict en cas de blocage |
| Confidentialité et hors ligne | Chaîne locale | Local | 100 % WASM local, CLI hors ligne et APK Android hors ligne |
| Export Cargo sans enfermement | Lié à `.rt` + Bazel | Projet Cargo standard | Export en un clic vers un projet Cargo / `.zip` Rust standard |

### Fonctionnement

```mermaid
flowchart LR
    A[".rt / Dépôt GitHub / ZIP"] --> B["UnRattle (WASM ou CLI)"]
    B --> C{"Validation stricte"}
    C -->|"Éligible"| D["Projet Cargo Rust standard"]
    C -->|"Bloqué"| E["Rapport MIGRATION.md par ligne (aucun fichier écrit)"]
```

## Exemple reproductible : `word_frequency` (`.rt` → Cargo ZIP) et blocages par ligne

1. **Essayer dans le navigateur (sans installation) :** Ouvrez [`word_frequency` dans le Playground](https://unrattle.online/playground/?lang=fr&example=word_frequency), examinez le Rust généré, `MIGRATION.md` et `Cargo.toml`, cliquez sur **Download Cargo ZIP**, décompressez et lancez `cargo run --offline`.
2. **Ou lancez la CLI sur le fichier amont** d’[`anthropics/rattle`](https://github.com/anthropics/rattle) (`3237c14`) :

```sh
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

Sortie vérifiée (identique octet par octet à [`expected.txt`](tests/fixtures/official/first_programs/word_frequency/expected.txt)) :

```text
Words: 31
Sentences: 4
Average word length: 3.94
Longest word: lighthouse
```

3. **En présence de preuves ou d’attributs de vérification reconnus, UnRattle s’arrête et pointe chaque ligne bloquante** (en mode strict, rien n’est écrit ; les blocages reconnus figurent dans `MIGRATION.md`) :

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-blocker-dark.png" />
    <img src="docs/assets/playground-blocker-light.png" width="960" alt="Playground UnRattle mettant en évidence la ligne 3 (#[total]) et la ligne 5 (ensures) de contract.rt comme blocages" />
  </picture>
  <br />
  <sub>Playground v0.6.0 en ligne sur <code>rejected/contract</code> (mode strict) : les lignes 3 et 5 sont signalées comme blocages et aucun fichier n’est écrit.</sub>
</div>

```text
contract.rt:3: Unsupported Rattle attribute "#[total]"; Rust cannot enforce its verification obligations. [rejected]
contract.rt:5: ensures requires migration because strict conversion cannot preserve formal contracts: "result ≡ specs.larger x y" [rejected]
```

> **Les preuves ne sont pas transférées.** Le Rust généré ne porte aucune garantie formelle de Rattle. Les fichiers AnTT, la syntaxe ghost, les attributs de vérification et les preuves complexes exigent une migration manuelle ; UnRattle signale les blocages reconnus avec le fichier, la ligne et le motif sans les traduire ni les ignorer silencieusement.

**[v0.6.0 CLI](https://github.com/wnzai/unrattle/releases/tag/v0.6.0) · [Site officiel](https://unrattle.online/?lang=fr) ([Miroir GitHub Pages](https://wnzai.github.io/unrattle/?lang=fr)) · [Import dépôt / ZIP](docs/repository-import.md) · [APK Android (signature officielle)](android/README.md) · [Démarrage rapide](#démarrage-rapide) · [Installation](docs/installation.md) · [Tableau de compatibilité](docs/support-matrix.md) · [Résultats des mesures](#résultats-des-mesures) · [Démo hors ligne](demo/index.html) · [Journal des modifications](CHANGELOG.md) · [Discussions](https://github.com/wnzai/unrattle/discussions)**

### Installation en une phrase avec votre agent IA (Claude Code · Codex)

> Vérifie la somme de contrôle de la version officielle sur [GitHub](https://github.com/wnzai/unrattle/releases/tag/v0.6.0), installe UnRattle et convertis le dossier Rattle courant en mode strict dans un nouveau projet Cargo voisin, sans exécuter le code, puis résume MIGRATION.md.

## `unrattle <target>` · v0.6.0

Sans `--out`, un dossier est créé à côté de l’entrée (`hello` → `hello-rs`, `foo.rt` → `foo-rs`) ou dans le répertoire courant pour une URL. S’il existe, choisissez un autre chemin avec `--out`. Après conversion, `--check` vérifie la compilation et `--run` lance le programme. Si Cargo échoue, le projet est conservé et le code de sortie vaut 1. Ces options sont incompatibles avec `--audit`.

```sh
unrattle new hello
unrattle hello --run
unrattle hello --check --out hello-checked
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

> **Vérifiez et exécutez uniquement du code de confiance. Cargo fonctionne hors ligne sans bac à sable.** Les fichiers locaux restent dans le navigateur. Seuls les imports GitHub contactent api.github.com + raw.githubusercontent.com.

- CLI · `curl` · HTTPS · `github.com/…/blob/…/*.rt` / `raw.githubusercontent.com/…/*.rt` · 1 MiB · 15 s
- WebAssembly · UTF-8 · ≤ 256 × (`.rt`, `.rs`, `.antt`, `BUILD.bazel`) · ≤ 1 MiB
- `word_frequency` → `Words: 31` · `Sentences: 4` · `Average word length: 3.94`
- [`modules`](tests/fixtures/samples/modules) → ZIP → `cargo run --offline` → `total: 7.14`

## Éditeur en ligne

L’[éditeur en ligne](https://unrattle.online/playground/?lang=fr) exécute le même convertisseur que la CLI, compilé en WebAssembly. Collez du code Rattle pour voir immédiatement le Rust, `MIGRATION.md` et les lignes refusées. Téléchargez le projet Cargo au format `.zip`. Aucun code n’est envoyé.

Modifiez le Rattle à gauche pour actualiser à droite le Rust, `MIGRATION.md` et `Cargo.toml`. Les lignes refusées sont surlignées. L’éditeur utilise `unrattle::project::migrate` de la CLI (`wasm/`). Essayez les trois modes avec 12 exemples, 6 programmes de `first_programs` et 4 cas de refus. Partagez le code dans le fragment de l’URL. L’interface propose huit langues, suit la langue du navigateur et le thème du système et mémorise le choix du menu ou de `?lang=fr`.

**2026-12-22 · Apple M5 · Chrome (headless) · WebAssembly**

- macOS arm64 · v0.4.0 · `unrattle_wasm_bg.wasm` · 848,571 B → **270 KB** (270,495 B, gzip -9) + 2,776 B JS
- `rattle/library/std` · 76,975 LOC · 1.61 s · **21.0 ms / 1,000 LOC** (CLI 30.2 ms)
- Le rapport, `Cargo.toml` et les sources sont identiques à ceux de la CLI à l’octet près dans les trois modes. Résultats sur tous les cas de CI : 192/192 exécutions, et sur les 690 crates d’origine : 2,070/2,070.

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
curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.0/scripts/install.sh | sh -s -- v0.6.0
export PATH="$HOME/.local/bin:$PATH"
unrattle --version
```

Consultez le [guide d’installation](docs/installation.md) pour Windows et la vérification SHA-256.

**2. `unrattle new`**

Créez un exemple ou utilisez votre propre crate avec `src/main.rt` ou `src/lib.rt`. La version v0.6.0 inclut `unrattle new` et des correctifs de migration. [Depuis les sources](docs/installation.md#install-from-source)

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

Rust 1.88 ou ultérieur. Les dépendances sont incluses pour permettre la compilation hors ligne. Les dépendances sont fournies dans `vendor/` et `.cargo/config.toml` y redirige crates.io. Les 18 tests d’intégration de `tests/cli.rs` compilent et exécutent les projets hors ligne. Ils comparent la sortie standard de 26 originaux inchangés et de 12 exemples thématiques à `expected.txt` octet par octet. Les 10 refus doivent préciser ligne et motif sans écrire de fichier. Les tests couvrent aussi l’aide, la version, les erreurs d’utilisation, les codes de sortie, `new` et la protection contre l’écrasement.

```sh
cargo fmt --check
cargo test --offline --locked -- --nocapture
```

[CI](.github/workflows/ci.yml) · [26/26 first_programs](tests/fixtures/official/README.md) · [12 · Exemples UnRattle](tests/fixtures/samples) · [10 · Exemples de refus](tests/fixtures/rejected) · [Tableau de compatibilité](docs/support-matrix.md)

<a id="upstream-measurements"></a>

## Résultats des mesures

2026-12-22 · Apple M5 · release · [anthropics/rattle](https://github.com/anthropics/rattle) · `3237c1496bb7566637d2bacf51c67d8c984d4e56`

`rattle/tests` + `rattle/examples` · `src/main.*` / `src/lib.*`

| Corpus | Résultat |
| --- | --- |
| Programmes officiels de démarrage (`tests/first_programs`, 26) | **26/26 (100 %)** convertis directement en Rust standard exécutable avec sortie identique octet par octet à `expected.txt` (**0** échec de compilation, **0** divergence) |
| Tous les programmes exécutables avec `expected.txt` et `src/` (97) | **84/97 (86 %)** convertis avec sortie identique octet par octet, **0** échec de compilation, **0** divergence ; les **13** autres contiennent des preuves formelles, du code `unsafe` ou une sémantique propre à Rattle et sont bloqués de manière proactive avec le fichier et la ligne exacts |
| Tous les répertoires de crates (`src/main.*` / `src/lib.*`, 690) | **201/690 (29 %)** réussissent la conversion stricte ; la plupart des autres sont des crates Rattle classiques comportant des contrats et des preuves formelles |

Chacun des 13 programmes exécutables bloqués est rejeté délibérément plutôt que traduit silencieusement en Rust cassé (par exemple, `language/futures/many_awaits` est bloqué en amont à `src/main.rs:41` et `language/hidden/stores` à `src/main.rs:56`).

- CLI · 690 crates · 76 595 lignes · **3,92 s** · 51,2 ms / 1 000 lignes (démarrage du processus inclus)
- CLI · `rattle/library/std` · audit · 76 975 lignes · 2,33 s · 30,2 ms / 1 000 lignes

```sh
git clone https://github.com/anthropics/rattle.git /tmp/rattle
cargo build --release --offline --locked
sh scripts/measure-upstream.sh /tmp/rattle target/release/unrattle
```

[Installation](docs/installation.md) · [Architecture](docs/architecture.md) · [Tableau de compatibilité](docs/support-matrix.md) · [Guide de migration](docs/migration-guide.md) · [Pages](site/README.md)

## [Site web](https://unrattle.online/?lang=fr) · [Démo hors ligne](demo/index.html)

Le site ne charge que des ressources de même origine. La démo statique s’ouvre directement depuis le disque et affiche `tests/fixtures/` et les résultats réels sans conversion en direct. Les liens suivants décrivent l’aperçu local, le déploiement Pages et la création du logo, de l’enregistrement et de l’image de partage.

[site/index.html](site/index.html) · [1280×640 · docs/assets/](docs/assets/) · [scripts/brand/](scripts/brand/) · [site/README.md](site/README.md#brand-assets)

## Licence

UnRattle est sous licence MIT. Les données de test d’origine restent sous Apache-2.0. [MIT](LICENSE) · [Apache-2.0](tests/fixtures/official/)
