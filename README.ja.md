<div align="center">

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · **日本語** · [한국어](README.ko.md) · [Español](README.es.md) · [Deutsch](README.de.md) · [Français](README.fr.md)

<br />

<a href="https://unrattle.online/?lang=ja">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/banner-dark.svg" />
    <img src="docs/assets/banner-light.svg" width="100%" alt="UnRattle — Rattle のロックインを破壊し、.rt と BUILD.bazel を標準 Rust Cargo プロジェクトへ数ミリ秒で変換" />
  </picture>
</a>

<br />

### **Anthropic の Rattle がコードを `.rt` と Bazel に閉じ込める。UnRattle が殻を破ってミリ秒で解き放つ。**

**Bazel を入れずに Anthropic Rattle のサンプルコードを動かしたい？GitHub のサブディレクトリリンクを貼るだけで `cargo run` できる標準 Rust プロジェクトが手に入ります。変換自体はミリ秒単位（GitHub 取得込みで約 1–2 秒、Cargo コンパイル除く）。**

**純 Rust / WASM · インストール不要 · アップロード不要 — 公式 `first_programs` `26/26 (100%)` がバイト単位で一致、上流の実行可能プログラム `84/97` でビルド失敗 `0`・出力不一致 `0`、`690` crate（`76,595` 行）を `3.92 s` で一括変換。**

`.rt` ファイル、フォルダー、ZIP、GitHub URL を渡すだけで標準 `Cargo.toml` + `src/*.rs` + `MIGRATION.md` を生成。形式的証明や `unsafe` は `file:line` で正確に特定し、黙って捨てません。

