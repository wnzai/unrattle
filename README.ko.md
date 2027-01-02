<div align="center">

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · **한국어** · [Español](README.es.md) · [Deutsch](README.de.md) · [Français](README.fr.md)

<br />

<a href="https://unrattle.online/?lang=ko">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/banner-dark.svg" />
    <img src="docs/assets/banner-light.svg" width="100%" alt="UnRattle — Rattle 종속을 깨고 .rt와 BUILD.bazel을 표준 Rust Cargo 프로젝트로 밀리초 만에 변환" />
  </picture>
</a>

<br />

### **Anthropic의 Rattle이 코드를 `.rt`와 Bazel 안에 가둔다. UnRattle이 밀리초 만에 껍데기를 깨고 풀어 준다.**

**Bazel을 설치하지 않고 Anthropic Rattle 예제 코드를 실행하고 싶으신가요? GitHub 하위 디렉터리 링크를 붙여 넣으면 `cargo run` 가능한 표준 Rust 프로젝트를 얻을 수 있습니다 — 변환은 밀리초 단위(GitHub 다운로드 포함 약 1–2초, Cargo 컴파일 제외).**

**순수 Rust / WASM · 설치 불필요 · 업로드 없음 — 공식 `first_programs` `26/26 (100%)` 바이트 단위 일치, 업스트림 실행 프로그램 `84/97` 빌드 실패 `0`·출력 불일치 `0`, crate `690`개(`76,595`줄)를 `3.92 s` 만에 일괄 변환.**

`.rt` 파일, 폴더, ZIP 또는 GitHub URL을 넣으면 표준 `Cargo.toml` + `src/*.rs` + `MIGRATION.md`를 출력합니다. 형식 증명이나 `unsafe`는 정확한 `file:line`으로 짚어 내며, 절대 조용히 누락하지 않습니다.

