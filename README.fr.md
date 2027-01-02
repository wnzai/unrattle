<div align="center">

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Deutsch](README.de.md) · **Français**

<br />

<a href="https://unrattle.online/?lang=fr">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/banner-dark.svg" />
    <img src="docs/assets/banner-light.svg" width="100%" alt="UnRattle — Brisez le verrouillage Rattle et convertissez .rt + BUILD.bazel en projet Cargo Rust standard en quelques millisecondes" />
  </picture>
</a>

<br />

### **Rattle d’Anthropic enferme votre code derrière `.rt` et Bazel. UnRattle fait sauter le verrou en quelques millisecondes.**

**Envie d’exécuter les exemples d’Anthropic Rattle sans installer Bazel ? Collez un lien de sous-dossier GitHub et obtenez un projet Rust standard prêt pour `cargo run` — la conversion prend quelques millisecondes (~1–2 s téléchargement GitHub inclus, hors compilation Cargo).**

**Rust pur / WASM · Zéro installation · Zéro envoi — `26/26 (100 %)` `first_programs` officiels identiques octet par octet, `84/97` programmes exécutables upstream avec `0` échec de compilation et `0` écart de sortie, `690` crates (`76 595` lignes) en `3,92 s`.**

Déposez un fichier `.rt`, un dossier, un ZIP ou une URL GitHub pour exporter `Cargo.toml` + `src/*.rs` + `MIGRATION.md` standard — les preuves formelles et `unsafe` sont signalés par `fichier:ligne` exact, jamais supprimés en silence.