[![Stars](https://img.shields.io/github/stars/wnzai/unrattle?style=for-the-badge&color=2563eb&labelColor=0b0b0e)](https://github.com/wnzai/unrattle) [![Release](https://img.shields.io/github/v/release/wnzai/unrattle?style=for-the-badge&color=2563eb&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/releases/latest) [![Downloads](https://img.shields.io/github/downloads/wnzai/unrattle/total?style=for-the-badge&color=0284c7&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/releases) [![License](https://img.shields.io/badge/License-MIT-10b981?style=for-the-badge&labelColor=0b0b0e)](LICENSE) [![Rust](https://img.shields.io/badge/Pure-Rust_%2F_WASM-1d4ed8?style=for-the-badge&logo=rust&logoColor=white&labelColor=0b0b0e)](src) [![Playground](https://img.shields.io/badge/Playground-Try_Online-0ea5e9?style=for-the-badge&logo=webassembly&logoColor=white&labelColor=0b0b0e)](https://unrattle.online/playground/) [![CI](https://img.shields.io/github/actions/workflow/status/wnzai/unrattle/ci.yml?branch=main&style=for-the-badge&label=CI&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/actions/workflows/ci.yml)

**[▶ ブラウザーで今すぐ試す（Playground）](https://unrattle.online/playground/)** &nbsp;·&nbsp; **[🌐 公式サイト](https://unrattle.online/?lang=ja)** &nbsp;·&nbsp; **[📦 v0.6.37 リリース](https://github.com/wnzai/unrattle/releases/tag/v0.6.37)** &nbsp;·&nbsp; **[⚡ なぜ UnRattle か](#why-unrattle)**

**[インストール不要のデモ（中国大陸から高速）](https://unrattle.pages.dev/playground/) · [初回起動と警告](docs/first-run.md)**

```sh
curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.37/scripts/install.sh | sh -s -- v0.6.37
export PATH="$HOME/.local/bin:$PATH"
unrattle https://github.com/anthropics/rattle/tree/main/rattle/tests/first_programs/word_frequency --run
```

<sub><code>~/.local/bin</code> にインストールされます。永続化するには <code>export PATH="$HOME/.local/bin:$PATH"</code> をシェル設定ファイル（<code>~/.zshrc</code> や <code>~/.bashrc</code> など）に追記してください。</sub>

[なぜ UnRattle か](#why-unrattle) · [クイックスタート](#クイックスタート) · [ブラウザーで試す](#ブラウザーで試す) · [測定結果](#測定結果) · [対応一覧](docs/support-matrix.md) · [移行ガイド](docs/migration-guide.md) · [Android APK](android/README.md) · [よくある質問](#よくある質問faq)

<br />

<a href="https://unrattle.online/playground/?lang=ja&example=word_frequency">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/demo-dark.gif" />
    <img src="docs/assets/demo-light.gif" width="960" alt="UnRattle 変換ステージ：スキャン光帯が .rt と BUILD.bazel を 1 行ずつ標準 Rust Cargo.toml + src/*.rs に変換し、右上にリアルタイム計測と strict モードの file:line ブロックを表示" />
  </picture>
</a>
<br />
<sub><a href="https://unrattle.online/?lang=ja">unrattle.online</a> のライブ変換ステージ録画：<b>Word Frequency</b> は <code>#![dialect(Rust)]</code> と <code>BUILD.bazel</code> を剥がしてバイト単位で一致、<b>Nested Crate</b> は Cargo path 依存に、<b>Proof Blocker</b> は strict モードで <code>contract.rt</code> の 3・5 行目を特定。クリックで WASM 試用。</sub>

</div>

### 🤖 AI エージェントに一言でインストール

Claude Code、Codex などのコーディングエージェントに貼り付けてください：

```text
https://github.com/wnzai/unrattle の公式 GitHub リリースから UnRattle をインストールし（SHA-256 を検証する scripts/install.sh を実行）、現在の Rattle ディレクトリを strict モードで同じ階層の新しい Cargo プロジェクトに変換してください。コードは実行せず、MIGRATION.md を要約してください。
```

## 再現可能な実例：`word_frequency`（`.rt` → Cargo ZIP）と行番号によるブロック箇所の特定

1. **ブラウザーで試す（インストール不要）：** [Playground で `word_frequency` を開く](https://unrattle.online/playground/?lang=ja&example=word_frequency) → 生成された Rust・`MIGRATION.md`・`Cargo.toml` を確認し、**Download Cargo ZIP** を展開して `cargo run --offline` を実行します。
2. **または CLI で上流ファイルを直接実行**（[`anthropics/rattle`](https://github.com/anthropics/rattle) `@3237c14`）：

```sh
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

実測出力（上流 [`expected.txt`](tests/fixtures/official/first_programs/word_frequency/expected.txt) とバイト単位で一致；以下は先頭 4 行の抜粋で、続きに上位 5 語の頻度ヒストグラムと `Used only once` 行が出力されます）：

```text
Words: 31
Sentences: 4
Average word length: 3.94
Longest word: lighthouse
...
```

3. **認識された証明や検証属性が含まれる場合、UnRattle は停止してブロック行番号を明示します**（厳密モードでは何も書き込まず、`MIGRATION.md` に認識されたブロック箇所を列挙します）：

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-blocker-dark.png" />
    <img src="docs/assets/playground-blocker-light.png" width="960" alt="公開中の UnRattle Playground で contract.rt の 3 行目 (#[total]) と 5 行目 (ensures) のブロック箇所を強調表示" />
  </picture>
  <br />
  <sub>公開中の v0.6.10 Playground での <code>rejected/contract</code>（厳密モード）：3 行目と 5 行目をブロック箇所として特定し、ファイルは書き出しません。</sub>
</div>

```text
contract.rt:3: Unsupported Rattle attribute "#[total]"; Rust cannot enforce its verification obligations. [rejected]
contract.rt:5: ensures clause needs migration because strict conversion cannot preserve formal contracts: "result ≡ specs.larger x y" [rejected]
```

> **証明は移行されません。** 生成された Rust に Rattle の形式的保証は引き継がれません。AnTT ファイル、ghost 構文、検証属性、複雑な証明は手動移行が必要であり、UnRattle は認識されたブロック箇所をファイル・行番号・理由で報告します。

**[v0.6.37 CLI](https://github.com/wnzai/unrattle/releases/tag/v0.6.37) · [公式サイト](https://unrattle.online/?lang=ja) ([GitHub Pages ミラー](https://wnzai.github.io/unrattle/?lang=ja)) · [リポジトリ / ZIP 読み込み](docs/repository-import.md) · [Android APK（リリース署名）](android/README.md) · [クイックスタート](#クイックスタート) · [インストール](docs/installation.md) · [対応一覧](docs/support-matrix.md) · [測定結果](#測定結果) · [オフラインデモ](demo/index.html) · [変更履歴](CHANGELOG.md) · [ディスカッション](https://github.com/wnzai/unrattle/discussions)** · [pages.dev ミラー（中国大陸から高速）](https://unrattle.pages.dev/playground/)

## `unrattle <target>` · v0.6.37

`--out` を省略すると同じ階層に新しいディレクトリを作成します（`hello` → `hello-rs`、`foo.rt` → `foo-rs`）。URL の場合は作業ディレクトリ内です。既に存在する場合は `--out` で別の場所を指定してください。変換後に `--check` でコンパイルを確認するか `--run` で実行できます。Cargo が失敗するとプロジェクトを残して 1 を返します。どちらも `--audit` と併用できません。

```sh
unrattle new hello
unrattle hello --run
unrattle hello --check --out hello-checked
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

> **信頼できるコードだけを検査・実行してください。Cargo はオフラインで動作し、サンドボックスはありません。** ローカルファイルはブラウザー内だけで処理します。GitHub からの読み込み時のみ api.github.com + raw.githubusercontent.com に接続します。

- CLI · `curl` · HTTPS · `/tree/<ref>/<dir>`（GitHub API + `raw.githubusercontent.com` で必要ファイルのみ取得・匿名 60 回/時、`GITHUB_TOKEN` で拡張可）· リポジトリルート `github.com/<owner>/<repo>`（`codeload.github.com` ZIP、≤ 256 MiB）· `blob`/`raw` `.rt`（≤ 1 MiB）
- WebAssembly · UTF-8 · ≤ 256 × (`.rt`, `.rs`, `.antt`, `BUILD.bazel`) · ≤ 1 MiB
- `word_frequency` → `Words: 31` · `Sentences: 4` · `Average word length: 3.94`
- [`modules`](tests/fixtures/samples/modules) → ZIP → `cargo run --offline` → `total: 7.14`

## ブラウザーで試す

[オンラインエディター](https://unrattle.online/playground/?lang=ja)は CLI と同じ変換処理を WebAssembly で実行します。Rattle を貼り付けると Rust、`MIGRATION.md`、拒否された行をすぐに確認でき、Cargo プロジェクトを `.zip` で保存できます。コードは送信されません。

左側の Rattle を編集すると右側の Rust、`MIGRATION.md`、`Cargo.toml` が更新され、拒否された行が強調されます。CLI と共通の `unrattle::project::migrate`（`wasm/`）を使用します。3 モードで 14 の例、上流の `first_programs` 6 件、拒否例 5 件を試せます。URL のフラグメントでコードを共有できます。8 言語に対応し、ブラウザーの言語と OS の配色に従います。`?lang=ja` またはメニューで選ぶと設定を記憶します。

**Apple M5 · Chrome (headless) · WebAssembly**

- macOS arm64（Rust 1.88、Binaryen 134） · `unrattle_wasm_bg.wasm` · 801,282 B → **312 KB** (312,280 B, gzip -9, 1 KB = 1,000 B) + 2,776 B JS
- `rattle/library/std` · 76,975 LOC · 1.61 s · **21.0 ms / 1,000 LOC** (CLI 30.2 ms)
- 3 モードすべてで報告書、`Cargo.toml`、ソースが CLI とバイト単位で一致。CI の全テストデータで 213/213 回、上流の 690 クレートで 2,070/2,070 回。

### 再現手順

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

## なぜ UnRattle なのか？

公式 [`anthropics/rattle`](https://github.com/anthropics/rattle) は `x86_64-linux` と Bazel 向けで、PR #1704 のようなマルチプラットフォーム移植でも OS 実行層の未証明境界が明記されています。対象内の `#![dialect(Rust)]` コードに対し、UnRattle は標準 Rust Cargo プロジェクトへのローカル変換口を提供します（構文チェックのみ、`cargo` でビルド検証が必要、証明は非継承）：

| 比較項目 | Rattle / Bazel のまま | 手作業で書き換え | **UnRattle（WASM + CLI + Android）** |
| --- | --- | --- | --- |
| **対応プラットフォーム** | 公式は `x86_64-linux` のみ（コミュニティ移植は未証明部あり） | 任意の Rust ターゲット | **macOS / Linux / Windows / ARM64 でビルド可能な標準 Cargo 出力** |
| **導入が必要なもの** | Bazel + Rattle リポジトリ + C++/Rust ツールチェーン | エディター + 手動移植 | **ブラウザーは導入不要（WASM）** · または **単一オフライン CLI** |
| **ダウンロード容量** | Bazel 本体 + Rattle 全ソース + ビルドキャッシュ | 対象外 | **312 KB** gzip WASM · **871 KB** macOS CLI · **996 KB** Linux CLI · **547 KB** APK |
| **変換速度** | 環境構築 + Bazel コールドビルド（数分） | 手作業で数時間〜数日 | **3.92 s** で **690 crate（76,595 行）** · WASM **21.0 ms / 1,000 行** |
| **公式 `first_programs`** | Rattle 専用ツールチェーン | 手動で回帰テスト | **26/26 (100%)** 実行可能な標準 Rust へ直接変換・**バイト単位で一致** |
| **上流実行可能コーパス** | Rattle 専用ツールチェーン | 見落としリスク | **84/97** バイト一致 · ビルド失敗 **0** · 出力不一致 **0** |
| **証明と `unsafe` の扱い** | Rattle 内で検証 | 黙って欠落しやすい | **`file:line` で正確に特定** — strict モードは何も書き出さない |
| **プライバシー・オフライン** | ローカルツールチェーン | ローカル | **送信 0 B** · 100% ローカル WASM・オフライン CLI・オフライン APK |
| **ロックインと可搬性** | `.rt` + `BUILD.bazel` に固定 | 標準 Cargo 構成 | **標準 `Cargo.toml` + `src/*.rs` ZIP を即出力** — どこでも実行 |

<sub>すべての数値は実測・再現可能：上流ベンチマークは（<code>anthropics/rattle@3237c14</code>）にて <code>sh scripts/measure-upstream.sh</code> で計測、配布サイズは <code>gh release view v0.6.37</code>、WASM gzip サイズは <code>sh scripts/build-wasm.sh</code> で確認できます。</sub>

<a id="quick-start"></a>

## クイックスタート

生成したプロジェクトのビルドには `cargo` と Rust 1.88 以降が必要です。 [rustup](https://rustup.rs)

**1. インストール**

変換ツールは単体で動作する実行ファイルです。Linux x86_64 と Apple Silicon 搭載 Mac では次のスクリプトが SHA-256 を検証し、`~/.local/bin` にインストールします。

```sh
curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.37/scripts/install.sh | sh -s -- v0.6.37
export PATH="$HOME/.local/bin:$PATH"
unrattle --version
```

Windows の手順と SHA-256 の検証方法は[導入ガイド](docs/installation.md)をご覧ください。

**2. `unrattle new`**

サンプルを作成するか、`src/main.rt` または `src/lib.rt` のあるクレートを使います。 v0.6.37 には `unrattle new` と移行処理の修正が含まれています。 [ソースからビルド](docs/installation.md#install-from-source)

```sh
unrattle new hello
```

**3. `unrattle convert`**

```sh
unrattle convert hello --out hello-rs
cd hello-rs && cargo run
```

変換に失敗すると何も書き込まず、問題ごとに `file:line: reason [rejected]` を表示します。終了コードは成功時 0、変換拒否時 1、使い方や入出力のエラー時 2 です。`--out` には入力の外にある新規または空のディレクトリを指定します。既存ファイルは上書きしません。

## 3 つのモード

| コマンド | 結果 |
| --- | --- |
| `unrattle convert <file-or-dir> --out <dir>` (strict, 既定) | 全入力が変換可能な場合のみ Cargo プロジェクトと `MIGRATION.md` を書き込みます。問題があれば標準エラーに報告し、何も書かずに非ゼロで終了します。 |
| `unrattle convert <file-or-dir> --out <dir> --checked` | 厳密モードに加え、対応する符号なし整数の等値契約を実行時アサーションに変換します。実際の呼び出しだけが対象で、リリースビルドでも有効です。 |
| `unrattle convert <file-or-dir> --out <dir> --audit` | 厳密モードの基準で問題を含む `MIGRATION.md` のみを生成し、監査完了時に `0` を返します。 |
| `unrattle new <dir>` | サンプルを作成するか、`src/main.rt` または `src/lib.rt` のあるクレートを使います。 |
| `unrattle --help`, `unrattle --version` | 使い方とバージョン |

検査対象は通常の非メソッド関数だけです。単純な符号なし整数引数の `requires { x ≡ 7 }` と、符号なし整数を返し、本体が整数リテラルか識別子 1 個の `ensures { result ≡ 7 }` に対応します。定数は対応する型の範囲内に収め、`≡` の両側に空白を入れます。他の契約は変換を妨げます。

## 入力と出力

Rust 方言の一部に対応します。各 `.rt` に `#![dialect(Rust)]` の宣言が必要です。 (`.rt` / `.rs`)

ルートまたは `src/` に `main.rt`、`lib.rt`、`main.rs`、`lib.rs` のいずれかを置きます。どちらかの直下にソースが 1 つだけなら任意の名前も使えます。トップレベルに `main` があれば実行ファイル、それ以外はライブラリになります。Cargo ターゲットはプロジェクト相対、モジュールはソース相対のパスを維持し、`.rt` を `.rs` に変更します。ディレクトリ名が無効な場合のパッケージ名は `migrated-rattle` です。

単一ファイルは独立したターゲットのため `mod name;` を含められません。クレート全体を指定し、対応する `name.rt`、`name.rs` または `name/mod.*` を用意してください。ソースへのシンボリックリンクをたどります。ディレクトリ全体で AnTT ファイルを探しますが、単一ファイル指定ではそのファイルだけを調べます。

`name/src/lib.rs` などの入れ子のライブラリは依存関係に変換されず、`name::item` の参照は拒否されます。入力に隣接する `BUILD.bazel` で以下の設定があると意味が変わるため変換を拒否します。

`crate_edition` · `crate_features` · `crate_env` · `debug_assertions`

出力には次のファイルが含まれます。開発用とリリース用の両方でオーバーフローを検査し、パニック時は中止します。

`Cargo.toml` · `src/…` · `MIGRATION.md`

```toml
[profile.dev]
overflow-checks = true
panic = "abort"

[profile.release]
overflow-checks = true
panic = "abort"
```

報告書には保持した属性、変換した方言マーカーとアサーション、拒否した構文を入力相対パス、行、理由とともに記録します。厳密モードの例です。 · `tests/fixtures/contracts.rt`

```text
contracts.rt:1: #![dialect(Rust)] removed; edition is set in Cargo.toml. [lowered]
contracts.rt:4: requires clause needs migration because strict conversion cannot preserve formal contracts: "x ≡ 7" [rejected]
```

## 手作業が必要な箇所

- 証明は引き継がれません。 生成した Rust に Rattle の形式的保証はありません。検査モードが実行時に検査するのは特定の契約形式だけで、実際に呼び出された場合に限ります。
- AnTT ファイルと複雑な証明は手動で移行してください。 ファイル、行、理由のみを報告します。
- ゴースト構文、`#[total]` などの検証属性、unsafe コード、`main` の数値終了ステータスも報告のみです。
- 出力は構文のみ検査します。対象環境でビルドとテストを行い、依存関係、マクロ、モジュール解決、標準ライブラリの違いを確認してください。

## オフラインテスト

Rust 1.88 以降が必要です。依存関係を同梱しているためオフラインでビルドできます。 依存関係は `vendor/` に同梱し、`.cargo/config.toml` で crates.io を置き換えます。`tests/cli.rs` の統合テスト 18 件はオフラインで生成物をビルド、実行します。未変更の上流 26 件と分野別の例 14 件で標準出力を `expected.txt` とバイト単位で比較し、拒否例 10 件で行、理由、出力なしを確認します。ヘルプ、バージョン、誤用、終了コード、`new`、上書き防止も対象です。

```sh
cargo fmt --check
cargo test --offline --locked -- --nocapture
```

[CI](.github/workflows/ci.yml) · [26/26 first_programs](tests/fixtures/official/README.md) · [12 · UnRattle の例](tests/fixtures/samples) · [10 · 拒否される例](tests/fixtures/rejected) · [対応一覧](docs/support-matrix.md)

<a id="upstream-measurements"></a>

## 測定結果

Apple M5 · release · [anthropics/rattle](https://github.com/anthropics/rattle) · `3237c1496bb7566637d2bacf51c67d8c984d4e56`

`rattle/tests` + `rattle/examples` · `src/main.*` / `src/lib.*`

| 対象コーパス | 結果 |
| --- | --- |
| 公式入門プログラム（`tests/first_programs`、26 本） | **26/26 (100%)** が実行可能な標準 Rust に直接変換され、上流 `expected.txt` とバイト単位で一致（**0** ビルド失敗、**0** 出力不一致） |
| `expected.txt` と `src/` を持つ実行可能プログラム全体（97 本） | **84/97 (86%)** が変換成功・バイト単位で一致、**0** ビルド失敗、**0** 出力不一致；残り **13 本**は形式的証明・`unsafe`・Rattle 固有の非 Rust 構文を含み、ファイルと行番号を明示して安全にブロック |
| 全クレートディレクトリ（`src/main.*` / `src/lib.*`、690 件） | **201/690 (29%)** が厳密モードを通過；残りの多くは契約や形式的証明を含む通常の Rattle クレート |

残り 13 本のブロック対象はいずれも黙って壊れた Rust を生成せず、正確な位置を報告して停止します（例：`language/futures/many_awaits` は `src/main.rs:41` で事前ブロック、`language/hidden/stores` は `src/main.rs:56` でブロック）。

- CLI · 690 クレート · 76,595 行 · **3.92 s** · 51.2 ms / 1,000 行（プロセス起動込み）
- CLI · `rattle/library/std` · audit · 76,975 行 · 2.33 s · 30.2 ms / 1,000 行

```sh
git clone https://github.com/anthropics/rattle.git /tmp/rattle
cargo build --release --offline --locked
sh scripts/measure-upstream.sh /tmp/rattle target/release/unrattle
```

[インストール](docs/installation.md) · [構成](docs/architecture.md) · [対応一覧](docs/support-matrix.md) · [移行ガイド](docs/migration-guide.md) · [Pages](site/README.md)

## [サイト](https://unrattle.online/?lang=ja) · [オフラインデモ](demo/index.html)

サイトは同一オリジンのリソースだけを読み込みます。オフラインデモはディスクから直接開ける静的ページで、`tests/fixtures/` と実際の出力を使い、変換処理は行いません。プレビュー、Pages への公開、ロゴ、端末動画、共有画像の生成方法は以下を参照してください。

[site/index.html](site/index.html) · [1280×640 · docs/assets/](docs/assets/) · [scripts/brand/](scripts/brand/) · [site/README.md](site/README.md#brand-assets)

## よくある質問（FAQ）

<details>
<summary><strong>コードが外部サーバーへアップロードされることはありますか？</strong></summary>

いいえ。ネイティブ CLI もブラウザ版 Playground も 100% ローカルで動作します。Playground は同一の Rust 変換エンジンを WebAssembly としてブラウザ内で実行します。外部通信が発生するのは、公開 GitHub URL のインポートを明示的に実行した場合（`api.github.com` / `raw.githubusercontent.com`）のみです。

</details>

<details>
<summary><strong>形式的証明・契約（<code>requires</code> / <code>ensures</code>）・<code>unsafe</code> を含む <code>.rt</code> はどう処理されますか？</strong></summary>

UnRattle は証明を黙って削ったり壊れた Rust を出力したりしません。デフォルトの `strict` モードでは、形式的契約・Rattle 検証属性（`#[total]` 等）・`.antt` 証明ファイル・ghost 構文・`unsafe` を検出すると正確な `file:line` を報告して停止し、ファイルは一切書き込みません。全体の確認には `--audit`（`MIGRATION.md` 出力）、対応する符号なし整数等式契約の実行時アサーション化には `--checked` を利用できます。

</details>

<details>
<summary><strong>生成された Rust Cargo プロジェクトはオフライン環境でそのまま実行できますか？</strong></summary>

はい。Bazel や Rattle ランタイムへの依存を含まない標準的な `Cargo.toml`（オーバーフロー検査・panic abort 有効）と `src/*.rs` が出力されます。標準ライブラリ構成のプロジェクトは `cargo run --offline` でそのままビルド・実行できます。

</details>

<details>
<summary><strong>ブラウザ版 Playground（WASM）と CLI の変換結果は一致しますか？</strong></summary>

はい、バイト単位で完全に一致します。両者は同一の Rust コアライブラリからビルドされ、CI 上で `wasm/tests/parity.mjs` により全フィクスチャのバイト一致を継続的に検証しています。

</details>

<details>
<summary><strong>既存のファイルが上書きされる危険はありますか？</strong></summary>

ありません。`--out` には入力ディレクトリ外の新規または空ディレクトリのみを指定でき、`strict` / `checked` モードでブロック項目が見つかった場合は中途半端な出力を一切書かずに非ゼロ終了します。

</details>

## ドキュメント

| ドキュメント | 内容 |
| --- | --- |
| [アーキテクチャ](docs/architecture.md) | 変換パイプライン・クレート構成・設計方針 |
| [対応マトリクス](docs/support-matrix.md) | 対応構文・公式サンプル・意図的な拒否ケース一覧 |
| [移行ガイド](docs/migration-guide.md) | ブロックされた Rattle 構文の標準 Rust への移行手順 |
| [インストールとリリース](docs/installation.md) | オフラインビルド・配布バイナリ・SHA-256 検証 |
| [リポジトリインポート](docs/repository-import.md) | ローカルフォルダ・ZIP・公開 GitHub リポジトリの読み込み |
| [公式サイトと Playground](site/README.md) | ローカルプレビュー・GitHub Pages 公開・ブランド資産 |
| [変更履歴](CHANGELOG.md) | バージョン履歴と主な変更点 |
| [セキュリティポリシー](SECURITY.md) | オフライン保証と脆弱性報告手順 |

## コントリビューション & コミュニティ

PR は大歓迎です。上流 Rattle 構文サンプルの追加、変換回帰テスト、不具合修正、多言語翻訳などぜひご参加ください。ガイドラインは [CONTRIBUTING.md](CONTRIBUTING.md) にまとめています。

PR を開く前にローカルで次の検証を実行してください：

```sh
cargo fmt --check && cargo test --locked
```

- 質問・議論：[GitHub Discussions](https://github.com/wnzai/unrattle/discussions)
- バグ報告・機能要望：[GitHub Issues](https://github.com/wnzai/unrattle/issues)

## 関連プロジェクトと謝辞

### `@wnzai` のその他のプロジェクト

- **[Magpie-Rust](https://github.com/wnzai/magpie-rust)** — Claude Code / Codex / OpenCode 向けの超軽量ピュア Rust ローカルゲートウェイ（双方向プロトコルブリッジ＋予算ループ防止＋スマホからのワンタップ緊急停止）。
- **[Curtain](https://github.com/wnzai/curtain)** — コンピュータ操作エージェントが Mac の画面上で見ている内容を可視化・マスクするローカル監査＆保護レイヤー（Skydive / Claude Computer Use 対応）。
- **[Parachute](https://github.com/wnzai/parachute)** — AI 送信前にプライバシーテキストやスクリーンショットをローカルで自動マスクし、Web ページの隠しプロンプトインジェクションを検出。
- **[PortaPlug](https://github.com/wnzai/portaplug)** — OpenAI / Codex プラグインを Claude Code・Cursor・OpenCode へシームレスに変換して実行。

### 謝辞（Upstream Acknowledgments）

- **[`anthropics/rattle`](https://github.com/anthropics/rattle)** — バイト単位検証および上流ベンチマークに使用した Rattle 言語・コンパイラ・Apache-2.0 公式サンプル（`tests/first_programs`）。
- **Rust & WebAssembly エコシステム** — 同一の純 Rust クレートからオフライン CLI とローカル WASM を構築する `rustc`・`cargo`・`wasm-bindgen`。

コミュニティ · [LINUX DO](https://linux.do/)

[他のツール ↗](https://github.com/wnzai) · [PixelPatch](https://github.com/wnzai/pixelpatch) · [Kerf3D](https://github.com/wnzai/kerf3d)

## ⭐ Star History

<a href="https://www.star-history.com/?repos=wnzai%2Funrattle&type=date&legend=top-left">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&theme=dark&legend=top-left" />
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&legend=top-left" />
    <img alt="Star History Chart for wnzai/unrattle" src="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&legend=top-left" />
  </picture>
</a>

## ライセンス

UnRattle は MIT ライセンス。上流のテストデータは Apache-2.0 を維持します。 [MIT](LICENSE) · [Apache-2.0](tests/fixtures/official/)

---

<sub>独立したオープンソースプロジェクトであり、Anthropic とは提携・承認の関係にありません。</sub>
