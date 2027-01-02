<div align="center">

[English](README.md) · [简体中文](README.zh-CN.md) · **繁體中文** · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Deutsch](README.de.md) · [Français](README.fr.md)

<br />

<a href="https://unrattle.online/?lang=zh-TW">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/banner-dark.svg" />
    <img src="docs/assets/banner-light.svg" width="100%" alt="UnRattle — Rattle 鎖住程式碼，UnRattle 破殼放生：動態掃描 .rt 與 BUILD.bazel 轉為標準 Rust Cargo 專案" />
  </picture>
</a>

<br />

### **Anthropic 用 Rattle 把程式碼鎖進 `.rt` 與 Bazel？UnRattle 毫秒級破殼放生。**

**想跑 Anthropic Rattle 的範例程式碼卻不想裝 Bazel？貼上 GitHub 子目錄連結即可拿到能 `cargo run` 的標準 Rust 專案 —— 轉換僅需毫秒級（含 GitHub 下載實測約 1–2 秒，不含 Cargo 編譯）。**

**純 Rust / WASM · 免安裝 · 零上傳 —— `26/26 (100%)` 官方 `first_programs` 逐位元組一致，`84/97` 上游可執行程式 `0` 編譯失敗、`0` 輸出偏差，`690` 個 crate（`76,595` 行）僅 `3.92 s` 批次轉換。**

拖入 `.rt` 檔案、資料夾、ZIP 或 GitHub 連結，一鍵匯出標準 `Cargo.toml` + `src/*.rs` + `MIGRATION.md`；遇到形式化證明或 `unsafe` 精準標出 `檔案:行號`，嚴格模式絕不靜默丟棄。

