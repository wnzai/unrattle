<div align="center">

[English](README.md) · **简体中文** · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Deutsch](README.de.md) · [Français](README.fr.md)

<br />

<a href="https://unrattle.online/?lang=zh-CN">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/banner-dark.svg" />
    <img src="docs/assets/banner-light.svg" width="100%" alt="UnRattle — Rattle 锁住代码，UnRattle 破壳放生：动态扫描 .rt 与 BUILD.bazel 转为标准 Rust Cargo 工程" />
  </picture>
</a>

<br />

### **Anthropic 用 Rattle 把代码锁进 `.rt` 与 Bazel？UnRattle 毫秒级破壳放生。**

**想跑 Anthropic Rattle 的示例代码却不想装 Bazel？粘贴 GitHub 子目录链接即可拿到能 `cargo run` 的标准 Rust 工程 —— 转换仅需毫秒级（含 GitHub 下载实测约 1–2 秒，不含 Cargo 编译）。**

**纯 Rust / WASM · 零安装 · 零上传 —— `26/26 (100%)` 官方 `first_programs` 逐字节一致，`84/97` 上游可运行程序 `0` 编译失败、`0` 输出偏差，`690` 个 crate（`76,595` 行）仅 `3.92 s` 批量转换。**

拖入 `.rt` 文件、文件夹、ZIP 或 GitHub 链接，一键导出标准 `Cargo.toml` + `src/*.rs` + `MIGRATION.md`；遇到形式化证明或 `unsafe` 精确标出 `文件:行号`，严格模式绝不静默丢弃。

