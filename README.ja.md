<div align="center">

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · **日本語** · [한국어](README.ko.md) · [Español](README.es.md) · [Deutsch](README.de.md) · [Français](README.fr.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-dark.svg" />
  <img src="docs/assets/logo.svg" alt="UnRattle" width="320" />
</picture>

### コマンド 1 つで Rattle を実行可能な Rust 2024 Cargo プロジェクトに変換。

ブラウザーでファイルやフォルダーをドロップするか、GitHub の公開 .rt リンクを読み込んでプレビューし、ZIP を保存できます。

ローカル変換は通信不要 · `MIGRATION.md` · `#![dialect(Rust)]`

**`unrattle new hello && unrattle hello --run`**

[![CI](https://github.com/wunianze666-netizen/unrattle/actions/workflows/ci.yml/badge.svg)](https://github.com/wunianze666-netizen/unrattle/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/wunianze666-netizen/unrattle?label=Release&color=b4470f)](https://github.com/wunianze666-netizen/unrattle/releases/latest)
[![License](https://img.shields.io/github/license/wunianze666-netizen/unrattle?label=License&color=4a505b)](LICENSE)
[![Rust](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fwunianze666-netizen%2Funrattle%2Fmain%2FCargo.toml&query=%24.package%5B%27rust-version%27%5D&label=Rust&suffix=%2B&color=b4470f)](Cargo.toml)

**[▶ ブラウザーで試す](https://wunianze666-netizen.github.io/unrattle/playground/?lang=ja) · [クイックスタート](#quick-start) · [インストール](docs/installation.md) · [サイト](https://wunianze666-netizen.github.io/unrattle/?lang=ja) · [対応一覧](docs/support-matrix.md) · [測定結果](#upstream-measurements) · [オフラインデモ](demo/index.html)**

[変更履歴](CHANGELOG.md) · [貢献ガイド](CONTRIBUTING.md) · [セキュリティ](SECURITY.md)

</div>

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/hero-dark.svg" />
  <img src="docs/assets/hero.svg" alt="word_frequency · 上流の 76/97 本で出力が一致 · 1,000 行あたり 10.7 ms" width="1200" />
</picture>
</div>

<p align="center">
  <a href="https://wunianze666-netizen.github.io/unrattle/playground/?lang=ja"><b>▶ ブラウザーで試す</b></a>
  <br />
  <sub>WebAssembly がブラウザー内で動作します。コードは外部に送信されません。</sub>
</p>

<p align="center">
  <a href="https://wunianze666-netizen.github.io/unrattle/playground/?lang=ja">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-dark.png" />
      <img src="docs/assets/playground.png" alt="ブラウザーで試す · Rattle ソース → Rust · MIGRATION.md" width="900" />
    </picture>
  </a>
</p>

<p align="center">
  <img src="docs/assets/terminal.gif" alt="端末の実行例 · unrattle new → convert → cargo run · linear_drop.rt:3" width="860" />
  <br />
  <sub>端末の実行例 · <a href="https://github.com/asciinema/agg">agg</a> · <a href="scripts/brand/gif.sh">scripts/brand/gif.sh</a> · new → convert → cargo run = expected.txt · strict → linear_drop.rt:3</sub>
</p>

> 証明は引き継がれません。 生成した Rust に Rattle の形式的保証はありません。検査モードが実行時に検査するのは特定の契約形式だけで、実際に呼び出された場合に限ります。 AnTT ファイルと複雑な証明は手動で移行してください。 ファイル、行、理由のみを報告します。

## `unrattle <target>` · v0.3.0

`--out` を省略すると同じ階層に新しいディレクトリを作成します（`hello` → `hello-rs`、`foo.rt` → `foo-rs`）。URL の場合は作業ディレクトリ内です。既に存在する場合は `--out` で別の場所を指定してください。変換後に `--check` でコンパイルを確認するか `--run` で実行できます。Cargo が失敗するとプロジェクトを残して 1 を返します。どちらも `--audit` と併用できません。

```sh
unrattle new hello
unrattle hello --run
unrattle hello --check --out hello-checked
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

> **信頼できるコードだけを検査・実行してください。Cargo はオフラインで動作し、サンドボックスはありません。** ローカルファイルはブラウザー内だけで処理します。GitHub からの読み込み時のみ raw.githubusercontent.com に接続します。

- CLI · `curl` · HTTPS · `github.com/…/blob/…/*.rt` / `raw.githubusercontent.com/…/*.rt` · 1 MiB · 15 s
- WebAssembly · UTF-8 · ≤ 256 × (`.rt`, `.rs`, `.antt`, `BUILD.bazel`) · ≤ 1 MiB
- `word_frequency` → `Words: 31` · `Sentences: 4` · `Average word length: 3.94`
- [`modules`](tests/fixtures/samples/modules) → ZIP → `cargo run --offline` → `total: 7.14`

## ブラウザーで試す

[オンラインエディター](https://wunianze666-netizen.github.io/unrattle/playground/?lang=ja)は CLI と同じ変換処理を WebAssembly で実行します。Rattle を貼り付けると Rust、`MIGRATION.md`、拒否された行をすぐに確認でき、Cargo プロジェクトを `.zip` で保存できます。コードは送信されません。

左側の Rattle を編集すると右側の Rust、`MIGRATION.md`、`Cargo.toml` が更新され、拒否された行が強調されます。CLI と共通の `unrattle::project::migrate`（`wasm/`）を使用します。3 モードで 12 の例、上流の `first_programs` 6 件、拒否例 4 件を試せます。URL のフラグメントでコードを共有できます。8 言語に対応し、ブラウザーの言語と OS の配色に従います。`?lang=ja` またはメニューで選ぶと設定を記憶します。

**2026-12-22 · Apple M5 · Chrome (headless) · WebAssembly**

- Linux / Pages v0.2.0 · `unrattle_wasm_bg.wasm` · 830,131 B · **266 KB (265,802 B, gzip -9)** · 273 KB (272,852 B, GitHub Pages, gzip) + 2.8 KB (JS, gzip)
- macOS v0.3.0 · 830,131 B → 266 KB (265,859 B, gzip -9)
- `rattle/library/std` · 76,975 LOC · 1.61 s · **21.0 ms / 1,000 LOC** (CLI 10.7 ms)
- 3 モードすべてで報告書、`Cargo.toml`、ソースが CLI とバイト単位で一致。CI の全テストデータで 177/177 回、上流の 690 クレートで 2,070/2,070 回。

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

<a id="quick-start"></a>

## クイックスタート

生成したプロジェクトのビルドには `cargo` と Rust 1.88 以降が必要です。 [rustup](https://rustup.rs)

**1. インストール**

変換ツールは単体で動作する実行ファイルです。Linux x86_64 と Apple Silicon 搭載 Mac では次のスクリプトが SHA-256 を検証し、`~/.local/bin` にインストールします。

```sh
curl -fsSL https://raw.githubusercontent.com/wunianze666-netizen/unrattle/main/scripts/install.sh | sh
export PATH="$HOME/.local/bin:$PATH"
unrattle --version
```

Windows の手順と SHA-256 の検証方法は[導入ガイド](docs/installation.md)をご覧ください。

**2. `unrattle new`**

サンプルを作成するか、`src/main.rt` または `src/lib.rt` のあるクレートを使います。 v0.3.0 には `unrattle new` と移行処理の修正が含まれています。 [ソースからビルド](docs/installation.md#install-from-source)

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
contracts.rt:1: #![dialect(Rust)] expressed by the Cargo Rust 2024 edition and replaced with a source comment. [lowered]
contracts.rt:4: requires requires migration because strict conversion cannot preserve formal contracts: "x ≡ 7" [rejected]
```

## 手作業が必要な箇所

- 証明は引き継がれません。 生成した Rust に Rattle の形式的保証はありません。検査モードが実行時に検査するのは特定の契約形式だけで、実際に呼び出された場合に限ります。
- AnTT ファイルと複雑な証明は手動で移行してください。 ファイル、行、理由のみを報告します。
- ゴースト構文、`#[total]` などの検証属性、unsafe コード、`main` の数値終了ステータスも報告のみです。
- 出力は構文のみ検査します。対象環境でビルドとテストを行い、依存関係、マクロ、モジュール解決、標準ライブラリの違いを確認してください。

## オフラインテスト

Rust 1.88 以降が必要です。依存関係を同梱しているためオフラインでビルドできます。 依存関係は `vendor/` に同梱し、`.cargo/config.toml` で crates.io を置き換えます。`tests/cli.rs` の統合テスト 15 件はオフラインで生成物をビルド、実行します。未変更の上流 26 件と分野別の例 12 件で標準出力を `expected.txt` とバイト単位で比較し、拒否例 10 件で行、理由、出力なしを確認します。ヘルプ、バージョン、誤用、終了コード、`new`、上書き防止も対象です。

```sh
cargo fmt --check
cargo test --offline --locked -- --nocapture
```

[CI](.github/workflows/ci.yml) · [26/26 first_programs](tests/fixtures/official/README.md) · [12 · UnRattle の例](tests/fixtures/samples) · [10 · 拒否される例](tests/fixtures/rejected) · [対応一覧](docs/support-matrix.md)

<a id="upstream-measurements"></a>

## 測定結果

2026-12-22 · Apple M5 · release · [anthropics/rattle](https://github.com/anthropics/rattle) · `3237c1496bb7566637d2bacf51c67d8c984d4e56`

`rattle/tests` + `rattle/examples` · `src/main.*` / `src/lib.*`

`expected.txt` と `src/` を持つ 97 本中 76 本（78%）で出力が一致し、19 本は報告付きで拒否、2 本はビルド失敗、不一致は 0 本でした。エントリを持つ 690 クレート中 166 件（24%）が厳密モードを通過しました。残りの多くは契約や証明を含む通常の Rattle です。

| Rattle | 結果 |
| --- | --- |
| `expected.txt` | 上流の 76/97 本で出力が一致 |
| `tests/first_programs` | 26/26 |
| strict | 166/690 |
| 変換後にビルド失敗（Rust の `Send` と dyn の規則） | `language/futures/many_awaits`, `language/hidden/stores` |

前者の Future は Rattle でのみ `Send` です。後者では `dyn` として使うトレイトに `async fn` があります。構文検査では検出できません。全体の測定にはクレートごとのプロセス起動時間も含みます。

- CLI · 690 crates · 76,595 LOC · 2.97 s · 38.8 ms / 1,000 LOC
- CLI · `rattle/library/std` · audit · 76,975 LOC · 0.82 s · 10.7 ms / 1,000 LOC

```sh
git clone https://github.com/anthropics/rattle.git /tmp/rattle
cargo build --release --offline --locked
sh scripts/measure-upstream.sh /tmp/rattle target/release/unrattle
```

[インストール](docs/installation.md) · [構成](docs/architecture.md) · [対応一覧](docs/support-matrix.md) · [移行ガイド](docs/migration-guide.md) · [Pages](site/README.md)

## [サイト](https://wunianze666-netizen.github.io/unrattle/?lang=ja) · [オフラインデモ](demo/index.html)

サイトは同一オリジンのリソースだけを読み込みます。オフラインデモはディスクから直接開ける静的ページで、`tests/fixtures/` と実際の出力を使い、変換処理は行いません。プレビュー、Pages への公開、ロゴ、端末動画、共有画像の生成方法は以下を参照してください。

[site/index.html](site/index.html) · [1280×640 · docs/assets/](docs/assets/) · [scripts/brand/](scripts/brand/) · [site/README.md](site/README.md#brand-assets)

## ライセンス

UnRattle は MIT ライセンス。上流のテストデータは Apache-2.0 を維持します。 [MIT](LICENSE) · [Apache-2.0](tests/fixtures/official/)