[![Stars](https://img.shields.io/github/stars/wnzai/unrattle?style=for-the-badge&color=2563eb&labelColor=0b0b0e)](https://github.com/wnzai/unrattle) [![Release](https://img.shields.io/github/v/release/wnzai/unrattle?style=for-the-badge&color=2563eb&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/releases/latest) [![Downloads](https://img.shields.io/github/downloads/wnzai/unrattle/total?style=for-the-badge&color=0284c7&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/releases) [![License](https://img.shields.io/badge/License-MIT-10b981?style=for-the-badge&labelColor=0b0b0e)](LICENSE) [![Rust](https://img.shields.io/badge/Pure-Rust_%2F_WASM-1d4ed8?style=for-the-badge&logo=rust&logoColor=white&labelColor=0b0b0e)](src) [![Playground](https://img.shields.io/badge/Playground-Try_Online-0ea5e9?style=for-the-badge&logo=webassembly&logoColor=white&labelColor=0b0b0e)](https://unrattle.pages.dev/playground/) [![CI](https://img.shields.io/github/actions/workflow/status/wnzai/unrattle/ci.yml?branch=main&style=for-the-badge&label=CI&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/actions/workflows/ci.yml)

**[▶ 立即瀏覽器試用（Playground，中國大陸訪問更快）](https://unrattle.pages.dev/playground/)** · [unrattle.online 備用入口](https://unrattle.online/playground/) · [GitHub Pages 備用鏡像](https://wnzai.github.io/unrattle/playground/) &nbsp;·&nbsp; **[🌐 官方網站](https://unrattle.online/?lang=zh-TW)** &nbsp;·&nbsp; **[📦 v0.6.34 發布頁](https://github.com/wnzai/unrattle/releases/tag/v0.6.34)** &nbsp;·&nbsp; **[⚡ 為什麼選 UnRattle](#why-unrattle)**

**[免安裝體驗（中國大陸訪問更快）](https://unrattle.pages.dev/playground/) · [首次使用與系統警告](docs/first-run.md#中文)**

```sh
curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.34/scripts/install.sh | sh -s -- v0.6.34
export PATH="$HOME/.local/bin:$PATH"
unrattle https://github.com/anthropics/rattle/tree/main/rattle/tests/first_programs/word_frequency --run
```

<sub>預設安裝到 <code>~/.local/bin</code>；可將 <code>export PATH="$HOME/.local/bin:$PATH"</code> 寫入 shell 設定檔（如 <code>~/.zshrc</code> 或 <code>~/.bashrc</code>）使其長期生效。</sub>

[為什麼選 UnRattle](#why-unrattle) · [快速開始](#快速開始) · [線上試用](#線上試用) · [上游實測](#上游實測) · [支援矩陣](docs/support-matrix.md) · [遷移指南](docs/migration-guide.md) · [Android APK](android/README.md) · [常見問題](#常見問題faq)

<br />

<a href="https://unrattle.pages.dev/playground/?lang=zh-TW&example=word_frequency">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/demo-dark.gif" />
    <img src="docs/assets/demo-light.gif" width="960" alt="UnRattle 即時轉換舞台：藍色掃描光帶逐行剝離 .rt 與 BUILD.bazel 產生標準 Rust Cargo.toml + src/*.rs，右上即時顯示行數、耗時與逐位元組一致狀態，嚴格模式把證明阻礙項釘到精確行號" />
  </picture>
</a>
<br />
<sub>錄自 <a href="https://unrattle.online/?lang=zh-TW">unrattle.online</a> 即時轉換舞台：<b>Word Frequency</b> 剝掉 <code>#![dialect(Rust)]</code> 與 <code>BUILD.bazel</code> 後逐位元組一致執行，<b>Nested Crate</b> 轉為 Cargo path 依賴，<b>Proof Blocker</b> 在嚴格模式下精準釘住 <code>contract.rt</code> 第 3、5 行。點擊進入瀏覽器 WASM 親手試。</sub>

</div>

### 🤖 一句話讓 AI Agent 裝好

把下面這句話貼給 Claude Code、Codex 或任何程式 Agent：

```text
從 https://github.com/wnzai/unrattle 的官方 GitHub Release 安裝 UnRattle（執行會校驗 SHA-256 的 scripts/install.sh），然後用嚴格模式把目前的 Rattle 目錄轉換成同層的新 Cargo 專案，不要執行程式碼，並總結 MIGRATION.md。
```

## 可重現實例：`word_frequency`（`.rt` → Cargo ZIP）與行號阻礙定位

1. **瀏覽器直接試用（免安裝）：** 開啟 [Playground `word_frequency` 範例（中國大陸訪問更快）](https://unrattle.pages.dev/playground/?lang=zh-TW&example=word_frequency)（備用：[unrattle.online](https://unrattle.online/playground/?lang=zh-TW&example=word_frequency) · [GitHub Pages](https://wnzai.github.io/unrattle/playground/?lang=zh-TW&example=word_frequency)），檢視產生的 Rust、`MIGRATION.md` 與 `Cargo.toml`，點擊 **下載 Cargo ZIP** 解壓後執行 `cargo run --offline`。
2. **或用 CLI 直接執行上游檔案**（[`anthropics/rattle`](https://github.com/anthropics/rattle) `@3237c14`）：

```sh
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

實測輸出（與上游 [`expected.txt`](tests/fixtures/official/first_programs/word_frequency/expected.txt) 逐位元組一致；下僅節錄前 4 行摘要，後文還包含 Top 5 詞頻直方圖與 `Used only once` 行）：

```text
Words: 31
Sentences: 4
Average word length: 3.94
Longest word: lighthouse
...
```

3. **遇到已識別的證明或驗證屬性時，UnRattle 會中止並標註阻礙行號**（嚴格模式不寫入檔案，並在 `MIGRATION.md` 列出已識別的阻礙項）：

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-blocker-dark.png" />
    <img src="docs/assets/playground-blocker-light.png" width="960" alt="線上 UnRattle Playground 高亮標出 contract.rt 第 3 行 (#[total]) 與第 5 行 (ensures) 阻礙原因" />
  </picture>
  <br />
  <sub>線上 v0.6.10 Playground 執行 <code>rejected/contract</code>（嚴格模式）：高亮定位第 3 行與第 5 行阻礙原因，不寫出不完整產物。</sub>
</div>

```text
contract.rt:3: Unsupported Rattle attribute "#[total]"; Rust cannot enforce its verification obligations. [rejected]
contract.rt:5: ensures clause needs migration because strict conversion cannot preserve formal contracts: "result ≡ specs.larger x y" [rejected]
```

> **證明不隨遷移保留。** 產生的 Rust 不帶有 Rattle 的任何形式化保證。AnTT 檔案、ghost 語法、驗證屬性與複雜證明必須人工遷移；UnRattle 按檔案、行號與原因標註已識別的阻礙項，不做翻譯也不會靜默丟棄。

**[v0.6.34 CLI](https://github.com/wnzai/unrattle/releases/tag/v0.6.34) · [官方網站](https://unrattle.online/?lang=zh-TW) ([GitHub Pages 備用鏡像](https://wnzai.github.io/unrattle/?lang=zh-TW)) · [儲存庫 / ZIP 匯入](docs/repository-import.md) · [Android APK（正式簽章）](android/README.md) · [快速開始](#快速開始) · [安裝](docs/installation.md) · [支援矩陣](docs/support-matrix.md) · [上游實測](#上游實測) · [離線示範](demo/index.html) · [更新紀錄](CHANGELOG.md) · [討論區](https://github.com/wnzai/unrattle/discussions)**

## `unrattle <target>` · v0.6.34

省略 `--out` 會建立同層資料夾（`hello` → `hello-rs`，`foo.rt` → `foo-rs`），網址輸入則寫入目前目錄下。若目標已存在，請用 `--out` 另選目錄。轉換後可用 `--check` 檢查編譯，或用 `--run` 直接執行。Cargo 失敗時回傳 1 並保留專案。兩者皆不能與 `--audit` 併用。

```sh
unrattle new hello
unrattle hello --run
unrattle hello --check --out hello-checked
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

> **只檢查或執行可信的程式碼。Cargo 離線執行，沒有沙箱隔離。** 本機檔案只在瀏覽器處理，不會上傳。只有 GitHub 匯入會連線至 api.github.com + raw.githubusercontent.com。

- CLI · `curl` · HTTPS · `/tree/<ref>/<dir>`（透過 GitHub API + `raw.githubusercontent.com` 按需抓取；匿名 60 次/小時，可設 `GITHUB_TOKEN`）· 儲存庫根 `github.com/<owner>/<repo>`（`codeload.github.com` ZIP，≤ 256 MiB）· `blob`/`raw` `.rt`（≤ 1 MiB）
- WebAssembly · UTF-8 · ≤ 256 × (`.rt`, `.rs`, `.antt`, `BUILD.bazel`) · ≤ 1 MiB
- `word_frequency` → `Words: 31` · `Sentences: 4` · `Average word length: 3.94`
- [`modules`](tests/fixtures/samples/modules) → ZIP → `cargo run --offline` → `total: 7.14`

## 線上試用

[https://unrattle.pages.dev/playground/](https://unrattle.pages.dev/playground/?lang=zh-TW) 在瀏覽器中執行轉換器。它和 CLI 是同一份
`unrattle::project::migrate` 程式碼，編譯為 WebAssembly（`wasm/`），在本機處理原始碼。

- 左側編輯 Rattle 原始碼，右側即時顯示產生的 Rust、`MIGRATION.md` 和 `Cargo.toml`；被拒絕的行會高亮並給出原因。
- 可切換 strict、checked、audit；內建 14 個範例、6 個上游 `first_programs` 和 5 個故意被拒絕的輸入。
- 可把產生的 Cargo 專案下載為 `.zip`，或用 URL hash 分享程式碼。
- 官網和線上試用支援八種語言，預設跟隨瀏覽器。選單選擇或 `?lang=zh-TW` 指定的語言會被記住，亮暗主題跟隨系統。

在 Apple M5、無介面 Chrome 下對線上部署版本實測：

| | |
| --- | --- |
| WebAssembly 體積 | macOS arm64（Rust 1.88、Binaryen 134） · `unrattle_wasm_bg.wasm` · 804,409 B → **313 KB** (313,402 B, gzip -9, 1 KB = 1,000 B) + 2,776 B JS |
| 瀏覽器內速度 | `rattle/library/std`，76,975 行：1.61 秒，**每千行 21.0 ms**（CLI 為 30.2 ms） |
| wasm 與 CLI 一致性 | 三種模式下報告、`Cargo.toml` 和原始碼逐位元組一致：全部 fixture 共 213/213 次（CI 中檢查），690 個上游 crate 目錄共 2,070/2,070 次 |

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

<a id="why-unrattle"></a>

## 為什麼選 UnRattle？

官方 [`anthropics/rattle`](https://github.com/anthropics/rattle) 僅支援 `x86_64-linux` 與 Bazel，社群多平台移植（如 PR #1704 的 Windows/ARM64/macOS 方案）亦註明 OS 執行層未經完整證明。針對符合子集的 `#![dialect(Rust)]` 程式碼，UnRattle 提供本機轉出標準 Rust Cargo 專案的出口——轉換僅檢查語法（需以 `cargo` 編譯驗證，不繼承證明）：

| 比較項目 | 留在 Rattle / Bazel | 人工逐行重寫 | **UnRattle（WASM + CLI + Android）** |
| --- | --- | --- | --- |
| **目標平台** | 官方僅 `x86_64-linux`（社群移植未完整證明） | 任意 Rust 平台 | **標準 Cargo 專案，可用 `cargo` 建置 macOS / Linux / Windows / ARM64** |
| **需要安裝的項目** | Bazel + Rattle 儲存庫 + C++/Rust 建置工具鏈 | 編輯器 + 人工移植 | **瀏覽器免安裝（WASM）** · 或 **單一離線 CLI 執行檔** |
| **下載體積** | Bazel 執行檔 + 完整 Rattle 儲存庫 + 建置快取 | 不適用 | **313 KB** gzip WASM · **871 KB** macOS CLI · **999 KB** Linux CLI · **518 KB** APK |
| **轉換速度** | 環境設定 + Bazel 冷建置（數分鐘） | 數小時至數天人工改寫 | **3.92 s** 掃完 **690 個 crate（76,595 行）** · WASM **21.0 ms / 千行** |
| **官方 `first_programs`** | 僅限 Rattle 工具鏈 | 需手動寫回歸測試 | **26/26 (100%)** 直轉可執行 Rust，**輸出逐位元組一致** |
| **上游可執行程式實測** | 僅限 Rattle 工具鏈 | 人工核對易遺漏 | **84/97** 逐位元組一致 · **0** 編譯失敗 · **0** 輸出偏差 |
| **證明與 `unsafe` 處理** | 僅 Rattle 內驗證 | 極易靜默遺失 | **精確到 `檔案:行號` 阻礙報告** —— 嚴格模式絕不寫出半成品 |
| **隱私與離線能力** | 本機工具鏈 | 本機 | **0 位元組上傳** · 100% 本機 WASM、離線 CLI 與離線 Android APK |
| **生態鎖定與匯出** | 鎖死在 `.rt` + `BUILD.bazel` | 標準 Cargo 專案 | **一鍵匯出標準 `Cargo.toml` + `src/*.rs` ZIP** —— 隨處編譯執行 |

<sub>以上數字皆真實可重現：上游數據實測於（<code>anthropics/rattle@3237c14</code>），執行 <code>sh scripts/measure-upstream.sh</code> 即可重現；發行檔體積見 <code>gh release view v0.6.34</code>；WASM gzip 體積見 <code>sh scripts/build-wasm.sh</code>。</sub>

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
  `first_programs`、14 個範例 crate 和 10 個必須被拒絕的輸入。詳情見 [上游實測](#上游實測)。

## 上游實測

在 Apple M5 上以 release 建置測量 [anthropics/rattle](https://github.com/anthropics/rattle) 提交 `3237c1496bb7566637d2bacf51c67d8c984d4e56`：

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
curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.34/scripts/install.sh | sh -s -- v0.6.34
export PATH="$HOME/.local/bin:$PATH"
# 2. 產生範例 Rattle crate（也可以用你自己的 crate 目錄）
unrattle new hello
# 3. 轉換並執行
unrattle convert hello --out hello-rs
cd hello-rs && cargo run
```

v0.6.34 包含 `unrattle new` 和移轉修正。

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
contracts.rt:1: #![dialect(Rust)] removed; edition is set in Cargo.toml. [lowered]
contracts.rt:4: requires clause needs migration because strict conversion cannot preserve formal contracts: "x ≡ 7" [rejected]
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

## 常見問題（FAQ）

<details>
<summary><strong>我的程式碼會上傳到任何伺服器嗎？</strong></summary>

不會。原生 CLI 與瀏覽器 Playground 皆 100% 在本機執行——Playground 直接於瀏覽器內運行編譯為 WebAssembly 的同一套 Rust 轉換引擎。僅在您主動貼上公開 GitHub 連結匯入專案時，瀏覽器才會存取 `api.github.com` 與 `raw.githubusercontent.com`。

</details>

<details>
<summary><strong>含形式化證明、契約（<code>requires</code> / <code>ensures</code>）或 <code>unsafe</code> 的 <code>.rt</code> 檔案如何處理？</strong></summary>

UnRattle 絕不悄悄移除證明或寫出有風險的半成品。預設 `strict` 模式遇到形式化契約、Rattle 驗證屬性（如 `#[total]`）、`.antt` 證明檔、ghost 語法或 `unsafe` 程式碼時，會以精確的 `檔案:行號` 回報阻礙原因且**零寫入**。您可使用 `--audit` 檢視完整 `MIGRATION.md` 清單，或用 `--checked` 將受支援的無號整數等式契約降級為執行期斷言。

</details>

<details>
<summary><strong>產生的 Rust Cargo 專案能在離線環境直接編譯執行嗎？</strong></summary>

可以。UnRattle 輸出標準且自包含的 `Cargo.toml`（預設啟用溢位檢查與 panic abort）以及 `src/*.rs`，完全脫離 Bazel 與 Rattle 工具鏈；標準函式庫專案可直接以 `cargo run --offline` 編譯執行。

</details>

<details>
<summary><strong>CLI 與瀏覽器 Playground（WASM）的轉換結果完全一致嗎？</strong></summary>

完全逐位元組一致。兩者共用同一份 Rust 核心函式庫，CI 每次都會透過 `wasm/tests/parity.mjs` 對全量測試語料驗證 WASM 與原生 CLI 的逐位元組等價性。

</details>

<details>
<summary><strong>UnRattle 會覆寫我既有的檔案嗎？</strong></summary>

不會。`--out` 必須是輸入目錄之外的新目錄或空目錄；在 `strict` 或 `checked` 模式下只要偵測到任何阻礙項，UnRattle 即會以非零狀態碼結束且不寫出任何部分檔案。

</details>

## 文件導覽

| 文件 | 說明 |
| --- | --- |
| [架構設計](docs/architecture.md) | 轉換器管線、Crate 結構與核心設計約束 |
| [支援矩陣](docs/support-matrix.md) | 支援的語法特性、官方範例與刻意攔截項 |
| [遷移指南](docs/migration-guide.md) | 被攔截 Rattle 特性的手動遷移方案 |
| [安裝與釋出說明](docs/installation.md) | 離線原始碼建置、預編譯執行檔與 SHA-256 校驗 |
| [儲存庫與專案匯入](docs/repository-import.md) | 本機資料夾、ZIP 壓縮檔與公開 GitHub 儲存庫匯入說明 |
| [官網與 Playground](site/README.md) | 本機預覽、GitHub Pages 部署與品牌資產清單 |
| [更新日誌](CHANGELOG.md) | 各版本演進紀錄與變更詳情 |
| [安全性原則](SECURITY.md) | 離線邊界保證與漏洞回報流程 |

## 歡迎貢獻與社群

誠摯歡迎提交 PR——不論是補充上游 Rattle 語法範例、轉換回歸測試、問題修復，或是多語文件與介面翻譯。貢獻規範請參閱 [CONTRIBUTING.md](CONTRIBUTING.md)。

提交前請在本機執行一行驗證指令：

```sh
cargo fmt --check && cargo test --locked
```

- 討論與想法：[GitHub Discussions](https://github.com/wnzai/unrattle/discussions)
- 問題回報與功能建議：[GitHub Issues](https://github.com/wnzai/unrattle/issues)

## 相關專案與致謝

### 更多專案（More Projects by `@wnzai`）

- **[Magpie-Rust](https://github.com/wnzai/magpie-rust)** — 專為 Claude Code / Codex / OpenCode 打造的超輕純 Rust 本機閘道（支援雙向協定橋接、預算防迴圈與手機一鍵熔斷）。
- **[Curtain](https://github.com/wnzai/curtain)** — 看清並遮蔽電腦操控 Agent 在你 Mac 螢幕上看到的畫面（Skydive / Claude Computer Use 本機稽核與打碼防護層）。
- **[Parachute](https://github.com/wnzai/parachute)** — 傳送給 AI 前於本機自動為隱私文字與截圖打碼，並掃描網頁隱藏指令。
- **[PortaPlug](https://github.com/wnzai/portaplug)** — 將 OpenAI/Codex 外掛無縫轉換並執行於 Claude Code / Cursor / OpenCode。

### 致謝上游

- **[`anthropics/rattle`](https://github.com/anthropics/rattle)** — 感謝上游 Rattle 語言、編譯器與 Apache-2.0 官方測試語料（`tests/first_programs`），讓逐位元組一致驗證得以公開重現。
- **Rust 與 WebAssembly 生態** — 感謝 `rustc`、`cargo` 與 `wasm-bindgen`，讓同一份純 Rust 核心同時驅動離線 CLI 與瀏覽器零上傳 Playground。

社群友站 · [LINUX DO](https://linux.do/)

[更多工具 ↗](https://github.com/wnzai) · [PixelPatch](https://github.com/wnzai/pixelpatch) · [Kerf3D](https://github.com/wnzai/kerf3d)

## ⭐ Star History

<a href="https://www.star-history.com/?repos=wnzai%2Funrattle&type=date&legend=top-left">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&theme=dark&legend=top-left" />
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&legend=top-left" />
    <img alt="Star History Chart for wnzai/unrattle" src="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&legend=top-left" />
  </picture>
</a>

## 許可證

MIT，見 [LICENSE](LICENSE)。`tests/fixtures/official/` 中的上游樣例保留其
Apache-2.0 許可證和 NOTICE。

---

<sub>獨立開源專案，與 Anthropic 無隸屬或背書關係。</sub>