[![Stars](https://img.shields.io/github/stars/wnzai/unrattle?style=for-the-badge&color=2563eb&labelColor=0b0b0e)](https://github.com/wnzai/unrattle) [![Release](https://img.shields.io/github/v/release/wnzai/unrattle?style=for-the-badge&color=2563eb&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/releases/latest) [![Downloads](https://img.shields.io/github/downloads/wnzai/unrattle/total?style=for-the-badge&color=0284c7&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/releases) [![License](https://img.shields.io/badge/License-MIT-10b981?style=for-the-badge&labelColor=0b0b0e)](LICENSE) [![Rust](https://img.shields.io/badge/Pure-Rust_%2F_WASM-1d4ed8?style=for-the-badge&logo=rust&logoColor=white&labelColor=0b0b0e)](src) [![Playground](https://img.shields.io/badge/Playground-Try_Online-0ea5e9?style=for-the-badge&logo=webassembly&logoColor=white&labelColor=0b0b0e)](https://unrattle.pages.dev/playground/) [![CI](https://img.shields.io/github/actions/workflow/status/wnzai/unrattle/ci.yml?branch=main&style=for-the-badge&label=CI&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/actions/workflows/ci.yml)

**[▶ 立即浏览器试用（Playground，中国大陆访问更快）](https://unrattle.pages.dev/playground/)** · [unrattle.online 备用入口](https://unrattle.online/playground/) · [GitHub Pages 备用镜像](https://wnzai.github.io/unrattle/playground/) &nbsp;·&nbsp; **[🌐 官方网站](https://unrattle.online/?lang=zh-CN)** &nbsp;·&nbsp; **[📦 v0.6.35 发布页](https://github.com/wnzai/unrattle/releases/tag/v0.6.35)** &nbsp;·&nbsp; **[⚡ 为什么选 UnRattle](#why-unrattle)**

**[免安装体验（中国大陆访问更快）](https://unrattle.pages.dev/playground/) · [首次使用与系统拦截说明](docs/first-run.md#中文)**<br>
macOS 未公证，Windows 未签名。受管设备可能禁止运行。

```sh
curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.35/scripts/install.sh | sh -s -- v0.6.35
export PATH="$HOME/.local/bin:$PATH"
unrattle https://github.com/anthropics/rattle/tree/main/rattle/tests/first_programs/word_frequency --run
```

<sub>默认安装到 <code>~/.local/bin</code>；可将 <code>export PATH="$HOME/.local/bin:$PATH"</code> 写入 shell 配置文件（如 <code>~/.zshrc</code> 或 <code>~/.bashrc</code>）使其长期生效。</sub>

[为什么选 UnRattle](#why-unrattle) · [快速开始](#快速开始) · [在线试用](#在线试用) · [上游实测](#上游实测) · [支持矩阵](docs/support-matrix.md) · [迁移指南](docs/migration-guide.md) · [Android APK](android/README.md) · [常见问题](#常见问题faq)

<br />

<a href="https://unrattle.pages.dev/playground/?lang=zh-CN&example=word_frequency">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/demo-dark.gif" />
    <img src="docs/assets/demo-light.gif" width="960" alt="UnRattle 实时转换舞台：蓝色扫描光带逐行剥离 .rt 与 BUILD.bazel 生成标准 Rust Cargo.toml + src/*.rs，右上实时显示行数、耗时与逐字节一致状态，严格模式把证明阻塞项钉到精确行号" />
  </picture>
</a>
<br />
<sub>录自 <a href="https://unrattle.online/?lang=zh-CN">unrattle.online</a> 实时转换舞台：<b>Word Frequency</b> 剥掉 <code>#![dialect(Rust)]</code> 与 <code>BUILD.bazel</code> 后逐字节一致运行，<b>Nested Crate</b> 转为 Cargo path 依赖，<b>Proof Blocker</b> 在严格模式下精确钉住 <code>contract.rt</code> 第 3、5 行。点击进入浏览器 WASM 亲手试。</sub>

</div>

### 🤖 一句话让 AI Agent 装好

把下面这句话贴给 Claude Code、Codex 或任意编程 Agent：

```text
从 https://github.com/wnzai/unrattle 的官方 GitHub Release 安装 UnRattle（运行会校验 SHA-256 的 scripts/install.sh），然后用严格模式把当前 Rattle 目录转换成同级的新 Cargo 项目，不要运行代码，并总结 MIGRATION.md。
```

## 可复现实例：`word_frequency`（`.rt` → Cargo ZIP）与行号阻塞定位

1. **浏览器直接试用（零安装）：** 打开 [Playground `word_frequency` 示例（中国大陆访问更快）](https://unrattle.pages.dev/playground/?lang=zh-CN&example=word_frequency)（备用：[unrattle.online](https://unrattle.online/playground/?lang=zh-CN&example=word_frequency) · [GitHub Pages](https://wnzai.github.io/unrattle/playground/?lang=zh-CN&example=word_frequency)），查看生成的 Rust、`MIGRATION.md` 和 `Cargo.toml`，点击 **下载 Cargo ZIP** 解压后执行 `cargo run --offline`。
2. **或用 CLI 直接运行上游文件**（[`anthropics/rattle`](https://github.com/anthropics/rattle) `@3237c14`）：

```sh
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

实测输出（与上游 [`expected.txt`](tests/fixtures/official/first_programs/word_frequency/expected.txt) 逐字节一致；下仅节选前 4 行汇总，后文还包含 Top 5 词频直方图与 `Used only once` 行）：

```text
Words: 31
Sentences: 4
Average word length: 3.94
Longest word: lighthouse
...
```

3. **遇到已识别的证明或验证属性时，UnRattle 会中止并标注阻塞行号**（严格模式下不写入文件，并在 `MIGRATION.md` 列出已识别的阻塞项）：

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-blocker-dark.png" />
    <img src="docs/assets/playground-blocker-light.png" width="960" alt="线上 UnRattle Playground 高亮标出 contract.rt 第 3 行 (#[total]) 与第 5 行 (ensures) 阻塞原因" />
  </picture>
  <br />
  <sub>线上 v0.6.10 Playground 运行 <code>rejected/contract</code>（严格模式）：高亮定位第 3 行与第 5 行阻塞原因，不写出不完整产物。</sub>
</div>

```text
contract.rt:3: Unsupported Rattle attribute "#[total]"; Rust cannot enforce its verification obligations. [rejected]
contract.rt:5: ensures clause needs migration because strict conversion cannot preserve formal contracts: "result ≡ specs.larger x y" [rejected]
```

> **证明不随迁移保留。** 生成的 Rust 不带有 Rattle 的任何形式化保证。AnTT 文件、ghost 语法、验证属性与复杂证明必须人工迁移；UnRattle 按文件、行号与原因标注已识别的阻塞项，不做翻译也不会静默丢弃。

**[v0.6.35 CLI](https://github.com/wnzai/unrattle/releases/tag/v0.6.35) · [官方网站](https://unrattle.online/?lang=zh-CN) ([GitHub Pages 备用镜像](https://wnzai.github.io/unrattle/?lang=zh-CN)) · [仓库 / ZIP 导入](docs/repository-import.md) · [Android APK（正式签名）](android/README.md) · [快速开始](#快速开始) · [安装](docs/installation.md) · [支持矩阵](docs/support-matrix.md) · [上游实测](#上游实测) · [离线演示](demo/index.html) · [更新日志](CHANGELOG.md) · [讨论区](https://github.com/wnzai/unrattle/discussions)**

## `unrattle <target>` · v0.6.35

省略 `--out` 会新建同级目录（`hello` → `hello-rs`，`foo.rt` → `foo-rs`），链接输入写到当前目录下。若目标已存在，请用 `--out` 另选目录。转换后可用 `--check` 检查编译，或用 `--run` 直接运行。Cargo 失败时返回 1，保留项目。两者均不能与 `--audit` 合用。

```sh
unrattle new hello
unrattle hello --run
unrattle hello --check --out hello-checked
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

> **只检查或运行可信代码。Cargo 离线运行，没有沙箱隔离。** 本地文件只在浏览器中处理，不会上传。仅 GitHub 导入会访问 api.github.com + raw.githubusercontent.com。

- CLI · `curl` · HTTPS · `/tree/<ref>/<dir>`（通过 GitHub API + `raw.githubusercontent.com` 按需拉取；匿名 60 次/小时，可配 `GITHUB_TOKEN`）· 仓库根 `github.com/<owner>/<repo>`（`codeload.github.com` ZIP，≤ 256 MiB）· `blob`/`raw` `.rt`（≤ 1 MiB）
- WebAssembly · UTF-8 · ≤ 256 × (`.rt`, `.rs`, `.antt`, `BUILD.bazel`) · ≤ 1 MiB
- `word_frequency` → `Words: 31` · `Sentences: 4` · `Average word length: 3.94`
- [`modules`](tests/fixtures/samples/modules) → ZIP → `cargo run --offline` → `total: 7.14`

## 在线试用

[https://unrattle.pages.dev/playground/](https://unrattle.pages.dev/playground/?lang=zh-CN) 在浏览器中运行转换器。它和 CLI 是同一份
`unrattle::project::migrate` 代码，编译为 WebAssembly（`wasm/`），在本地处理源码。

- 左侧编辑 Rattle 源码，右侧实时显示生成的 Rust、`MIGRATION.md` 和 `Cargo.toml`；被拒绝的行会高亮并给出原因。
- 可切换 strict、checked、audit；内置 14 个示例、6 个上游 `first_programs` 和 5 个故意被拒绝的输入。
- 可把生成的 Cargo 项目下载为 `.zip`，或用 URL hash 分享代码。
- 官网和在线试用支持八种语言，默认跟随浏览器。菜单选择或 `?lang=zh-CN` 指定的语言会被记住，亮暗主题跟随系统。

在 Apple M5、无界面 Chrome 下对线上部署版本实测：

| | |
| --- | --- |
| WebAssembly 体积 | macOS arm64（Rust 1.88、Binaryen 134） · `unrattle_wasm_bg.wasm` · 804,409 B → **313 KB** (313,402 B, gzip -9, 1 KB = 1,000 B) + 2,776 B JS |
| 浏览器内速度 | `rattle/library/std`，76,975 行：1.61 秒，**每千行 21.0 ms**（CLI 为 30.2 ms） |
| wasm 与 CLI 一致性 | 三种模式下报告、`Cargo.toml` 和源码逐字节一致：全部 fixture 共 213/213 次（CI 中检查），690 个上游 crate 目录共 2,070/2,070 次 |

复现命令如下。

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

## 为什么选 UnRattle？

官方 [`anthropics/rattle`](https://github.com/anthropics/rattle) 仅面向 `x86_64-linux` 与 Bazel，社区多平台移植（如 PR #1704 的 Windows/ARM64/macOS 方案）也明确注明 OS 运行时层未经完整证明。针对符合子集的 `#![dialect(Rust)]` 代码，UnRattle 提供本地转出标准 Rust Cargo 工程的出口——转换仅做语法检查（需用 `cargo` 编译验证，不继承证明）：

| 对比项 | 留在 Rattle / Bazel | 人工逐行重写 | **UnRattle（WASM + CLI + Android）** |
| --- | --- | --- | --- |
| **目标平台** | 官方仅 `x86_64-linux`（社区移植未完整证明） | 任意 Rust 平台 | **标准 Cargo 工程，可用 `cargo` 构建 macOS / Linux / Windows / ARM64** |
| **需要安装的东西** | Bazel + Rattle 仓库 + C++/Rust 构建工具链 | 编辑器 + 人工移植 | **浏览器零安装（WASM）** · 或 **单个离线 CLI 二进制** |
| **下载体积** | Bazel 二进制 + 完整 Rattle 仓库 + 构建缓存 | 不适用 | **313 KB** gzip WASM · **871 KB** macOS CLI · **999 KB** Linux CLI · **530 KB** APK |
| **转换速度** | 环境配置 + Bazel 冷编译（数分钟） | 数小时至数天人工改写 | **3.92 s** 扫完 **690 个 crate（76,595 行）** · WASM **21.0 ms / 千行** |
| **官方 `first_programs`** | 仅限 Rattle 工具链 | 需手动写回归测试 | **26/26 (100%)** 直转可运行 Rust，**输出逐字节一致** |
| **上游可运行程序实测** | 仅限 Rattle 工具链 | 人工核对易遗漏 | **84/97** 逐字节一致 · **0** 编译失败 · **0** 输出偏差 |
| **证明与 `unsafe` 处理** | 仅 Rattle 内验证 | 极易静默丢失 | **精确到 `文件:行号` 阻塞报告** —— 严格模式绝不写出半成品 |
| **隐私与离线能力** | 本地工具链 | 本地 | **0 字节上传** · 100% 本地 WASM、离线 CLI 与离线 Android APK |
| **生态锁定与导出** | 锁死在 `.rt` + `BUILD.bazel` | 标准 Cargo 工程 | **一键导出标准 `Cargo.toml` + `src/*.rs` ZIP** —— 随处编译运行 |

<sub>以上全部数字均真实可复现：上游数据实测于（<code>anthropics/rattle@3237c14</code>），执行 <code>sh scripts/measure-upstream.sh</code> 可复现；发布包体积见 <code>gh release view v0.6.35</code>；WASM gzip 体积见 <code>sh scripts/build-wasm.sh</code>。</sub>

## 范围与边界

- **只支持窄子集。** 仅处理 Rattle *Rust dialect*（`#![dialect(Rust)]`）中的
  受限子集。AnTT 文件、ghost 语法、Rattle 验证属性（如 `#[total]`、
  `#[never_panics]`）和复杂 proof 只会被报告，需要人工迁移，不会被翻译。
- **证明不会自动继承。** Rattle 的形式化证明和验证保证不会转移到生成的 Rust
  代码中。checked 模式只对一种很窄的契约写法生成运行时断言，且只在调用实际执行
  时检查。
- **只做语法检查。** 生成的代码只经过 Rust 语法检查。Cargo 依赖解析、宏展开、
  模块解析、目标平台相关行为，以及 Rattle 标准库差异都需要人工复核。
- **实测数字。** 在上游 Rattle 提交 `3237c14` 上，全部 **26/26 (100%)** 官方
  `tests/first_programs` 直接转为可运行标准 Rust 且输出逐字节一致；在 `rattle/tests`
  与 `rattle/examples` 中带 `expected.txt` 和 `src/` 的 97 个可运行程序里，**84 个（86%）**
  成功转换、构建且输出逐字节一致，**0** 编译失败，**0** 结果偏差，其余 **13 个**因包含
  形式化证明、`unsafe` 或 Rattle 专属非 Rust 语义而被精准按行拦截（含 `many_awaits` 在
  `src/main.rs:41` 提前拦截）。`tests/cli.rs` 的 18 个集成测试覆盖全部 26 个官方
  `first_programs`、14 个示例 crate 和 10 个必须被拒绝的输入。详情见 [上游实测](#上游实测)。

## 上游实测

在 Apple M5 上以 release 构建测量 [anthropics/rattle](https://github.com/anthropics/rattle) 提交 `3237c1496bb7566637d2bacf51c67d8c984d4e56`：

| 测试语料 | 实测结果 |
| --- | --- |
| 官方入门项目（`tests/first_programs`，26 个） | **26/26 (100%)** 直接转为可运行标准 Rust 且与上游 `expected.txt` 逐字节一致（**0** 编译失败，**0** 输出错误） |
| 全部带 `expected.txt` 与 `src/` 的可运行程序（97 个） | **84/97 (86%)** 成功转换且逐字节一致、**0** 编译失败、**0** 结果偏差；其余 **13 个**包含形式化证明、`unsafe` 或 Rattle 专属非 Rust 语义，UnRattle 主动按文件与行号精准拦截、绝不静默转坏 |
| `rattle/tests` 与 `rattle/examples` 全部 crate 目录（690 个） | **201/690 (29%)** 通过严格转换；其余多数为包含形式化契约与证明的普通 Rattle crate |

被主动拦截的 13 个可运行程序均输出明确的文件、行号与原因，例如：`language/futures/many_awaits` 在 `src/main.rs:41` 提前拦截（避免 `rustc` 的 `Send` 规则导致编译失败），`language/hidden/stores` 在 `src/main.rs:56` 拦截（`dyn Store` + `async fn`）。

速度：CLI 扫描转换全部 690 个 crate 共 76,595 行耗时 **3.92 秒**（每千行 51.2 ms，含每个 crate 启动一次进程的时间）；以审计模式处理 `rattle/library/std` 的 76,975 行耗时 2.33 秒（每千行 30.2 ms）。

```sh
git clone https://github.com/anthropics/rattle.git /tmp/rattle
cargo build --release --offline --locked
sh scripts/measure-upstream.sh /tmp/rattle target/release/unrattle
```

## 快速开始

需要 Rust 工具链（`cargo`，Rust 1.88+，可用 [rustup](https://rustup.rs) 安装）来构建生成的项目。

```sh
# 1. 安装发布版（Linux x86_64、macOS Apple Silicon），会校验 SHA-256
curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.35/scripts/install.sh | sh -s -- v0.6.35
export PATH="$HOME/.local/bin:$PATH"
# 2. 生成示例 Rattle crate（也可以用你自己的 crate 目录）
unrattle new hello
# 3. 转换并运行
unrattle convert hello --out hello-rs
cd hello-rs && cargo run
```

v0.6.35 新增非打扰式稳定版更新检查（`unrattle update` / `--disable` / `--skip`、Playground 刷新提示与 Android 零权限发布页入口）；详见[安装与升级说明](docs/installation.md#checking-for-updates--upgrading)。

遇到无法翻译的写法时，`convert` 不写任何文件，按 `文件:行号: 原因 [rejected]`
逐条报告并以状态 1 退出；用法或 I/O 错误退出码为 2。`--out` 必须是输入目录之外的
新目录或空目录，UnRattle 从不覆盖已有文件。

## 安装

需要 Rust 1.88 或更高版本。Cargo 依赖已放在 `vendor/` 中，
`.cargo/config.toml` 会把 crates.io 指向它，因此构建无需联网。

从源码安装（离线）；发布包与 SHA-256 校验见[安装说明](docs/installation.md)：

```sh
cargo install --locked --offline --path .
```

```sh
cargo build --offline --locked
./target/debug/unrattle --help
# Usage: unrattle convert <file-or-dir> --out <dir> [--checked | --audit]
```

## 运行示例

```sh
./target/debug/unrattle convert input.rt --out migrated              # strict（默认）
./target/debug/unrattle convert input-dir --out checked --checked
./target/debug/unrattle convert input-dir --out audit --audit
```

## 三种模式

| 模式 | 参数 | 输出 | 退出码 |
| --- | --- | --- | --- |
| Strict | 默认 | 所有输入均可转换时，写出 Cargo 项目和 `MIGRATION.md` | 有任何阻断项即非零退出，报告输出到 stderr，不写任何项目 |
| Checked | `--checked` | 同 strict，但把受支持的契约降级为运行时断言 | 仍有阻断项时非零退出 |
| Audit | `--audit` | 只写 `MIGRATION.md`，按 strict 规则判定可转换性 | 审计完成即返回 `0`，即使存在阻断项 |

**Checked** 支持的写法：参数为普通无符号整数时的 `requires { x ≡ 7 }`，以及
返回类型为无符号整数、函数体只有一个整数字面量或标识符时的
`ensures { result ≡ 7 }`。常量必须在参数或返回类型的取值范围内。`≡` 两侧必须有空格。仅限普通自由函数，断言在 release
构建中同样生效。其他契约仍会阻断转换。

## 输入目录

目录根部或 `src/` 下应包含 `main.rt`、`lib.rt`、`main.rs` 或 `lib.rs`。
如果这两个位置之一恰好只有一个顶层源文件，可以使用自定义入口文件名：含顶层
`main` 的自定义入口生成 binary，否则生成 library。转换器保留源码相对的模块路径，
并把 `.rt` 扩展名改为 `.rs`。每个 `.rt` 文件都必须显式声明 `#![dialect(Rust)]`。
单个输入文件被视为独立的 Cargo target。

单文件含 `mod name;` 时会被拒绝，请转换整个 crate。每个模块都需有对应的 `name.rt`、`name.rs` 或 `name/mod.*`。转换器会跟随源文件符号链接。Cargo 目标采用项目相对路径，包名取自输入目录名，无效时使用 `migrated-rattle`。嵌套库（如 `name/src/lib.rs`）不会转为依赖，引用它的 `name::item` 会被拒绝。输入旁的 `BUILD.bazel` 如果设置了 `crate_edition`、`crate_features`、`crate_env` 或 `debug_assertions`，也会因影响程序语义被拒绝。

## Cargo 输出

输出路径必须不存在或为空目录。转换后的项目包含 `Cargo.toml`、`src/…` 和
`MIGRATION.md`。生成的 `Cargo.toml` 在 dev 和 release profile 中都开启溢出检查，
panic 时 abort：

```toml
[profile.dev]
overflow-checks = true
panic = "abort"

[profile.release]
overflow-checks = true
panic = "abort"
```

## 迁移报告

`MIGRATION.md` 记录保留的属性、被降级的 dialect 标记和断言，以及被拒绝的结构，
每条都带输入相对路径、行号和原因。以下是 `tests/fixtures/contracts.rt` 在 strict
模式下的报告片段：

```text
contracts.rt:1: #![dialect(Rust)] removed; edition is set in Cargo.toml. [lowered]
contracts.rt:4: requires clause needs migration because strict conversion cannot preserve formal contracts: "x ≡ 7" [rejected]
```

对目录输入，转换器会在整个目录树中查找 AnTT 附属文件；单文件输入只检查该文件。

## 限制

- 不支持、需人工迁移：AnTT 文件、ghost 语法、Rattle 验证属性、复杂 proof、
  unsafe 代码、Rattle 的数字型 `main` 退出码。
- 不继承形式化证明，运行时断言只覆盖上面列出的契约子集。
- 生成项目只经过语法检查，依赖、宏、模块解析和标准库差异需人工复核。

## 离线测试与 CI

```sh
cargo fmt --check
cargo test --offline --locked -- --nocapture
```

集成测试会离线构建并运行生成的项目。
[.github/workflows/ci.yml](.github/workflows/ci.yml) 运行同样的两条命令。

[安装与发布说明](docs/installation.md) · [架构](docs/architecture.md) ·
[支持矩阵](docs/support-matrix.md) · [迁移指南](docs/migration-guide.md) ·
[官网与 Pages 部署](site/README.md)

## 官网与演示

[site/index.html](site/index.html) 是官网页面，发布在
<https://unrattle.online/>。样式、脚本和图片均从同源加载，
不向第三方发出请求。本地预览、Pages workflow 和品牌资产说明见 [site/README.md](site/README.md)。

[demo/index.html](demo/index.html) 是单个静态页面，不发出任何外部请求，可直接从
磁盘打开。页面中的代码和报告都是快照，输入取自 `tests/fixtures/`，输出来自对这些
文件运行 `unrattle convert` 的结果。

logo、主视觉、终端录制和 1280×640 社交预览图都在 [docs/assets/](docs/assets/)，
生成脚本在 [scripts/brand/](scripts/brand/)，文件清单见
[site/README.md](site/README.md#brand-assets)。

## 常见问题（FAQ）

<details>
<summary><strong>我的代码会上传到任何服务器吗？</strong></summary>

不会。原生 CLI 和浏览器 Playground 均 100% 在本地运行——Playground 直接在浏览器内执行编译为 WebAssembly 的同一套 Rust 转换引擎。只有当你主动粘贴公开 GitHub 链接导入项目时，浏览器才会访问 `api.github.com` 与 `raw.githubusercontent.com`。

</details>

<details>
<summary><strong>包含形式化证明、契约（<code>requires</code> / <code>ensures</code>）或 <code>unsafe</code> 的 <code>.rt</code> 文件怎么处理？</strong></summary>

UnRattle 绝不会悄悄删掉证明或吐出有隐患的半成品。默认的 `strict` 模式遇到形式化契约、Rattle 验证属性（如 `#[total]`）、`.antt` 证明文件、ghost 语法或 `unsafe` 代码时，会按精确的 `文件:行号` 报告阻塞原因且**零写入**。你可以用 `--audit` 生成完整 `MIGRATION.md` 清单，或用 `--checked` 将受支持的无符号整数等式契约降级为运行时断言。

</details>

<details>
<summary><strong>生成的 Rust Cargo 项目能在离线环境直接编译运行吗？</strong></summary>

可以。UnRattle 生成标准的自包含 `Cargo.toml`（默认开启溢出检查和 panic abort）与 `src/*.rs`，彻底脱离 Bazel 与 Rattle 工具链；标准库项目可直接通过 `cargo run --offline` 编译运行。

</details>

<details>
<summary><strong>CLI 与浏览器 Playground（WASM）的转换结果完全一致吗？</strong></summary>

完全逐字节一致。两者共享同一份 Rust 核心库，且 CI 每次都会通过 `wasm/tests/parity.mjs` 对全量测试语料校验 WASM 与原生 CLI 的逐字节等价性。

</details>

<details>
<summary><strong>UnRattle 会覆盖我已有的代码文件吗？</strong></summary>

不会。`--out` 必须是输入目录之外的新目录或空目录；在 `strict` 或 `checked` 模式下只要存在阻塞项，UnRattle 就会以非零状态码退出且不写出任何部分产物。

</details>

## 文档导航

| 文档 | 说明 |
| --- | --- |
| [架构设计](docs/architecture.md) | 转换器流水线、Crate 结构与核心设计约束 |
| [支持矩阵](docs/support-matrix.md) | 受支持的语法特性、官方示例与刻意拦截项 |
| [迁移指南](docs/migration-guide.md) | 被拦截 Rattle 特性的手动迁移方案 |
| [安装与发布说明](docs/installation.md) | 离线源码编译、预构建二进制包与 SHA-256 校验 |
| [仓库与项目导入](docs/repository-import.md) | 本地目录、ZIP 压缩包与公开 GitHub 仓库导入说明 |
| [官网与 Playground](site/README.md) | 本地预览、GitHub Pages 部署与品牌资产清单 |
| [更新日志](CHANGELOG.md) | 各版本演进记录与变更详情 |
| [安全策略](SECURITY.md) | 离线边界保证与漏洞披露流程 |

## 欢迎贡献与社区

非常欢迎提交 PR——无论是补充上游 Rattle 语法样例、转换回归测试、问题修复，还是多语言文档与界面翻译。贡献规范请参阅 [CONTRIBUTING.md](CONTRIBUTING.md)。

提交前请在本地运行一行验证命令：

```sh
cargo fmt --check && cargo test --locked
```

- 交流与想法：[GitHub Discussions](https://github.com/wnzai/unrattle/discussions)
- Bug 反馈与需求建议：[GitHub Issues](https://github.com/wnzai/unrattle/issues)

## 相关项目与致谢

### 更多项目（More Projects by `@wnzai`）

- **[Magpie-Rust](https://github.com/wnzai/magpie-rust)** — 专为 Claude Code / Codex / OpenCode 打造的超轻纯 Rust 本地网关（双向协议桥接 + 预算防循环 + 手机一键熔断）。
- **[Curtain](https://github.com/wnzai/curtain)** — 看清并遮蔽计算机操控 Agent 在你 Mac 屏幕上看到的内容（Skydive / Claude Computer Use 本地审计与打码防护层）。
- **[Parachute](https://github.com/wnzai/parachute)** — 发给 AI 前在本地给隐私文本与截图自动打码，并扫描网页隐藏指令。
- **[PortaPlug](https://github.com/wnzai/portaplug)** — 把 OpenAI/Codex 插件无缝转换并运行到 Claude Code / Cursor / OpenCode。

### 致谢上游

- **[`anthropics/rattle`](https://github.com/anthropics/rattle)** — 感谢上游 Rattle 语言、编译器及 Apache-2.0 官方测试语料（`tests/first_programs`），让逐字节一致验证与回归基准得以公开复现。
- **Rust 与 WebAssembly 生态** — 感谢 `rustc`、`cargo` 与 `wasm-bindgen`，让同一份纯 Rust 内核同时驱动离线 CLI 与浏览器零上传 Playground。

社区友链 · [LINUX DO](https://linux.do/)

[更多工具 ↗](https://github.com/wnzai) · [PixelPatch](https://github.com/wnzai/pixelpatch) · [Kerf3D](https://github.com/wnzai/kerf3d)

## ⭐ Star History

<a href="https://www.star-history.com/?repos=wnzai%2Funrattle&type=date&legend=top-left">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&theme=dark&legend=top-left" />
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&legend=top-left" />
    <img alt="Star History Chart for wnzai/unrattle" src="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&legend=top-left" />
  </picture>
</a>

## 许可证

MIT，见 [LICENSE](LICENSE)。`tests/fixtures/official/` 中的上游样例保留其
Apache-2.0 许可证和 NOTICE。

---

<sub>独立开源项目，与 Anthropic 无隶属或背书关系。</sub>