[![Stars](https://img.shields.io/github/stars/wnzai/unrattle?style=for-the-badge&color=2563eb&labelColor=0b0b0e)](https://github.com/wnzai/unrattle) [![Release](https://img.shields.io/github/v/release/wnzai/unrattle?style=for-the-badge&color=2563eb&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/releases/latest) [![Downloads](https://img.shields.io/github/downloads/wnzai/unrattle/total?style=for-the-badge&color=0284c7&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/releases) [![License](https://img.shields.io/badge/License-MIT-10b981?style=for-the-badge&labelColor=0b0b0e)](LICENSE) [![Rust](https://img.shields.io/badge/Pure-Rust_%2F_WASM-1d4ed8?style=for-the-badge&logo=rust&logoColor=white&labelColor=0b0b0e)](src) [![Playground](https://img.shields.io/badge/Playground-Try_Online-0ea5e9?style=for-the-badge&logo=webassembly&logoColor=white&labelColor=0b0b0e)](https://unrattle.online/playground/) [![CI](https://img.shields.io/github/actions/workflow/status/wnzai/unrattle/ci.yml?branch=main&style=for-the-badge&label=CI&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/actions/workflows/ci.yml)

**[▶ Ouvrir le Playground navigateur](https://unrattle.online/playground/)** &nbsp;·&nbsp; **[🌐 Site officiel](https://unrattle.online/?lang=fr)** &nbsp;·&nbsp; **[📦 Version v0.6.36](https://github.com/wnzai/unrattle/releases/tag/v0.6.36)** &nbsp;·&nbsp; **[⚡ Pourquoi UnRattle](#why-unrattle)**

**[Essai sans installation (plus rapide en Chine continentale)](https://unrattle.pages.dev/playground/) · [Premier lancement et alertes](docs/first-run.md)**

```sh
curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.36/scripts/install.sh | sh -s -- v0.6.36
export PATH="$HOME/.local/bin:$PATH"
unrattle https://github.com/anthropics/rattle/tree/main/rattle/tests/first_programs/word_frequency --run
```

<sub>Installé dans <code>~/.local/bin</code> ; ajoutez <code>export PATH="$HOME/.local/bin:$PATH"</code> à votre configuration shell (ex. <code>~/.zshrc</code> ou <code>~/.bashrc</code>) pour le conserver dans le <code>PATH</code>.</sub>

[Pourquoi UnRattle](#why-unrattle) · [Démarrage rapide](#démarrage-rapide) · [Éditeur en ligne](#éditeur-en-ligne) · [Résultats](#résultats-des-mesures) · [Tableau de compatibilité](docs/support-matrix.md) · [Guide de migration](docs/migration-guide.md) · [APK Android](android/README.md) · [FAQ](#foire-aux-questions-faq)

<br />

<a href="https://unrattle.online/playground/?lang=fr&example=word_frequency">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/demo-dark.gif" />
    <img src="docs/assets/demo-light.gif" width="960" alt="Scène de conversion en direct d’UnRattle : faisceau lumineux transformant .rt et BUILD.bazel en Cargo.toml + src/*.rs avec compteur temps réel et blocages exacts fichier:ligne en mode strict" />
  </picture>
</a>
<br />
<sub>Enregistré depuis <a href="https://unrattle.online/?lang=fr">unrattle.online</a> : <b>Word Frequency</b> retire <code>#![dialect(Rust)]</code> et <code>BUILD.bazel</code> à l’octet près, <b>Nested Crate</b> devient une dépendance path Cargo, et <b>Proof Blocker</b> épingle les lignes 3 et 5 de <code>contract.rt</code>. Cliquez pour essayer en WebAssembly.</sub>

</div>

### 🤖 Installation en une phrase pour votre agent IA

Collez ceci dans Claude Code, Codex ou tout autre agent de code :

```text
Installe UnRattle depuis la release GitHub officielle sur https://github.com/wnzai/unrattle (exécute scripts/install.sh, qui vérifie le SHA-256), puis convertis le dossier Rattle courant en un nouveau projet Cargo voisin en mode strict sans l’exécuter, et résume MIGRATION.md.
```

## Exemple reproductible : `word_frequency` (`.rt` → Cargo ZIP) et blocages par ligne

1. **Essayer dans le navigateur (sans installation) :** Ouvrez [`word_frequency` dans le Playground](https://unrattle.online/playground/?lang=fr&example=word_frequency), examinez le Rust généré, `MIGRATION.md` et `Cargo.toml`, cliquez sur **Download Cargo ZIP**, décompressez et lancez `cargo run --offline`.
2. **Ou lancez la CLI sur le fichier amont** d’[`anthropics/rattle`](https://github.com/anthropics/rattle) (`3237c14`) :

```sh
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

Sortie vérifiée (identique octet par octet à [`expected.txt`](tests/fixtures/official/first_programs/word_frequency/expected.txt) ; extrait des 4 premières lignes de synthèse, suivies de l’histogramme des 5 mots les plus fréquents et de la ligne `Used only once`) :

```text
Words: 31
Sentences: 4
Average word length: 3.94
Longest word: lighthouse
...
```

3. **En présence de preuves ou d’attributs de vérification reconnus, UnRattle s’arrête et pointe chaque ligne bloquante** (en mode strict, rien n’est écrit ; les blocages reconnus figurent dans `MIGRATION.md`) :

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-blocker-dark.png" />
    <img src="docs/assets/playground-blocker-light.png" width="960" alt="Playground UnRattle mettant en évidence la ligne 3 (#[total]) et la ligne 5 (ensures) de contract.rt comme blocages" />
  </picture>
  <br />
  <sub>Playground v0.6.10 en ligne sur <code>rejected/contract</code> (mode strict) : les lignes 3 et 5 sont signalées comme blocages et aucun fichier n’est écrit.</sub>
</div>

```text
contract.rt:3: Unsupported Rattle attribute "#[total]"; Rust cannot enforce its verification obligations. [rejected]
contract.rt:5: ensures clause needs migration because strict conversion cannot preserve formal contracts: "result ≡ specs.larger x y" [rejected]
```

> **Les preuves ne sont pas transférées.** Le Rust généré ne porte aucune garantie formelle de Rattle. Les fichiers AnTT, la syntaxe ghost, les attributs de vérification et les preuves complexes exigent une migration manuelle ; UnRattle signale les blocages reconnus avec le fichier, la ligne et le motif sans les traduire ni les ignorer silencieusement.

**[v0.6.36 CLI](https://github.com/wnzai/unrattle/releases/tag/v0.6.36) · [Site officiel](https://unrattle.online/?lang=fr) ([Miroir GitHub Pages](https://wnzai.github.io/unrattle/?lang=fr)) · [Import dépôt / ZIP](docs/repository-import.md) · [APK Android (signature officielle)](android/README.md) · [Démarrage rapide](#démarrage-rapide) · [Installation](docs/installation.md) · [Tableau de compatibilité](docs/support-matrix.md) · [Résultats des mesures](#résultats-des-mesures) · [Démo hors ligne](demo/index.html) · [Journal des modifications](CHANGELOG.md) · [Discussions](https://github.com/wnzai/unrattle/discussions)** · [miroir pages.dev (plus rapide en Chine continentale)](https://unrattle.pages.dev/playground/)

## `unrattle <target>` · v0.6.36

Sans `--out`, un dossier est créé à côté de l’entrée (`hello` → `hello-rs`, `foo.rt` → `foo-rs`) ou dans le répertoire courant pour une URL. S’il existe, choisissez un autre chemin avec `--out`. Après conversion, `--check` vérifie la compilation et `--run` lance le programme. Si Cargo échoue, le projet est conservé et le code de sortie vaut 1. Ces options sont incompatibles avec `--audit`.

```sh
unrattle new hello
unrattle hello --run
unrattle hello --check --out hello-checked
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

> **Vérifiez et exécutez uniquement du code de confiance. Cargo fonctionne hors ligne sans bac à sable.** Les fichiers locaux restent dans le navigateur. Seuls les imports GitHub contactent api.github.com + raw.githubusercontent.com.

- CLI · `curl` · HTTPS · `/tree/<ref>/<dir>` (API GitHub + `raw.githubusercontent.com` à la demande ; 60/h anonyme, `GITHUB_TOKEN` augmente la limite) · racine `github.com/<owner>/<repo>` (`codeload.github.com` ZIP, ≤ 256 MiB) · `blob`/`raw` `.rt` (≤ 1 MiB)
- WebAssembly · UTF-8 · ≤ 256 × (`.rt`, `.rs`, `.antt`, `BUILD.bazel`) · ≤ 1 MiB
- `word_frequency` → `Words: 31` · `Sentences: 4` · `Average word length: 3.94`
- [`modules`](tests/fixtures/samples/modules) → ZIP → `cargo run --offline` → `total: 7.14`

## Éditeur en ligne

L’[éditeur en ligne](https://unrattle.online/playground/?lang=fr) exécute le même convertisseur que la CLI, compilé en WebAssembly. Collez du code Rattle pour voir immédiatement le Rust, `MIGRATION.md` et les lignes refusées. Téléchargez le projet Cargo au format `.zip`. Aucun code n’est envoyé.

Modifiez le Rattle à gauche pour actualiser à droite le Rust, `MIGRATION.md` et `Cargo.toml`. Les lignes refusées sont surlignées. L’éditeur utilise `unrattle::project::migrate` de la CLI (`wasm/`). Essayez les trois modes avec 14 exemples, 6 programmes de `first_programs` et 5 cas de refus. Partagez le code dans le fragment de l’URL. L’interface propose huit langues, suit la langue du navigateur et le thème du système et mémorise le choix du menu ou de `?lang=fr`.

**Apple M5 · Chrome (headless) · WebAssembly**

- macOS arm64 (Rust 1.88, Binaryen 134) · `unrattle_wasm_bg.wasm` · 804,409 B → **313 KB** (313,402 B, gzip -9, 1 KB = 1,000 B) + 2,776 B JS
- `rattle/library/std` · 76,975 LOC · 1.61 s · **21.0 ms / 1,000 LOC** (CLI 30.2 ms)
- Le rapport, `Cargo.toml` et les sources sont identiques à ceux de la CLI à l’octet près dans les trois modes. Résultats sur tous les cas de CI : 213/213 exécutions, et sur les 690 crates d’origine : 2,070/2,070.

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

<a id="why-unrattle"></a>

## Pourquoi choisir UnRattle ?

[`anthropics/rattle`](https://github.com/anthropics/rattle) officiel cible `x86_64-linux` avec Bazel, et les portages communautaires (tel PR #1704 pour Windows/ARM64/macOS) documentent des couches OS non prouvées. Pour le code `#![dialect(Rust)]` pris en charge, UnRattle fournit une sortie locale vers Cargo standard (vérification syntaxique uniquement ; compiler et tester avec `cargo`, preuves non transférées) :

| Critère | Rester sur Rattle / Bazel | Réécriture manuelle | **UnRattle (WASM + CLI + Android)** |
| --- | --- | --- | --- |
| **Plateformes cibles** | `x86_64-linux` officiel (portages communautaires non prouvés) | Toute cible Rust | **Projet Cargo standard pour macOS, Linux, Windows et ARM64** |
| **Ce qu’il faut installer** | Bazel + dépôt Rattle + chaîne C++/Rust | Éditeur + portage manuel | **Rien dans le navigateur (WASM)** · ou **1 CLI hors ligne** |
| **Taille de téléchargement** | Binaire Bazel + dépôt Rattle + cache | N/A | **313 Ko** WASM gzip · **871 Ko** CLI macOS · **999 Ko** CLI Linux · **530 Ko** APK |
| **Vitesse de conversion** | Installation + build Bazel à froid (minutes) | Heures ou jours à la main | **3,92 s** pour **690 crates (76 595 lignes)** · WASM **21,0 ms / 1k lignes** |
| **`first_programs` officiels** | Chaîne Rattle uniquement | Tests manuels | **26/26 (100 %)** vers Rust exécutable, **identique octet par octet** |
| **Corpus amont exécutable** | Chaîne Rattle uniquement | Risque d’omissions | **84/97** octet par octet · **0** échec de build · **0** divergence |
| **Preuves & `unsafe`** | Vérifié dans Rattle | Facile à perdre en silence | **Diagnostic exact `fichier:ligne`** — le mode strict n’écrit rien |
| **Confidentialité & hors ligne** | Chaîne locale | Local | **0 octet envoyé** · 100 % WASM local, CLI et APK hors ligne |
| **Verrouillage & portabilité** | Lié à `.rt` + `BUILD.bazel` | Cargo standard | **ZIP standard `Cargo.toml` + `src/*.rs` en un clic** — tourne partout |

<sub>Tous les chiffres sont réels et reproductibles : mesures amont sur <code>anthropics/rattle@3237c14</code> via <code>sh scripts/measure-upstream.sh</code> ; tailles de release via <code>gh release view v0.6.36</code> ; taille WASM gzip via <code>sh scripts/build-wasm.sh</code>.</sub>

<a id="quick-start"></a>

## Démarrage rapide

Pour compiler le projet généré, il faut `cargo` et Rust 1.88 ou ultérieur. [rustup](https://rustup.rs)

**1. Installation**

Le convertisseur est un binaire autonome sans dépendance supplémentaire. Sous Linux x86_64 et macOS avec Apple Silicon, le script vérifie la somme SHA-256 et installe le binaire dans `~/.local/bin`.

```sh
curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.36/scripts/install.sh | sh -s -- v0.6.36
export PATH="$HOME/.local/bin:$PATH"
unrattle --version
```

Consultez le [guide d’installation](docs/installation.md) pour Windows et la vérification SHA-256.

**2. `unrattle new`**

Créez un exemple ou utilisez votre propre crate avec `src/main.rt` ou `src/lib.rt`. La version v0.6.36 inclut `unrattle new` et des correctifs de migration. [Depuis les sources](docs/installation.md#install-from-source)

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
contracts.rt:1: #![dialect(Rust)] removed; edition is set in Cargo.toml. [lowered]
contracts.rt:4: requires clause needs migration because strict conversion cannot preserve formal contracts: "x ≡ 7" [rejected]
```

## Limites et migration manuelle

- Les preuves ne sont pas transférées. Le Rust généré ne bénéficie pas des garanties formelles de Rattle. Le mode avec contrôles ne vérifie qu’une forme précise de contrat et uniquement lors des appels effectués.
- Les fichiers AnTT et les preuves complexes nécessitent une migration manuelle. Le convertisseur indique le fichier, la ligne et le motif sans les traduire.
- La syntaxe fantôme, les attributs de vérification comme `#[total]`, le code unsafe et le statut de sortie numérique de `main` sont également signalés sans conversion.
- Seule la syntaxe est vérifiée. Compilez et testez sur les plateformes cibles, puis vérifiez les dépendances, les macros, la résolution des modules et les différences de bibliothèque standard.

## Tests hors ligne

Rust 1.88 ou ultérieur. Les dépendances sont incluses pour permettre la compilation hors ligne. Les dépendances sont fournies dans `vendor/` et `.cargo/config.toml` y redirige crates.io. Les 18 tests d’intégration de `tests/cli.rs` compilent et exécutent les projets hors ligne. Ils comparent la sortie standard de 26 originaux inchangés et de 14 exemples thématiques à `expected.txt` octet par octet. Les 10 refus doivent préciser ligne et motif sans écrire de fichier. Les tests couvrent aussi l’aide, la version, les erreurs d’utilisation, les codes de sortie, `new` et la protection contre l’écrasement.

```sh
cargo fmt --check
cargo test --offline --locked -- --nocapture
```

[CI](.github/workflows/ci.yml) · [26/26 first_programs](tests/fixtures/official/README.md) · [12 · Exemples UnRattle](tests/fixtures/samples) · [10 · Exemples de refus](tests/fixtures/rejected) · [Tableau de compatibilité](docs/support-matrix.md)

<a id="upstream-measurements"></a>

## Résultats des mesures

Apple M5 · release · [anthropics/rattle](https://github.com/anthropics/rattle) · `3237c1496bb7566637d2bacf51c67d8c984d4e56`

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

## Foire aux questions (FAQ)

<details>
<summary><strong>UnRattle envoie-t-il mon code vers un serveur distant ?</strong></summary>

Non. La CLI native comme le Playground navigateur s’exécutent à 100 % en local : le Playground fait tourner exactement le même convertisseur Rust compilé en WebAssembly dans votre navigateur. Aucune requête réseau n’a lieu, sauf si vous collez explicitement une URL GitHub publique à importer (`api.github.com` et `raw.githubusercontent.com`).

</details>

<details>
<summary><strong>Comment sont traités les preuves formelles, les contrats (<code>requires</code> / <code>ensures</code>) et <code>unsafe</code> ?</strong></summary>

UnRattle ne supprime jamais de preuves en silence et n’écrit pas de Rust bancal. En mode `strict` par défaut, tout contrat formel, attribut de vérification Rattle (tel que `#[total]`), fichier de preuve `.antt`, syntaxe ghost ou bloc `unsafe` stoppe la conversion avec un diagnostic exact `fichier:ligne` sans écrire aucun fichier. Utilisez `--audit` pour obtenir le rapport `MIGRATION.md` complet, ou `--checked` pour abaisser les contrats d’égalité non signés pris en charge en assertions à l’exécution.

</details>

<details>
<summary><strong>Le projet Rust Cargo généré peut-il être compilé et exécuté totalement hors ligne ?</strong></summary>

Oui. UnRattle produit un `Cargo.toml` standard et autonome (contrôles de débordement et `panic = "abort"` activés) ainsi que `src/*.rs`, sans dépendance à Bazel ni au runtime Rattle. Les projets reposant sur la bibliothèque standard se compilent et s’exécutent directement via `cargo run --offline`.

</details>

<details>
<summary><strong>Le Playground navigateur (WASM) et la CLI produisent-ils une sortie strictement identique ?</strong></summary>

Oui, octet par octet. Les deux sont compilés à partir de la même crate Rust centrale et la CI vérifie en continu la parité octet par octet entre le module WebAssembly et la CLI native sur l’ensemble des fixtures (`wasm/tests/parity.mjs`).

</details>

<details>
<summary><strong>UnRattle risque-t-il d’écraser mes fichiers existants ?</strong></summary>

Non. `--out` doit pointer vers un dossier nouveau ou vide en dehors de l’arborescence source, et au moindre blocage en mode `strict` ou `checked`, UnRattle quitte avec un code non nul sans écrire de sortie partielle.

</details>

## Documentation

| Document | Description |
| --- | --- |
| [Architecture](docs/architecture.md) | Pipeline de conversion, organisation des crates et invariants de conception |
| [Tableau de compatibilité](docs/support-matrix.md) | Constructions prises en charge, exemples officiels et refus délibérés |
| [Guide de migration](docs/migration-guide.md) | Migrer les constructions Rattle bloquées vers du Rust standard |
| [Installation et versions](docs/installation.md) | Compilation hors ligne, binaires précompilés et vérification SHA-256 |
| [Import de dépôts](docs/repository-import.md) | Importer des dossiers locaux, archives ZIP et dépôts GitHub publics |
| [Site web et Playground](site/README.md) | Aperçu local, workflow GitHub Pages et ressources visuelles |
| [Journal des modifications](CHANGELOG.md) | Historique des versions et évolutions notables |
| [Politique de sécurité](SECURITY.md) | Garanties hors ligne et signalement de vulnérabilités |

## Contribuer et communauté

Les contributions sont les bienvenues : exemples de syntaxe Rattle amont, tests de non-régression, correctifs ou traductions de la documentation et de l’interface. Consultez [CONTRIBUTING.md](CONTRIBUTING.md) pour les consignes.

Exécutez cette vérification locale avant d’ouvrir une pull request :

```sh
cargo fmt --check && cargo test --locked
```

- Questions et idées : [GitHub Discussions](https://github.com/wnzai/unrattle/discussions)
- Signalements de bugs et suggestions : [GitHub Issues](https://github.com/wnzai/unrattle/issues)

## Projets associés et remerciements

### Autres projets par `@wnzai`

- **[Magpie-Rust](https://github.com/wnzai/magpie-rust)** — Passerelle locale ultralégère en Rust pur pour Claude Code / Codex / OpenCode (pont de protocoles bidirectionnel, protection anti-boucle de budget et coupe-circuit mobile en un geste).
- **[Curtain](https://github.com/wnzai/curtain)** — Visualisez et masquez ce que les agents de contrôle d’ordinateur voient sur votre écran Mac (couche locale d’audit et de masquage pour Skydive / Claude Computer Use).
- **[Parachute](https://github.com/wnzai/parachute)** — Masque automatiquement en local les textes sensibles et captures d’écran avant leur envoi à une IA, et détecte les instructions cachées sur les pages web.
- **[PortaPlug](https://github.com/wnzai/portaplug)** — Convertissez et exécutez sans friction les plugins OpenAI/Codex dans Claude Code, Cursor et OpenCode.

### Remerciements amont

- **[`anthropics/rattle`](https://github.com/anthropics/rattle)** — Langage, compilateur et corpus officiel Apache-2.0 (`tests/first_programs`) utilisés pour la vérification octet par octet.
- **Écosystème Rust & WebAssembly** — `rustc`, `cargo` et `wasm-bindgen`, qui font tourner CLI hors ligne et WASM local identiques à partir d’un seul crate en Rust pur.

Communauté · [LINUX DO](https://linux.do/)

[Autres outils ↗](https://github.com/wnzai) · [PixelPatch](https://github.com/wnzai/pixelpatch) · [Kerf3D](https://github.com/wnzai/kerf3d)

## ⭐ Star History

<a href="https://www.star-history.com/?repos=wnzai%2Funrattle&type=date&legend=top-left">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&theme=dark&legend=top-left" />
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&legend=top-left" />
    <img alt="Star History Chart for wnzai/unrattle" src="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&legend=top-left" />
  </picture>
</a>

## Licence

UnRattle est sous licence MIT. Les données de test d’origine restent sous Apache-2.0. [MIT](LICENSE) · [Apache-2.0](tests/fixtures/official/)

---

<sub>Projet open source indépendant ; sans affiliation ni approbation d’Anthropic.</sub>