[![Stars](https://img.shields.io/github/stars/wnzai/unrattle?style=for-the-badge&color=2563eb&labelColor=0b0b0e)](https://github.com/wnzai/unrattle) [![Release](https://img.shields.io/github/v/release/wnzai/unrattle?style=for-the-badge&color=2563eb&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/releases/latest) [![Downloads](https://img.shields.io/github/downloads/wnzai/unrattle/total?style=for-the-badge&color=0284c7&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/releases) [![License](https://img.shields.io/badge/License-MIT-10b981?style=for-the-badge&labelColor=0b0b0e)](LICENSE) [![Rust](https://img.shields.io/badge/Pure-Rust_%2F_WASM-1d4ed8?style=for-the-badge&logo=rust&logoColor=white&labelColor=0b0b0e)](src) [![Playground](https://img.shields.io/badge/Playground-Try_Online-0ea5e9?style=for-the-badge&logo=webassembly&logoColor=white&labelColor=0b0b0e)](https://unrattle.online/playground/) [![CI](https://img.shields.io/github/actions/workflow/status/wnzai/unrattle/ci.yml?branch=main&style=for-the-badge&label=CI&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/actions/workflows/ci.yml)

**[▶ 브라우저에서 바로 체험 (Playground)](https://unrattle.online/playground/)** &nbsp;·&nbsp; **[🌐 공식 사이트](https://unrattle.online/?lang=ko)** &nbsp;·&nbsp; **[📦 v0.6.33 릴리스](https://github.com/wnzai/unrattle/releases/tag/v0.6.33)** &nbsp;·&nbsp; **[⚡ 왜 UnRattle인가](#why-unrattle)**

**[설치 없이 체험 (중국 본토에서 더 빠름)](https://unrattle.pages.dev/playground/) · [첫 실행 및 보안 경고](docs/first-run.md)**

```sh
curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.33/scripts/install.sh | sh -s -- v0.6.33
export PATH="$HOME/.local/bin:$PATH"
unrattle https://github.com/anthropics/rattle/tree/main/rattle/tests/first_programs/word_frequency --run
```

<sub><code>~/.local/bin</code>에 설치됩니다. 계속 적용하려면 <code>export PATH="$HOME/.local/bin:$PATH"</code>를 셸 설정 파일(예: <code>~/.zshrc</code> 또는 <code>~/.bashrc</code>)에 추가하세요.</sub>

[왜 UnRattle인가](#why-unrattle) · [빠른 시작](#빠른-시작) · [온라인 실습](#온라인-실습) · [측정 결과](#측정-결과) · [지원 목록](docs/support-matrix.md) · [마이그레이션 가이드](docs/migration-guide.md) · [Android APK](android/README.md) · [자주 묻는 질문](#자주-묻는-질문-faq)

<br />

<a href="https://unrattle.online/playground/?lang=ko&example=word_frequency">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/demo-dark.gif" />
    <img src="docs/assets/demo-light.gif" width="960" alt="UnRattle 실시간 변환 스테이지: 스캔 광대가 .rt와 BUILD.bazel을 한 줄씩 표준 Rust Cargo.toml + src/*.rs로 바꾸고 우상단에 실시간 카운터와 strict 모드 file:line 차단을 표시" />
  </picture>
</a>
<br />
<sub><a href="https://unrattle.online/?lang=ko">unrattle.online</a> 라이브 변환 스테이지 녹화: <b>Word Frequency</b>는 <code>#![dialect(Rust)]</code>와 <code>BUILD.bazel</code>을 벗기고 바이트 단위로 일치, <b>Nested Crate</b>는 Cargo path 의존성으로, <b>Proof Blocker</b>는 strict 모드에서 <code>contract.rt</code> 3·5행을 정확히 짚습니다. 클릭해 WASM에서 바로 시험하세요.</sub>

</div>

### 🤖 AI 에이전트에게 한 문장으로 설치

Claude Code, Codex 등 코딩 에이전트에 그대로 붙여 넣으세요:

```text
https://github.com/wnzai/unrattle 의 공식 GitHub 릴리스에서 UnRattle을 설치하고(SHA-256을 검증하는 scripts/install.sh 실행), 현재 Rattle 디렉터리를 strict 모드로 같은 위치의 새 Cargo 프로젝트로 변환해 줘. 코드는 실행하지 말고 MIGRATION.md를 요약해 줘.
```

## 재현 가능한 예제: `word_frequency` (`.rt` → Cargo ZIP) 및 줄 번호 차단 위치

1. **브라우저에서 바로 체험(설치 없음):** [Playground에서 `word_frequency` 열기](https://unrattle.online/playground/?lang=ko&example=word_frequency) → 생성된 Rust, `MIGRATION.md`, `Cargo.toml`을 확인하고 **Download Cargo ZIP**을 내려받아 압축 해제 후 `cargo run --offline`을 실행하세요.
2. **또는 CLI로 상류 파일을 직접 실행**([`anthropics/rattle`](https://github.com/anthropics/rattle) `@3237c14`):

```sh
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

검증된 출력(상류 [`expected.txt`](tests/fixtures/official/first_programs/word_frequency/expected.txt)와 바이트 단위 일치; 아래는 앞 4줄 요약 발췌이며 이어서 상위 5개 단어 빈도 히스토그램과 `Used only once` 줄이 출력됩니다):

```text
Words: 31
Sentences: 4
Average word length: 3.94
Longest word: lighthouse
...
```

3. **인식된 증명이나 검증 속성이 있으면 UnRattle은 중단하고 차단 줄 번호를 표시합니다**(엄격 모드에서는 파일을 쓰지 않으며 `MIGRATION.md`에 인식된 차단 항목을 기록합니다):

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-blocker-dark.png" />
    <img src="docs/assets/playground-blocker-light.png" width="960" alt="배포된 UnRattle Playground에서 contract.rt 3번 줄 (#[total])과 5번 줄 (ensures) 차단 항목 강조" />
  </picture>
  <br />
  <sub>배포된 v0.6.10 Playground의 <code>rejected/contract</code>(엄격 모드): 3번 줄과 5번 줄을 차단 위치로 강조하며 파일을 생성하지 않습니다.</sub>
</div>

```text
contract.rt:3: Unsupported Rattle attribute "#[total]"; Rust cannot enforce its verification obligations. [rejected]
contract.rt:5: ensures clause needs migration because strict conversion cannot preserve formal contracts: "result ≡ specs.larger x y" [rejected]
```

> **증명은 이전되지 않습니다.** 생성된 Rust에는 Rattle의 형식적 보장이 전혀 남지 않습니다. AnTT 파일, ghost 문법, 검증 속성, 복잡한 증명은 직접 이전해야 하며, UnRattle은 인식된 차단 항목을 파일·줄 번호·사유로 보고합니다.

**[v0.6.33 CLI](https://github.com/wnzai/unrattle/releases/tag/v0.6.33) · [공식 사이트](https://unrattle.online/?lang=ko) ([GitHub Pages 미러](https://wnzai.github.io/unrattle/?lang=ko)) · [저장소 / ZIP 가져오기](docs/repository-import.md) · [Android APK (정식 서명)](android/README.md) · [빠른 시작](#빠른-시작) · [설치](docs/installation.md) · [지원 목록](docs/support-matrix.md) · [측정 결과](#측정-결과) · [오프라인 데모](demo/index.html) · [변경 기록](CHANGELOG.md) · [토론](https://github.com/wnzai/unrattle/discussions)** · [pages.dev 미러 (중국 본토에서 더 빠름)](https://unrattle.pages.dev/playground/)

## `unrattle <target>` · v0.6.33

`--out`을 생략하면 같은 위치에 새 폴더를 만듭니다(`hello` → `hello-rs`, `foo.rt` → `foo-rs`). URL은 현재 디렉터리 아래에 저장합니다. 이미 있으면 `--out`으로 다른 경로를 지정하세요. 변환 후 `--check`로 컴파일을 검사하거나 `--run`으로 실행합니다. Cargo 실패 시 프로젝트를 남기고 1을 반환합니다. 둘 다 `--audit`과 함께 쓸 수 없습니다.

```sh
unrattle new hello
unrattle hello --run
unrattle hello --check --out hello-checked
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

> **신뢰하는 코드만 검사하고 실행하세요. Cargo는 샌드박스 없이 오프라인으로 실행됩니다.** 로컬 파일은 브라우저 안에서만 처리됩니다. GitHub에서 가져올 때만 api.github.com + raw.githubusercontent.com에 연결합니다.

- CLI · `curl` · HTTPS · `/tree/<ref>/<dir>`(GitHub API + `raw.githubusercontent.com` 온디맨드 가져오기 · 익명 시간당 60회, `GITHUB_TOKEN`으로 상향) · 저장소 루트 `github.com/<owner>/<repo>`(`codeload.github.com` ZIP, ≤ 256 MiB) · `blob`/`raw` `.rt`(≤ 1 MiB)
- WebAssembly · UTF-8 · ≤ 256 × (`.rt`, `.rs`, `.antt`, `BUILD.bazel`) · ≤ 1 MiB
- `word_frequency` → `Words: 31` · `Sentences: 4` · `Average word length: 3.94`
- [`modules`](tests/fixtures/samples/modules) → ZIP → `cargo run --offline` → `total: 7.14`

## 온라인 실습

[온라인 편집기](https://unrattle.online/playground/?lang=ko)에서는 CLI와 같은 변환기를 WebAssembly로 실행합니다. Rattle을 붙여 넣으면 Rust, `MIGRATION.md`, 거부된 줄을 즉시 확인하고 Cargo 프로젝트를 `.zip`으로 받을 수 있습니다. 코드는 업로드되지 않습니다.

왼쪽 Rattle 코드를 편집하면 오른쪽 Rust, `MIGRATION.md`, `Cargo.toml`이 갱신되고 거부된 줄이 강조됩니다. CLI와 같은 `unrattle::project::migrate`(`wasm/`)를 사용합니다. 세 모드에서 예제 14개, 원본 `first_programs` 6개, 거부 사례 5개를 실행하고 URL 프래그먼트로 코드를 공유할 수 있습니다. 8개 언어를 지원하며 브라우저 언어와 시스템 테마를 따릅니다. 메뉴나 `?lang=ko`로 선택한 언어를 기억합니다.

**Apple M5 · Chrome (headless) · WebAssembly**

- macOS arm64(Rust 1.88, Binaryen 134) · `unrattle_wasm_bg.wasm` · 804,409 B → **313 KB** (313,402 B, gzip -9, 1 KB = 1,000 B) + 2,776 B JS
- `rattle/library/std` · 76,975 LOC · 1.61 s · **21.0 ms / 1,000 LOC** (CLI 30.2 ms)
- 세 모드 모두 보고서, `Cargo.toml`, 소스가 CLI와 바이트 단위로 일치했습니다. CI의 전체 테스트 입력에서 213/213회, 원본 크레이트 690개에서 2,070/2,070회입니다.

### 재현 방법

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

## 왜 UnRattle인가?

공식 [`anthropics/rattle`](https://github.com/anthropics/rattle)은 `x86_64-linux`와 Bazel을 대상으로 하며, PR #1704 같은 커뮤니티 멀티플랫폼 포팅도 OS 계층의 미증명 한계를 명시합니다. 지원 범위의 `#![dialect(Rust)]` 코드에 대해 UnRattle은 표준 Rust Cargo 프로젝트로의 로컬 변환을 제공합니다(구문 검사만 수행하며 `cargo` 빌드·테스트 필요, 증명은 이전되지 않음):

| 비교 항목 | Rattle / Bazel 유지 | 수동 재작성 | **UnRattle (WASM + CLI + Android)** |
| --- | --- | --- | --- |
| **대상 플랫폼** | 공식 `x86_64-linux` 전용(커뮤니티 포팅 일부 미증명) | 모든 Rust 타깃 | **macOS / Linux / Windows / ARM64용 표준 Cargo 프로젝트** |
| **설치 항목** | Bazel + Rattle 저장소 + C++/Rust 빌드 툴체인 | 에디터 + 수동 포팅 | **브라우저 무설치(WASM)** · 또는 **오프라인 단일 CLI** |
| **다운로드 크기** | Bazel 바이너리 + Rattle 전체 소스 + 빌드 캐시 | 해당 없음 | **313 KB** gzip WASM · **871 KB** macOS CLI · **999 KB** Linux CLI · **518 KB** APK |
| **변환 속도** | 환경 구성 + Bazel 콜드 빌드(수 분) | 수작업 수 시간~수일 | **3.92 s**에 **crate 690개(76,595줄)** · WASM **21.0 ms / 1,000줄** |
| **공식 `first_programs`** | Rattle 전용 툴체인 | 수동 회귀 테스트 | **26/26 (100%)** 실행 가능한 표준 Rust 직접 변환 · **바이트 단위 일치** |
| **업스트림 실행 코퍼스** | Rattle 전용 툴체인 | 누락 위험 | **84/97** 바이트 일치 · 빌드 실패 **0** · 출력 오차 **0** |
| **증명 및 `unsafe` 안전성** | Rattle 내부 검증 | 조용히 누락 위험 | **정확한 `file:line` 차단 보고** — strict 모드는 아무것도 쓰지 않음 |
| **프라이버시·오프라인** | 로컬 툴체인 | 로컬 | **업로드 0 B** · 100% 로컬 WASM, 오프라인 CLI 및 오프라인 APK |
| **종속성 및 이식성** | `.rt` + `BUILD.bazel` 고정 | 표준 Cargo 구성 | **표준 `Cargo.toml` + `src/*.rs` ZIP 원클릭 내보내기** — 어디서나 실행 |

<sub>모든 수치는 실측·재현 가능: 업스트림 벤치마크는(<code>anthropics/rattle@3237c14</code>)에 <code>sh scripts/measure-upstream.sh</code>로 측정, 릴리스 크기는 <code>gh release view v0.6.33</code>, WASM gzip 크기는 <code>sh scripts/build-wasm.sh</code>로 확인할 수 있습니다.</sub>

<a id="quick-start"></a>

## 빠른 시작

생성한 프로젝트를 빌드하려면 `cargo`와 Rust 1.88 이상이 필요합니다. [rustup](https://rustup.rs)

**1. 설치**

변환기는 별도 의존성이 없는 단일 실행 파일입니다. Linux x86_64 및 Apple Silicon Mac에서는 아래 스크립트가 SHA-256을 확인하고 `~/.local/bin`에 설치합니다.

```sh
curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.33/scripts/install.sh | sh -s -- v0.6.33
export PATH="$HOME/.local/bin:$PATH"
unrattle --version
```

Windows 설치 및 SHA-256 검증 방법은 [설치 가이드](docs/installation.md)를 참고하세요.

**2. `unrattle new`**

예제를 만들거나 `src/main.rt` 또는 `src/lib.rt`가 있는 기존 크레이트를 사용하세요. v0.6.33에는 `unrattle new` 명령과 마이그레이션 오류 수정이 포함됩니다. [소스에서 빌드](docs/installation.md#install-from-source)

```sh
unrattle new hello
```

**3. `unrattle convert`**

```sh
unrattle convert hello --out hello-rs
cd hello-rs && cargo run
```

변환이 차단되면 파일을 쓰지 않고 문제마다 `file:line: reason [rejected]`를 표시합니다. 종료 코드는 성공 시 0, 차단 시 1, 사용법 또는 입출력 오류 시 2입니다. `--out`은 입력 외부의 새 디렉터리 또는 빈 디렉터리여야 합니다. 기존 파일은 덮어쓰지 않습니다.

## 세 가지 모드

| 명령 | 결과 |
| --- | --- |
| `unrattle convert <file-or-dir> --out <dir>` (strict, 기본값) | 모든 입력을 변환할 수 있을 때만 Cargo 프로젝트와 `MIGRATION.md`를 씁니다. 문제가 있으면 표준 오류로 보고하고 파일을 쓰지 않은 채 0이 아닌 값으로 종료합니다. |
| `unrattle convert <file-or-dir> --out <dir> --checked` | 엄격 모드에 더해 지원되는 부호 없는 정수의 동등성 계약을 런타임 단언문으로 변환합니다. 실제 호출에만 적용되며 릴리스 빌드에서도 유효합니다. |
| `unrattle convert <file-or-dir> --out <dir> --audit` | 엄격 모드 기준으로 문제를 포함한 `MIGRATION.md`만 쓰고 감사가 끝나면 `0`을 반환합니다. |
| `unrattle new <dir>` | 예제를 만들거나 `src/main.rt` 또는 `src/lib.rt`가 있는 기존 크레이트를 사용하세요. |
| `unrattle --help`, `unrattle --version` | 도움말과 버전 |

검사는 일반 독립 함수에만 적용됩니다. 단순 부호 없는 정수 매개변수의 `requires { x ≡ 7 }`, 반환형이 부호 없는 정수이고 본문이 정수 리터럴 또는 식별자 하나인 함수의 `ensures { result ≡ 7 }`를 지원합니다. 상수는 해당 형식의 범위 안에 있어야 하며 `≡` 양쪽에 공백이 필요합니다. 다른 계약은 변환을 차단합니다.

## 입력과 출력

Rust 방언의 일부만 지원합니다. 각 `.rt` 파일에 `#![dialect(Rust)]`를 선언해야 합니다. (`.rt` / `.rs`)

루트 또는 `src/`에 `main.rt`, `lib.rt`, `main.rs`, `lib.rs` 중 하나를 둡니다. 두 위치 중 한 곳의 최상위 소스가 하나뿐이면 임의의 이름을 쓸 수 있습니다. 최상위에 `main`이 있으면 실행 파일, 없으면 라이브러리가 됩니다. Cargo 대상은 프로젝트 상대 경로를, 모듈은 소스 상대 경로를 사용하며 `.rt`를 `.rs`로 바꿉니다. 패키지 이름은 디렉터리 이름을 쓰고 유효하지 않으면 `migrated-rattle`을 씁니다.

단일 파일은 독립 대상이므로 `mod name;`이 있으면 거부됩니다. 크레이트 디렉터리를 지정하고 대응하는 `name.rt`, `name.rs` 또는 `name/mod.*`를 준비하세요. 소스 심볼릭 링크를 따라가며 디렉터리 전체에서 AnTT 파일을 찾습니다. 단일 파일 입력은 해당 파일만 검사합니다.

`name/src/lib.rs` 같은 중첩 라이브러리는 의존성으로 변환하지 않으며 `name::item` 참조는 거부합니다. 입력 옆의 `BUILD.bazel`에 다음 설정이 있으면 프로그램 의미가 달라지므로 거부합니다.

`crate_edition` · `crate_features` · `crate_env` · `debug_assertions`

다음 파일을 출력합니다. 개발 및 릴리스 빌드 모두 오버플로를 검사하고 패닉 발생 시 중단합니다.

`Cargo.toml` · `src/…` · `MIGRATION.md`

```toml
[profile.dev]
overflow-checks = true
panic = "abort"

[profile.release]
overflow-checks = true
panic = "abort"
```

보고서에는 유지한 속성, 변환한 방언 표식과 단언문, 거부한 구문을 입력 상대 경로, 줄, 사유와 함께 기록합니다. 다음은 엄격 모드 예입니다. · `tests/fixtures/contracts.rt`

```text
contracts.rt:1: #![dialect(Rust)] removed; edition is set in Cargo.toml. [lowered]
contracts.rt:4: requires clause needs migration because strict conversion cannot preserve formal contracts: "x ≡ 7" [rejected]
```

## 수동 마이그레이션이 필요한 부분

- 증명은 이전되지 않습니다. 생성된 Rust에는 Rattle의 형식적 보장이 없습니다. 검사 모드는 특정 형태의 계약만 런타임 단언문으로 바꾸며 실제 호출에만 적용합니다.
- AnTT 파일과 복잡한 증명은 직접 이전해야 합니다. 파일, 줄, 사유만 보고합니다.
- 고스트 구문, `#[total]` 같은 검증 속성, unsafe 코드, `main`의 숫자 종료 코드도 보고만 합니다.
- 출력은 구문만 검사합니다. 대상 환경에서 빌드하고 테스트한 뒤 의존성, 매크로, 모듈 해석 및 표준 라이브러리 차이를 확인하세요.

## 오프라인 테스트

Rust 1.88 이상이 필요합니다. 의존성이 포함되어 오프라인으로 빌드할 수 있습니다. 의존성은 `vendor/`에 포함되며 `.cargo/config.toml`이 crates.io 대신 이 경로를 사용합니다. `tests/cli.rs`의 통합 테스트 18개는 오프라인으로 생성물을 빌드하고 실행합니다. 수정하지 않은 원본 26개와 영역별 예제 14개의 표준 출력을 `expected.txt`와 바이트 단위로 비교하고 거부 입력 10개에서 줄과 사유, 출력 파일이 없음을 확인합니다. 도움말, 버전, 사용 오류, 종료 코드, `new`, 덮어쓰기 방지도 검사합니다.

```sh
cargo fmt --check
cargo test --offline --locked -- --nocapture
```

[CI](.github/workflows/ci.yml) · [26/26 first_programs](tests/fixtures/official/README.md) · [12 · UnRattle 예제](tests/fixtures/samples) · [10 · 거부되는 예제](tests/fixtures/rejected) · [지원 목록](docs/support-matrix.md)

<a id="upstream-measurements"></a>

## 측정 결과

Apple M5 · release · [anthropics/rattle](https://github.com/anthropics/rattle) · `3237c1496bb7566637d2bacf51c67d8c984d4e56`

`rattle/tests` + `rattle/examples` · `src/main.*` / `src/lib.*`

| 측정 대상 | 결과 |
| --- | --- |
| 공식 입문 프로그램(`tests/first_programs`, 26개) | **26/26 (100%)** 실행 가능한 표준 Rust로 직접 변환 및 원본 `expected.txt`와 바이트 단위 출력 일치(**0** 빌드 실패, **0** 출력 오류) |
| `expected.txt`와 `src/`가 있는 실행 가능 프로그램 전체(97개) | **84/97 (86%)** 변환 성공 및 바이트 단위 출력 일치, **0** 빌드 실패, **0** 출력 편차; 나머지 **13개**는 형식적 증명·`unsafe`·Rattle 전용 비-Rust 의미를 포함해 파일과 줄 번호로 선제 차단 |
| 전체 크레이트 디렉터리(`src/main.*` / `src/lib.*`, 690개) | **201/690 (29%)** 엄격 모드 통과; 나머지 대부분은 형식적 계약과 증명이 포함된 일반 Rattle 크레이트 |

차단된 13개 프로그램 모두 깨진 Rust를 조용히 출력하지 않고 정확한 파일과 줄 번호로 차단합니다(예: `language/futures/many_awaits`는 `src/main.rs:41`에서 조기 차단, `language/hidden/stores`는 `src/main.rs:56`에서 차단).

- CLI · 690 crates · 76,595 LOC · **3.92 s** · 51.2 ms / 1,000 LOC (프로세스 시작 포함)
- CLI · `rattle/library/std` · audit · 76,975 LOC · 2.33 s · 30.2 ms / 1,000 LOC

```sh
git clone https://github.com/anthropics/rattle.git /tmp/rattle
cargo build --release --offline --locked
sh scripts/measure-upstream.sh /tmp/rattle target/release/unrattle
```

[설치](docs/installation.md) · [구조](docs/architecture.md) · [지원 목록](docs/support-matrix.md) · [마이그레이션 가이드](docs/migration-guide.md) · [Pages](site/README.md)

## [웹사이트](https://unrattle.online/?lang=ko) · [오프라인 데모](demo/index.html)

웹사이트는 동일 출처의 리소스만 불러옵니다. 오프라인 데모는 디스크에서 바로 열 수 있는 정적 페이지이며 `tests/fixtures/`와 실제 출력 결과를 사용합니다. 실시간 변환은 하지 않습니다. 미리 보기, Pages 배포, 로고, 터미널 영상과 공유 이미지 생성 방법은 아래를 참고하세요.

[site/index.html](site/index.html) · [1280×640 · docs/assets/](docs/assets/) · [scripts/brand/](scripts/brand/) · [site/README.md](site/README.md#brand-assets)

## 자주 묻는 질문 (FAQ)

<details>
<summary><strong>내 코드가 외부 서버로 업로드되나요?</strong></summary>

아니요. 네이티브 CLI와 브라우저 Playground 모두 100% 로컬에서 실행됩니다. Playground는 동일한 Rust 변환 엔진을 WebAssembly로 컴파일해 브라우저 안에서 직접 실행합니다. 공개 GitHub URL 가져오기를 직접 요청할 때만 `api.github.com`과 `raw.githubusercontent.com`에 접속합니다.

</details>

<details>
<summary><strong>형식적 증명, 계약(<code>requires</code> / <code>ensures</code>), <code>unsafe</code>가 포함된 <code>.rt</code> 파일은 어떻게 처리되나요?</strong></summary>

UnRattle은 증명을 조용히 버리거나 불완전한 Rust를 출력하지 않습니다. 기본 `strict` 모드에서는 형식적 계약, Rattle 검증 속성(예: `#[total]`), `.antt` 증명 파일, ghost 문법, `unsafe` 블록이 발견되면 정확한 `file:line` 진단을 보고하고 파일을 전혀 쓰지 않습니다. 전체 목록을 보려면 `--audit`(`MIGRATION.md`), 지원되는 부호 없는 정수 등식 계약을 런타임 단언으로 낮추려면 `--checked`를 사용하세요.

</details>

<details>
<summary><strong>생성된 Rust Cargo 프로젝트를 오프라인 환경에서 바로 빌드·실행할 수 있나요?</strong></summary>

네. UnRattle은 Bazel이나 Rattle 런타임 종속성 없이 표준 `Cargo.toml`(오버플로 검사 및 panic abort 활성화)과 `src/*.rs`를 생성합니다. 표준 라이브러리 기반 프로젝트는 `cargo run --offline`으로 바로 컴파일·실행됩니다.

</details>

<details>
<summary><strong>브라우저 Playground(WASM)와 CLI의 변환 결과가 완전히 동일한가요?</strong></summary>

네, 바이트 단위로 완전히 동일합니다. 둘 다 같은 Rust 코어 크레이트에서 빌드되며, CI가 전체 픽스처 코퍼스에 대해 `wasm/tests/parity.mjs`로 WASM과 네이티브 CLI의 바이트 동등성을 지속적으로 검증합니다.

</details>

<details>
<summary><strong>UnRattle이 기존 파일을 덮어쓸 가능성이 있나요?</strong></summary>

없습니다. `--out`은 입력 디렉터리 외부의 새 디렉터리나 빈 디렉터리여야 하며, `strict` 또는 `checked` 모드에서 차단 항목이 하나라도 있으면 부분 파일을 쓰지 않고 0이 아닌 코드로 종료합니다.

</details>

## 문서 안내

| 문서 | 설명 |
| --- | --- |
| [아키텍처](docs/architecture.md) | 변환기 파이프라인, 크레이트 구조 및 설계 원칙 |
| [지원 매트릭스](docs/support-matrix.md) | 지원 문법, 공식 예제 및 의도적 차단 항목 |
| [마이그레이션 가이드](docs/migration-guide.md) | 차단된 Rattle 문법을 표준 Rust로 이전하는 방법 |
| [설치 및 릴리스](docs/installation.md) | 오프라인 소스 빌드, 사전 빌드 바이너리 및 SHA-256 검증 |
| [저장소 가져오기](docs/repository-import.md) | 로컬 폴더, ZIP 아카이브 및 공개 GitHub 저장소 가져오기 |
| [웹사이트 & Playground](site/README.md) | 로컬 미리보기, GitHub Pages 배포 및 브랜드 자산 |
| [변경 이력](CHANGELOG.md) | 버전별 릴리스 노트와 주요 변경 사항 |
| [보안 정책](SECURITY.md) | 오프라인 보장 범위 및 취약점 제보 절차 |

## 기여 및 커뮤니티

PR을 언제나 환영합니다. 업스트림 Rattle 문법 예제 추가, 변환 회귀 테스트, 버그 수정, 다국어 문서 및 UI 번역 등 자유롭게 참여해 주세요. 자세한 지침은 [CONTRIBUTING.md](CONTRIBUTING.md)를 참고하세요.

PR을 열기 전에 로컬에서 아래 검증 명령을 실행해 주세요:

```sh
cargo fmt --check && cargo test --locked
```

- 질문 및 아이디어: [GitHub Discussions](https://github.com/wnzai/unrattle/discussions)
- 버그 제보 및 기능 요청: [GitHub Issues](https://github.com/wnzai/unrattle/issues)

## 관련 프로젝트 및 감사의 글

### `@wnzai`의 더 많은 프로젝트

- **[Magpie-Rust](https://github.com/wnzai/magpie-rust)** — Claude Code / Codex / OpenCode용 초경량 순수 Rust 로컬 게이트웨이(양방향 프로토콜 브리지 + 예산 루프 방지 + 모바일 원탭 긴급 차단).
- **[Curtain](https://github.com/wnzai/curtain)** — 컴퓨터 제어 에이전트가 Mac 화면에서 보는 내용을 투명하게 확인하고 가려 주는 로컬 감사·마스킹 레이어(Skydive / Claude Computer Use 대응).
- **[Parachute](https://github.com/wnzai/parachute)** — AI로 전송하기 전에 민감한 텍스트와 스크린샷을 로컬에서 자동 마스킹하고 웹 페이지의 숨겨진 프롬프트 인젝션을 탐지.
- **[PortaPlug](https://github.com/wnzai/portaplug)** — OpenAI/Codex 플러그인을 Claude Code, Cursor, OpenCode에서 매끄럽게 변환하고 실행.

### 업스트림 감사 (Acknowledgments)

- **[`anthropics/rattle`](https://github.com/anthropics/rattle)** — 바이트 단위 검증과 업스트림 벤치마크에 사용된 Rattle 언어·컴파일러·Apache-2.0 공식 테스트 코퍼스(`tests/first_programs`).
- **Rust & WebAssembly 생태계** — 단일 순수 Rust 크레이트로 오프라인 CLI와 로컬 WASM을 구동하는 `rustc`, `cargo`, `wasm-bindgen`.

커뮤니티 · [LINUX DO](https://linux.do/)

[다른 도구 ↗](https://github.com/wnzai) · [PixelPatch](https://github.com/wnzai/pixelpatch) · [Kerf3D](https://github.com/wnzai/kerf3d)

## ⭐ Star History

<a href="https://www.star-history.com/?repos=wnzai%2Funrattle&type=date&legend=top-left">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&theme=dark&legend=top-left" />
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&legend=top-left" />
    <img alt="Star History Chart for wnzai/unrattle" src="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&legend=top-left" />
  </picture>
</a>

## 라이선스

UnRattle은 MIT 라이선스이며 원본 테스트 데이터에는 Apache-2.0이 유지됩니다. [MIT](LICENSE) · [Apache-2.0](tests/fixtures/official/)

---

<sub>독립 오픈 소스 프로젝트이며 Anthropic과 제휴하거나 승인받지 않았습니다.</sub>
