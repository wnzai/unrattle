<div align="center">

<img src="docs/assets/logo-mark.svg" width="64" height="64" alt="UnRattle" />

# UnRattle

Anthropic의 Rattle 언어(`.rt`, [`anthropics/rattle`](https://github.com/anthropics/rattle), `#![dialect(Rust)]`)를 실행 가능한 표준 Rust Cargo 프로젝트로 변환하고, 인식된 차단 항목을 파일과 줄 번호로 표시합니다.

### **[▶ 브라우저에서 `word_frequency` 체험 (WASM)](https://unrattle.online/playground/?lang=ko&example=word_frequency)** · **[🌐 공식 웹사이트](https://unrattle.online/?lang=ko)**

**26/26 (100%)** 공식 입문 프로그램([`anthropics/rattle`](https://github.com/anthropics/rattle) `tests/first_programs`)을 실행 가능한 표준 Rust로 직접 변환해 바이트 단위 출력 일치 · **0** 컴파일 실패 · **0** 출력 오류 · **3.92 s** 만에 690개 크레이트(76,595줄) 스캔·변환([세부 정보](#측정-결과)) · **증명은 이전되지 않습니다.**

[![Release](https://img.shields.io/badge/release-v0.6.0-blue?style=flat-square)](https://github.com/wnzai/unrattle/releases/tag/v0.6.0)
[![GitHub Stars](https://img.shields.io/github/stars/wnzai/unrattle?style=flat-square)](https://github.com/wnzai/unrattle/stargazers)
[![CI](https://img.shields.io/github/actions/workflow/status/wnzai/unrattle/ci.yml?label=CI&style=flat-square)](https://github.com/wnzai/unrattle/actions/workflows/ci.yml)
[![WASM](https://img.shields.io/badge/WASM-315_KB_gzip-7356c5?style=flat-square)](wasm)
[![License](https://img.shields.io/badge/license-MIT-287d68?style=flat-square)](LICENSE)

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · **한국어** · [Español](README.es.md) · [Deutsch](README.de.md) · [Français](README.fr.md)

<a href="https://unrattle.online/playground/?lang=ko&example=word_frequency">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-wordfreq-dark.png" />
    <img src="docs/assets/playground-wordfreq-light.png" width="1000" alt="배포된 UnRattle WebAssembly Playground에서 상류 anthropics/rattle word_frequency (.rt)를 표준 Rust로 변환하고 Cargo ZIP 다운로드" />
  </picture>
</a>
<br />
<sub>배포된 v0.6.0 Playground 실제 화면(브라우저 로컬 WebAssembly, 업로드 없음): 상류 <code>word_frequency/src/main.rt</code>를 표준 Rust + Cargo ZIP으로 변환합니다. 클릭하면 이 예제로 바로 이동합니다.</sub>

</div>

## 왜 UnRattle인가

Anthropic의 Rattle이 빠르게 주목받고 있지만, 기존 Rattle 프로젝트는 Bazel과 `.rt` 방언에 강하게 묶여 있어 일반 Rust / Cargo 워크플로에서 시험하거나 배포하기 어렵습니다. UnRattle은 종속성 없는 표준 Rust 전환 경로를 제공합니다.

- **설치 없는 브라우저 WASM 체험(업로드 0):** 브라우저에서 `.rt` 코드를 붙여 넣거나 폴더 / ZIP을 드래그하거나 공개 GitHub URL을 불러와 바로 실행 가능한 Cargo ZIP을 내보낼 수 있습니다(100% 로컬 처리).
- **오프라인 단일 바이너리 CLI:** Rattle 컴파일러나 Bazel 없이 오프라인에서 단일 파일, 크레이트 디렉터리, GitHub URL을 변환하고 `--check` / `--run`으로 즉시 검증합니다.
- **제로 락인 · 조용한 오변환 없음:** 표준 Rust Cargo 프로젝트(`Cargo.toml`, `src/*.rs`, `MIGRATION.md`)를 원클릭으로 생성합니다. Rust가 보존할 수 없는 증명이나 비-Rust 구문은 절대 조용히 망가뜨리지 않고 정확한 `파일:줄` 진단으로 차단합니다.

### 비교표

| 비교 항목 | Rattle / Bazel 유지 | 수동 한 줄씩 재작성 | UnRattle(브라우저 WASM + CLI + Android) |
| --- | --- | --- | --- |
| 설치 없는 브라우저 체험 | Bazel + Rattle 환경 구성 필요 | 없음 | 브라우저 로컬 WASM 즉시 실행(업로드 0) |
| 변환 속도 | 해당 없음 | 수작업 수 시간~수일 | **3.92 s** 만에 690개 크레이트(76,595줄) 스캔·변환 |
| 바이트 단위 실측 검증 | Rattle 툴체인 한정 | 수동 테스트 필요 | 공식 `first_programs` **26/26 (100%)** · 빌드/출력 오류 **0** |
| 줄 번호 차단 보고 | 없음 | 수동 검토 시 누락 위험 | 정확한 `파일:줄` 보고, 엄격 모드 차단 시 파일 미생성 |
| 프라이버시·오프라인 | 로컬 툴체인 | 로컬 | 100% 로컬 WASM, 오프라인 단일 바이너리 CLI, 오프라인 Android APK |
| 제로 락인 내보내기 | `.rt` + Bazel 종속 | 표준 Cargo 프로젝트 | 원클릭 표준 Rust Cargo 프로젝트 / `.zip` 내보내기 |

### 동작 흐름

```mermaid
flowchart LR
    A[".rt / GitHub 저장소 / ZIP"] --> B["UnRattle (WASM 또는 CLI)"]
    B --> C{"엄격 검증"}
    C -->|"통과"| D["표준 Rust Cargo 프로젝트"]
    C -->|"차단"| E["정확한 줄 번호 MIGRATION.md (파일 미생성)"]
```

## 재현 가능한 예제: `word_frequency` (`.rt` → Cargo ZIP) 및 줄 번호 차단 위치

1. **브라우저에서 바로 체험(설치 없음):** [Playground에서 `word_frequency` 열기](https://unrattle.online/playground/?lang=ko&example=word_frequency) → 생성된 Rust, `MIGRATION.md`, `Cargo.toml`을 확인하고 **Download Cargo ZIP**을 내려받아 압축 해제 후 `cargo run --offline`을 실행하세요.
2. **또는 CLI로 상류 파일을 직접 실행**([`anthropics/rattle`](https://github.com/anthropics/rattle) `@3237c14`):

```sh
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

검증된 출력(상류 [`expected.txt`](tests/fixtures/official/first_programs/word_frequency/expected.txt)와 바이트 단위 일치):

```text
Words: 31
Sentences: 4
Average word length: 3.94
Longest word: lighthouse
```

3. **인식된 증명이나 검증 속성이 있으면 UnRattle은 중단하고 차단 줄 번호를 표시합니다**(엄격 모드에서는 파일을 쓰지 않으며 `MIGRATION.md`에 인식된 차단 항목을 기록합니다):

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-blocker-dark.png" />
    <img src="docs/assets/playground-blocker-light.png" width="960" alt="배포된 UnRattle Playground에서 contract.rt 3번 줄 (#[total])과 5번 줄 (ensures) 차단 항목 강조" />
  </picture>
  <br />
  <sub>배포된 v0.6.0 Playground의 <code>rejected/contract</code>(엄격 모드): 3번 줄과 5번 줄을 차단 위치로 강조하며 파일을 생성하지 않습니다.</sub>
</div>

```text
contract.rt:3: Unsupported Rattle attribute "#[total]"; Rust cannot enforce its verification obligations. [rejected]
contract.rt:5: ensures requires migration because strict conversion cannot preserve formal contracts: "result ≡ specs.larger x y" [rejected]
```

> **증명은 이전되지 않습니다.** 생성된 Rust에는 Rattle의 형식적 보장이 전혀 남지 않습니다. AnTT 파일, ghost 문법, 검증 속성, 복잡한 증명은 직접 이전해야 하며, UnRattle은 인식된 차단 항목을 파일·줄 번호·사유로 보고합니다.

**[v0.6.0 CLI](https://github.com/wnzai/unrattle/releases/tag/v0.6.0) · [공식 사이트](https://unrattle.online/?lang=ko) ([GitHub Pages 미러](https://wnzai.github.io/unrattle/?lang=ko)) · [저장소 / ZIP 가져오기](docs/repository-import.md) · [Android APK (정식 서명)](android/README.md) · [빠른 시작](#빠른-시작) · [설치](docs/installation.md) · [지원 목록](docs/support-matrix.md) · [측정 결과](#측정-결과) · [오프라인 데모](demo/index.html) · [변경 기록](CHANGELOG.md) · [토론](https://github.com/wnzai/unrattle/discussions)**

### 한 문장으로 AI 에이전트에 설치 요청하기 (Claude Code · Codex)

> 공식 [GitHub](https://github.com/wnzai/unrattle/releases/tag/v0.6.0) 릴리스의 체크섬을 확인하고 UnRattle을 설치한 뒤 현재 Rattle 폴더를 엄격 모드로 같은 상위 폴더의 새 Cargo 프로젝트로 변환하고 실행 없이 MIGRATION.md를 요약해 주세요.

## `unrattle <target>` · v0.6.0

`--out`을 생략하면 같은 위치에 새 폴더를 만듭니다(`hello` → `hello-rs`, `foo.rt` → `foo-rs`). URL은 현재 디렉터리 아래에 저장합니다. 이미 있으면 `--out`으로 다른 경로를 지정하세요. 변환 후 `--check`로 컴파일을 검사하거나 `--run`으로 실행합니다. Cargo 실패 시 프로젝트를 남기고 1을 반환합니다. 둘 다 `--audit`과 함께 쓸 수 없습니다.

```sh
unrattle new hello
unrattle hello --run
unrattle hello --check --out hello-checked
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

> **신뢰하는 코드만 검사하고 실행하세요. Cargo는 샌드박스 없이 오프라인으로 실행됩니다.** 로컬 파일은 브라우저 안에서만 처리됩니다. GitHub에서 가져올 때만 api.github.com + raw.githubusercontent.com에 연결합니다.

- CLI · `curl` · HTTPS · `github.com/…/blob/…/*.rt` / `raw.githubusercontent.com/…/*.rt` · 1 MiB · 15 s
- WebAssembly · UTF-8 · ≤ 256 × (`.rt`, `.rs`, `.antt`, `BUILD.bazel`) · ≤ 1 MiB
- `word_frequency` → `Words: 31` · `Sentences: 4` · `Average word length: 3.94`
- [`modules`](tests/fixtures/samples/modules) → ZIP → `cargo run --offline` → `total: 7.14`

## 온라인 실습

[온라인 편집기](https://unrattle.online/playground/?lang=ko)에서는 CLI와 같은 변환기를 WebAssembly로 실행합니다. Rattle을 붙여 넣으면 Rust, `MIGRATION.md`, 거부된 줄을 즉시 확인하고 Cargo 프로젝트를 `.zip`으로 받을 수 있습니다. 코드는 업로드되지 않습니다.

왼쪽 Rattle 코드를 편집하면 오른쪽 Rust, `MIGRATION.md`, `Cargo.toml`이 갱신되고 거부된 줄이 강조됩니다. CLI와 같은 `unrattle::project::migrate`(`wasm/`)를 사용합니다. 세 모드에서 예제 12개, 원본 `first_programs` 6개, 거부 사례 4개를 실행하고 URL 프래그먼트로 코드를 공유할 수 있습니다. 8개 언어를 지원하며 브라우저 언어와 시스템 테마를 따릅니다. 메뉴나 `?lang=ko`로 선택한 언어를 기억합니다.

**2026-12-22 · Apple M5 · Chrome (headless) · WebAssembly**

- macOS arm64 · v0.4.0 · `unrattle_wasm_bg.wasm` · 848,571 B → **270 KB** (270,495 B, gzip -9) + 2,776 B JS
- `rattle/library/std` · 76,975 LOC · 1.61 s · **21.0 ms / 1,000 LOC** (CLI 30.2 ms)
- 세 모드 모두 보고서, `Cargo.toml`, 소스가 CLI와 바이트 단위로 일치했습니다. CI의 전체 테스트 입력에서 192/192회, 원본 크레이트 690개에서 2,070/2,070회입니다.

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

<a id="quick-start"></a>

## 빠른 시작

생성한 프로젝트를 빌드하려면 `cargo`와 Rust 1.88 이상이 필요합니다. [rustup](https://rustup.rs)

**1. 설치**

변환기는 별도 의존성이 없는 단일 실행 파일입니다. Linux x86_64 및 Apple Silicon Mac에서는 아래 스크립트가 SHA-256을 확인하고 `~/.local/bin`에 설치합니다.

```sh
curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.0/scripts/install.sh | sh -s -- v0.6.0
export PATH="$HOME/.local/bin:$PATH"
unrattle --version
```

Windows 설치 및 SHA-256 검증 방법은 [설치 가이드](docs/installation.md)를 참고하세요.

**2. `unrattle new`**

예제를 만들거나 `src/main.rt` 또는 `src/lib.rt`가 있는 기존 크레이트를 사용하세요. v0.6.0에는 `unrattle new` 명령과 마이그레이션 오류 수정이 포함됩니다. [소스에서 빌드](docs/installation.md#install-from-source)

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
contracts.rt:1: #![dialect(Rust)] expressed by the Cargo Rust 2024 edition and replaced with a source comment. [lowered]
contracts.rt:4: requires requires migration because strict conversion cannot preserve formal contracts: "x ≡ 7" [rejected]
```

## 수동 마이그레이션이 필요한 부분

- 증명은 이전되지 않습니다. 생성된 Rust에는 Rattle의 형식적 보장이 없습니다. 검사 모드는 특정 형태의 계약만 런타임 단언문으로 바꾸며 실제 호출에만 적용합니다.
- AnTT 파일과 복잡한 증명은 직접 이전해야 합니다. 파일, 줄, 사유만 보고합니다.
- 고스트 구문, `#[total]` 같은 검증 속성, unsafe 코드, `main`의 숫자 종료 코드도 보고만 합니다.
- 출력은 구문만 검사합니다. 대상 환경에서 빌드하고 테스트한 뒤 의존성, 매크로, 모듈 해석 및 표준 라이브러리 차이를 확인하세요.

## 오프라인 테스트

Rust 1.88 이상이 필요합니다. 의존성이 포함되어 오프라인으로 빌드할 수 있습니다. 의존성은 `vendor/`에 포함되며 `.cargo/config.toml`이 crates.io 대신 이 경로를 사용합니다. `tests/cli.rs`의 통합 테스트 18개는 오프라인으로 생성물을 빌드하고 실행합니다. 수정하지 않은 원본 26개와 영역별 예제 12개의 표준 출력을 `expected.txt`와 바이트 단위로 비교하고 거부 입력 10개에서 줄과 사유, 출력 파일이 없음을 확인합니다. 도움말, 버전, 사용 오류, 종료 코드, `new`, 덮어쓰기 방지도 검사합니다.

```sh
cargo fmt --check
cargo test --offline --locked -- --nocapture
```

[CI](.github/workflows/ci.yml) · [26/26 first_programs](tests/fixtures/official/README.md) · [12 · UnRattle 예제](tests/fixtures/samples) · [10 · 거부되는 예제](tests/fixtures/rejected) · [지원 목록](docs/support-matrix.md)

<a id="upstream-measurements"></a>

## 측정 결과

2026-12-22 · Apple M5 · release · [anthropics/rattle](https://github.com/anthropics/rattle) · `3237c1496bb7566637d2bacf51c67d8c984d4e56`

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

## 라이선스

UnRattle은 MIT 라이선스이며 원본 테스트 데이터에는 Apache-2.0이 유지됩니다. [MIT](LICENSE) · [Apache-2.0](tests/fixtures/official/)
