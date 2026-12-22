<div align="center">

<img src="docs/assets/logo-mark.svg" width="64" height="64" alt="UnRattle" />

# UnRattle

將 Anthropic 的 Rattle 語言（`.rt`，[`anthropics/rattle`](https://github.com/anthropics/rattle)，`#![dialect(Rust)]`）轉換為可執行的標準 Rust Cargo 專案，並按檔案與行號標註已識別的阻礙項。

### **[▶ 在瀏覽器直接執行 `word_frequency` 範例 (WASM)](https://unrattle.online/playground/?lang=zh-TW&example=word_frequency)** · **[🌐 官方網站](https://unrattle.online/?lang=zh-TW)**

**26/26 (100%)** 官方入門專案（[`anthropics/rattle`](https://github.com/anthropics/rattle) `tests/first_programs`）直接轉為可執行標準 Rust 且輸出逐位元組一致 · **0** 編譯失敗 · **0** 輸出錯誤 · **3.92 s** 掃描轉換 690 個 crate（76,595 行）（[詳情](#上游實測)）· **證明不隨遷移保留。**

[![Release](https://img.shields.io/badge/release-v0.6.0-blue?style=flat-square)](https://github.com/wnzai/unrattle/releases/tag/v0.6.0)
[![GitHub Stars](https://img.shields.io/github/stars/wnzai/unrattle?style=flat-square)](https://github.com/wnzai/unrattle/stargazers)
[![CI](https://img.shields.io/github/actions/workflow/status/wnzai/unrattle/ci.yml?label=CI&style=flat-square)](https://github.com/wnzai/unrattle/actions/workflows/ci.yml)
[![WASM](https://img.shields.io/badge/WASM-315_KB_gzip-7356c5?style=flat-square)](wasm)
[![License](https://img.shields.io/badge/license-MIT-287d68?style=flat-square)](LICENSE)

[English](README.md) · [简体中文](README.zh-CN.md) · **繁體中文** · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Deutsch](README.de.md) · [Français](README.fr.md)

<a href="https://unrattle.online/playground/?lang=zh-TW&example=word_frequency">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-wordfreq-dark.png" />
    <img src="docs/assets/playground-wordfreq-light.png" width="1000" alt="線上 UnRattle WebAssembly Playground 將上游 anthropics/rattle 的 word_frequency (.rt) 轉換為標準 Rust 並下載 Cargo ZIP" />
  </picture>
</a>
<br />
<sub>線上已部署 v0.6.0 Playground 實拍（瀏覽器本機 WebAssembly，不上傳原始碼）：將上游 <code>word_frequency/src/main.rt</code> 轉為標準 Rust 並可一鍵下載 Cargo ZIP。點擊直接進入該範例。</sub>

</div>

## 為什麼選擇 UnRattle

Anthropic 的 Rattle 正迅速走紅，但現有 Rattle 專案強綁定 Bazel 與 `.rt` 方言，難以直接融入常規 Rust / Cargo 開發與發佈流程。UnRattle 提供一條透明、零鎖定的標準 Rust 遷移出口：

- **免安裝瀏覽器 WASM 試玩（0 上傳）：** 開啟網頁即可貼上 `.rt` 原始碼、拖入資料夾 / ZIP 或匯入公開 GitHub 連結，100% 瀏覽器本機執行，一鍵匯出可執行的 Cargo ZIP。
- **離線單一執行檔 CLI：** 無需安裝 Rattle 編譯器或 Bazel，本機離線即可轉換單檔、多模組 crate 或 GitHub 連結，並支援 `--check` / `--run` 即時驗證。
- **零鎖定、絕不靜默轉壞：** 直接產出標準 Rust Cargo 專案（`Cargo.toml`、`src/*.rs`、`MIGRATION.md`）；凡 Rust 無法保留的證明、屬性或非 Rust 語意，一律按 `檔案:行號` 精準攔截並提供遷移說明。

### 橫向對比

| 能力維度 | 留在 Rattle / Bazel | 人工逐行重寫 | UnRattle（瀏覽器 WASM + CLI + Android） |
| --- | --- | --- | --- |
| 免安裝瀏覽器試玩 | 需建置 Bazel + Rattle 環境 | 無 | 開啟網頁即轉（本機 WASM，0 上傳） |
| 轉換速度 | 不適用 | 人工改寫數小時至數天 | **3.92 s** 掃描轉換 690 個 crate（76,595 行） |
| 逐位元組實測驗證 | 僅限 Rattle 工具鏈 | 需人工撰寫測試 | **26/26 (100%)** 官方 `first_programs` · **0** 編譯/輸出錯誤 |
| 按行阻礙報告 | 無 | 人工排查易遺漏 | 精確到 `檔案:行號`，嚴格模式遇阻不寫出半成品 |
| 隱私與離線執行 | 本機工具鏈 | 本機 | 100% 本機 WASM、離線單一執行檔 CLI、離線 Android APK |
| 零鎖定一鍵匯出 | 強綁 `.rt` + Bazel | 標準 Cargo 專案 | 一鍵匯出標準 Rust Cargo 專案 / `.zip` |

### 工作流程

```mermaid
flowchart LR
    A[".rt / GitHub 儲存庫 / ZIP"] --> B["UnRattle (WASM 或 CLI)"]
    B --> C{"嚴格校驗"}
    C -->|"通過"| D["標準 Rust Cargo 專案"]
    C -->|"攔截"| E["精確行號遷移報告 MIGRATION.md (不寫出檔案)"]
```

## 可重現實例：`word_frequency`（`.rt` → Cargo ZIP）與行號阻礙定位

1. **瀏覽器直接試用（免安裝）：** 開啟 [Playground `word_frequency` 範例](https://unrattle.online/playground/?lang=zh-TW&example=word_frequency)，檢視產生的 Rust、`MIGRATION.md` 與 `Cargo.toml`，點擊 **下載 Cargo ZIP** 解壓後執行 `cargo run --offline`。
2. **或用 CLI 直接執行上游檔案**（[`anthropics/rattle`](https://github.com/anthropics/rattle) `@3237c14`）：

```sh
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

實測輸出（與上游 [`expected.txt`](tests/fixtures/official/first_programs/word_frequency/expected.txt) 逐位元組一致）：

```text
Words: 31
Sentences: 4
Average word length: 3.94
Longest word: lighthouse
```

3. **遇到已識別的證明或驗證屬性時，UnRattle 會中止並標註阻礙行號**（嚴格模式不寫入檔案，並在 `MIGRATION.md` 列出已識別的阻礙項）：

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-blocker-dark.png" />
    <img src="docs/assets/playground-blocker-light.png" width="960" alt="線上 UnRattle Playground 高亮標出 contract.rt 第 3 行 (#[total]) 與第 5 行 (ensures) 阻礙原因" />
  </picture>
  <br />
  <sub>線上 v0.6.0 Playground 執行 <code>rejected/contract</code>（嚴格模式）：高亮定位第 3 行與第 5 行阻礙原因，不寫出不完整產物。</sub>
</div>

```text
contract.rt:3: Unsupported Rattle attribute "#[total]"; Rust cannot enforce its verification obligations. [rejected]
contract.rt:5: ensures requires migration because strict conversion cannot preserve formal contracts: "result ≡ specs.larger x y" [rejected]
```

> **證明不隨遷移保留。** 產生的 Rust 不帶有 Rattle 的任何形式化保證。AnTT 檔案、ghost 語法、驗證屬性與複雜證明必須人工遷移；UnRattle 按檔案、行號與原因標註已識別的阻礙項，不做翻譯也不會靜默丟棄。

**[v0.6.0 CLI](https://github.com/wnzai/unrattle/releases/tag/v0.6.0) · [官方網站](https://unrattle.online/?lang=zh-TW) ([GitHub Pages 備用鏡像](https://wnzai.github.io/unrattle/?lang=zh-TW)) · [儲存庫 / ZIP 匯入](docs/repository-import.md) · [Android APK（正式簽章）](android/README.md) · [快速開始](#快速開始) · [安裝](docs/installation.md) · [支援矩陣](docs/support-matrix.md) · [上游實測](#上游實測) · [離線示範](demo/index.html) · [更新紀錄](CHANGELOG.md) · [討論區](https://github.com/wnzai/unrattle/discussions)**

### 一句話讓 AI 助手完成安裝（Claude Code · Codex）

> 從官方 [GitHub](https://github.com/wnzai/unrattle/releases/tag/v0.6.0) Release 安裝 UnRattle 並驗證校驗碼，以嚴格模式將目前的 Rattle 目錄轉換到同層新建的 Cargo 專案，不執行程式，最後摘要說明 MIGRATION.md。

## `unrattle <target>` · v0.6.0

省略 `--out` 會建立同層資料夾（`hello` → `hello-rs`，`foo.rt` → `foo-rs`），網址輸入則寫入目前目錄下。若目標已存在，請用 `--out` 另選目錄。轉換後可用 `--check` 檢查編譯，或用 `--run` 直接執行。Cargo 失敗時回傳 1 並保留專案。兩者皆不能與 `--audit` 併用。

```sh
unrattle new hello
unrattle hello --run
unrattle hello --check --out hello-checked
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

> **只檢查或執行可信的程式碼。Cargo 離線執行，沒有沙箱隔離。** 本機檔案只在瀏覽器處理，不會上傳。只有 GitHub 匯入會連線至 api.github.com + raw.githubusercontent.com。

- CLI · `curl` · HTTPS · `github.com/…/blob/…/*.rt` / `raw.githubusercontent.com/…/*.rt` · 1 MiB · 15 s
- WebAssembly · UTF-8 · ≤ 256 × (`.rt`, `.rs`, `.antt`, `BUILD.bazel`) · ≤ 1 MiB
- `word_frequency` → `Words: 31` · `Sentences: 4` · `Average word length: 3.94`
- [`modules`](tests/fixtures/samples/modules) → ZIP → `cargo run --offline` → `total: 7.14`

## 線上試用

[https://unrattle.online/playground/](https://unrattle.online/playground/?lang=zh-TW) 在瀏覽器中執行轉換器。它和 CLI 是同一份
`unrattle::project::migrate` 程式碼，編譯為 WebAssembly（`wasm/`），在本機處理原始碼。

- 左側編輯 Rattle 原始碼，右側即時顯示產生的 Rust、`MIGRATION.md` 和 `Cargo.toml`；被拒絕的行會高亮並給出原因。
- 可切換 strict、checked、audit；內建 12 個範例、6 個上游 `first_programs` 和 4 個故意被拒絕的輸入。
- 可把產生的 Cargo 專案下載為 `.zip`，或用 URL hash 分享程式碼。
- 官網和線上試用支援八種語言，預設跟隨瀏覽器。選單選擇或 `?lang=zh-TW` 指定的語言會被記住，亮暗主題跟隨系統。

2026-12-22 在 Apple M5、無介面 Chrome 下對線上部署版本實測：

| | |
| --- | --- |
| WebAssembly 體積 | macOS arm64 · v0.4.0 · `unrattle_wasm_bg.wasm` · 848,571 B → **270 KB** (270,495 B, gzip -9) + 2,776 B JS |
| 瀏覽器內速度 | `rattle/library/std`，76,975 行：1.61 秒，**每千行 21.0 ms**（CLI 為 30.2 ms） |
| wasm 與 CLI 一致性 | 三種模式下報告、`Cargo.toml` 和原始碼逐位元組一致：全部 fixture 共 192/192 次（CI 中檢查），690 個上游 crate 目錄共 2,070/2,070 次 |

復現命令如下。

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

## 範圍與邊界

- **只支援窄子集。** 僅處理 Rattle *Rust 方言*（`#![dialect(Rust)]`）中的
  受限子集。AnTT 檔案、ghost 語法、Rattle 驗證屬性（如 `#[total]`、
  `#[never_panics]`）和複雜證明 只會被報告，需要人工遷移，不會被翻譯。
- **證明不會自動繼承。** Rattle 的形式化證明和驗證保證不會轉移到產生的 Rust
  程式碼中。checked 模式只對一種很窄的契約寫法產生執行時斷言，且只在呼叫實際執行
  時檢查。
- **只做語法檢查。** 產生的程式碼只經過 Rust 語法檢查。Cargo 依賴解析、宏展開、
  模組解析、目標平臺相關行為，以及 Rattle 標準庫差異都需要人工複核。
- **實測數字。** 在上游 Rattle 提交 `3237c14` 上，全部 **26/26 (100%)** 官方
  `tests/first_programs` 直接轉為可執行標準 Rust 且輸出逐位元組一致；在 `rattle/tests`
  與 `rattle/examples` 中帶 `expected.txt` 和 `src/` 的 97 個可執行程式裡，**84 個（86%）**
  成功轉換、建置且輸出逐位元組一致，**0** 編譯失敗，**0** 結果偏差，其餘 **13 個**因包含
  形式化證明、`unsafe` 或 Rattle 專屬非 Rust 語意而被精準按行攔截（含 `many_awaits` 在
  `src/main.rs:41` 提前攔截）。`tests/cli.rs` 的 18 個整合測試涵蓋全部 26 個官方
  `first_programs`、12 個範例 crate 和 10 個必須被拒絕的輸入。詳情見 [上游實測](#上游實測)。

## 上游實測

2026-12-22 在 Apple M5 上以 release 建置測量 [anthropics/rattle](https://github.com/anthropics/rattle) 提交 `3237c1496bb7566637d2bacf51c67d8c984d4e56`：

| 測試語料 | 實測結果 |
| --- | --- |
| 官方入門專案（`tests/first_programs`，26 個） | **26/26 (100%)** 直接轉為可執行標準 Rust 且與上游 `expected.txt` 逐位元組一致（**0** 編譯失敗，**0** 輸出錯誤） |
| 全部帶 `expected.txt` 與 `src/` 的可執行程式（97 個） | **84/97 (86%)** 成功轉換且逐位元組一致、**0** 編譯失敗、**0** 結果偏差；其餘 **13 個**包含形式化證明、`unsafe` 或 Rattle 專屬非 Rust 語意，UnRattle 主動按檔案與行號精準攔截、絕不靜默轉壞 |
| `rattle/tests` 與 `rattle/examples` 全部 crate 目錄（690 個） | **201/690 (29%)** 通過嚴格轉換；其餘多數為包含形式化契約與證明的普通 Rattle crate |

被主動攔截的 13 個可執行程式皆輸出明確的檔案、行號與原因，例如：`language/futures/many_awaits` 在 `src/main.rs:41` 提前攔截（避免 `rustc` 的 `Send` 規則導致編譯失敗），`language/hidden/stores` 在 `src/main.rs:56` 攔截（`dyn Store` + `async fn`）。

速度：CLI 掃描轉換全部 690 個 crate 共 76,595 行耗時 **3.92 秒**（每千行 51.2 ms，含每個 crate 啟動一次程序的時間）；以審計模式處理 `rattle/library/std` 的 76,975 行耗時 2.33 秒（每千行 30.2 ms）。

```sh
git clone https://github.com/anthropics/rattle.git /tmp/rattle
cargo build --release --offline --locked
sh scripts/measure-upstream.sh /tmp/rattle target/release/unrattle
```

## 快速開始

需要 Rust 工具鏈（`cargo`，Rust 1.88+，可用 [rustup](https://rustup.rs) 安裝）來建置產生的專案。

```sh
# 1. 安裝釋出版（Linux x86_64、macOS Apple Silicon），會驗證 SHA-256
curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.0/scripts/install.sh | sh -s -- v0.6.0
export PATH="$HOME/.local/bin:$PATH"
# 2. 產生範例 Rattle crate（也可以用你自己的 crate 目錄）
unrattle new hello
# 3. 轉換並執行
unrattle convert hello --out hello-rs
cd hello-rs && cargo run
```

v0.6.0 包含 `unrattle new` 和移轉修正。

遇到無法翻譯的寫法時，`convert` 不寫任何檔案，按 `檔案:行號: 原因 [rejected]`
逐條報告並以狀態 1 退出；用法或 I/O 錯誤退出碼為 2。`--out` 必須是輸入目錄之外的
新目錄或空目錄，UnRattle 從不覆蓋已有檔案。

## 安裝

需要 Rust 1.88 或更高版本。Cargo 依賴已放在 `vendor/` 中，
`.cargo/config.toml` 會把 crates.io 指向它，因此建置無需聯網。

從原始碼安裝（離線）；發行套件與 SHA-256 驗證見[安裝說明](docs/installation.md)：

```sh
cargo install --locked --offline --path .
```

```sh
cargo build --offline --locked
./target/debug/unrattle --help
# Usage: unrattle convert <file-or-dir> --out <dir> [--checked | --audit]
```

## 執行範例

```sh
./target/debug/unrattle convert input.rt --out migrated              # strict（預設）
./target/debug/unrattle convert input-dir --out checked --checked
./target/debug/unrattle convert input-dir --out audit --audit
```

## 三種模式

| 模式 | 引數 | 輸出 | 退出碼 |
| --- | --- | --- | --- |
| Strict | 預設 | 所有輸入均可轉換時，寫出 Cargo 專案和 `MIGRATION.md` | 有任何阻斷項即非零退出，報告輸出到 stderr，不寫任何專案 |
| Checked | `--checked` | 同 strict，但把受支援的契約降級為執行時斷言 | 仍有阻斷項時非零退出 |
| Audit | `--audit` | 只寫 `MIGRATION.md`，按 strict 規則判定可轉換性 | 審計完成即返回 `0`，即使存在阻斷項 |

**Checked** 支援的寫法：引數為普通無符號整數時的 `requires { x ≡ 7 }`，以及
返回型別為無符號整數、函式體只有一個整數字面量或識別符號時的
`ensures { result ≡ 7 }`。常量必須在引數或返回型別的取值範圍內。`≡` 兩側必須有空格。僅限普通自由函式，斷言在 release
建置中同樣生效。其他契約仍會阻斷轉換。

## 輸入目錄

目錄根部或 `src/` 下應包含 `main.rt`、`lib.rt`、`main.rs` 或 `lib.rs`。
如果這兩個位置之一恰好只有一個頂層原始檔，可以使用自定義入口檔名：含頂層
`main` 的自定義入口產生 binary，否則產生 library。轉換器保留原始碼相對的模組路徑，
並把 `.rt` 副檔名改為 `.rs`。每個 `.rt` 檔案都必須顯式宣告 `#![dialect(Rust)]`。
單個輸入檔案被視為獨立的 Cargo target。

單檔案含 `mod name;` 時會被拒絕，請轉換整個 crate。每個模組都需有對應的 `name.rt`、`name.rs` 或 `name/mod.*`。轉換器會跟隨原始檔符號連結。Cargo 目標採用專案相對路徑，包名取自輸入目錄名，無效時使用 `migrated-rattle`。巢狀庫（如 `name/src/lib.rs`）不會轉為依賴，引用它的 `name::item` 會被拒絕。輸入旁的 `BUILD.bazel` 如果設定了 `crate_edition`、`crate_features`、`crate_env` 或 `debug_assertions`，也會因影響程式語義被拒絕。

## Cargo 輸出

輸出路徑必須不存在或為空目錄。轉換後的專案包含 `Cargo.toml`、`src/…` 和
`MIGRATION.md`。產生的 `Cargo.toml` 在 dev 和 release profile 中都開啟溢位檢查，
panic 時 abort：

```toml
[profile.dev]
overflow-checks = true
panic = "abort"

[profile.release]
overflow-checks = true
panic = "abort"
```

## 遷移報告

`MIGRATION.md` 記錄保留的屬性、被降級的 方言標記和斷言，以及被拒絕的結構，
每條都帶輸入相對路徑、行號和原因。以下是 `tests/fixtures/contracts.rt` 在 strict
模式下的報告片段：

```text
contracts.rt:1: #![dialect(Rust)] expressed by the Cargo Rust 2024 edition and replaced with a source comment. [lowered]
contracts.rt:4: requires requires migration because strict conversion cannot preserve formal contracts: "x ≡ 7" [rejected]
```

對目錄輸入，轉換器會在整個目錄樹中查詢 AnTT 附屬檔案；單檔案輸入只檢查該檔案。

## 限制

- 不支援、需人工遷移：AnTT 檔案、ghost 語法、Rattle 驗證屬性、複雜證明、
  unsafe 程式碼、Rattle 的數字型 `main` 退出碼。
- 不繼承形式化證明，執行時斷言只覆蓋上面列出的契約子集。
- 產生專案只經過語法檢查，依賴、宏、模組解析和標準庫差異需人工複核。

## 離線測試與 CI

```sh
cargo fmt --check
cargo test --offline --locked -- --nocapture
```

整合測試會離線建置並執行產生的專案。
[.github/workflows/ci.yml](.github/workflows/ci.yml) 執行同樣的兩條命令。

[安裝與釋出說明](docs/installation.md) · [架構](docs/architecture.md) ·
[支援矩陣](docs/support-matrix.md) · [遷移指南](docs/migration-guide.md) ·
[官網與 Pages 部署](site/README.md)

## 官網與示範

[site/index.html](site/index.html) 是官網頁面，釋出在
<https://unrattle.online/>。樣式、指令碼和圖片均從同源載入，
不向第三方發出請求。本地預覽、Pages workflow 和品牌資產說明見 [site/README.md](site/README.md)。

[demo/index.html](demo/index.html) 是單個靜態頁面，不發出任何外部請求，可直接從
磁碟開啟。頁面中的程式碼和報告都是快照，輸入取自 `tests/fixtures/`，輸出來自對這些
檔案執行 `unrattle convert` 的結果。

logo、主視覺、終端錄製和 1280×640 社交預覽圖都在 [docs/assets/](docs/assets/)，
產生指令碼在 [scripts/brand/](scripts/brand/)，檔案清單見
[site/README.md](site/README.md#brand-assets)。

## 許可證

MIT，見 [LICENSE](LICENSE)。`tests/fixtures/official/` 中的上游樣例保留其
Apache-2.0 許可證和 NOTICE。
