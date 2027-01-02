<div align="center">

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · **Español** · [Deutsch](README.de.md) · [Français](README.fr.md)

<br />

<a href="https://unrattle.online/?lang=es">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/banner-dark.svg" />
    <img src="docs/assets/banner-light.svg" width="100%" alt="UnRattle — Libera tu código de Rattle y Bazel hacia proyectos Cargo de Rust estándar en milisegundos" />
  </picture>
</a>

<br />

### **Rattle de Anthropic encierra tu código detrás de `.rt` y Bazel. UnRattle rompe el candado en milisegundos.**

**¿Quieres ejecutar el código de ejemplo de Anthropic Rattle sin instalar Bazel? Pega un enlace de subdirectorio de GitHub y obtén un proyecto Rust estándar listo para `cargo run` — la conversión tarda milisegundos (~1–2 s incluyendo la descarga desde GitHub, sin contar la compilación de Cargo).**

**Rust puro / WASM · Sin instalación · Sin subir código — `26/26 (100%)` `first_programs` oficiales idénticos byte a byte, `84/97` programas ejecutables upstream con `0` fallos de compilación y `0` diferencias de salida, `690` crates (`76.595` líneas) en `3,92 s`.**

Arrastra un archivo `.rt`, carpeta, ZIP o URL de GitHub para obtener `Cargo.toml` + `src/*.rs` + `MIGRATION.md` estándar; las pruebas formales y `unsafe` se marcan con `archivo:línea` exacto, nunca se descartan en silencio.

[![Stars](https://img.shields.io/github/stars/wnzai/unrattle?style=for-the-badge&color=2563eb&labelColor=0b0b0e)](https://github.com/wnzai/unrattle) [![Release](https://img.shields.io/github/v/release/wnzai/unrattle?style=for-the-badge&color=2563eb&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/releases/latest) [![Downloads](https://img.shields.io/github/downloads/wnzai/unrattle/total?style=for-the-badge&color=0284c7&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/releases) [![License](https://img.shields.io/badge/License-MIT-10b981?style=for-the-badge&labelColor=0b0b0e)](LICENSE) [![Rust](https://img.shields.io/badge/Pure-Rust_%2F_WASM-1d4ed8?style=for-the-badge&logo=rust&logoColor=white&labelColor=0b0b0e)](src) [![Playground](https://img.shields.io/badge/Playground-Try_Online-0ea5e9?style=for-the-badge&logo=webassembly&logoColor=white&labelColor=0b0b0e)](https://unrattle.online/playground/) [![CI](https://img.shields.io/github/actions/workflow/status/wnzai/unrattle/ci.yml?branch=main&style=for-the-badge&label=CI&labelColor=0b0b0e)](https://github.com/wnzai/unrattle/actions/workflows/ci.yml)

**[▶ Abrir Playground en navegador](https://unrattle.online/playground/)** &nbsp;·&nbsp; **[🌐 Sitio oficial](https://unrattle.online/?lang=es)** &nbsp;·&nbsp; **[📦 Lanzamiento v0.6.37](https://github.com/wnzai/unrattle/releases/tag/v0.6.37)** &nbsp;·&nbsp; **[⚡ Por qué UnRattle](#why-unrattle)**

**[Probar sin instalar (más rápido en China continental)](https://unrattle.pages.dev/playground/) · [Primer inicio y avisos](docs/first-run.md)**

```sh
curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.37/scripts/install.sh | sh -s -- v0.6.37
export PATH="$HOME/.local/bin:$PATH"
unrattle https://github.com/anthropics/rattle/tree/main/rattle/tests/first_programs/word_frequency --run
```

<sub>Se instala en <code>~/.local/bin</code>; añade <code>export PATH="$HOME/.local/bin:$PATH"</code> a la configuración de tu shell (p. ej., <code>~/.zshrc</code> o <code>~/.bashrc</code>) para mantenerlo en <code>PATH</code>.</sub>

[Por qué UnRattle](#why-unrattle) · [Inicio rápido](#inicio-rápido) · [Editor en línea](#editor-en-línea) · [Resultados](#resultados-de-las-pruebas) · [Matriz de compatibilidad](docs/support-matrix.md) · [Guía de migración](docs/migration-guide.md) · [APK Android](android/README.md) · [FAQ](#preguntas-frecuentes-faq)

<br />

<a href="https://unrattle.online/playground/?lang=es&example=word_frequency">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/demo-dark.gif" />
    <img src="docs/assets/demo-light.gif" width="960" alt="Escenario en vivo de UnRattle: haz de escaneo convierte .rt y BUILD.bazel en Cargo.toml + src/*.rs con contador en tiempo real y bloqueos exactos archivo:línea en modo estricto" />
  </picture>
</a>
<br />
<sub>Grabado del escenario en vivo de <a href="https://unrattle.online/?lang=es">unrattle.online</a>: <b>Word Frequency</b> quita <code>#![dialect(Rust)]</code> y <code>BUILD.bazel</code> con salida idéntica byte a byte, <b>Nested Crate</b> se vuelve dependencia path de Cargo y <b>Proof Blocker</b> fija las líneas 3 y 5 de <code>contract.rt</code>. Haz clic para probarlo en WebAssembly.</sub>

</div>

### 🤖 Instalación en una frase para tu agente de IA

Pega esto en Claude Code, Codex o cualquier agente de programación:

```text
Instala UnRattle desde la release oficial de GitHub en https://github.com/wnzai/unrattle (ejecuta scripts/install.sh, que verifica el SHA-256), convierte el directorio Rattle actual en un nuevo proyecto Cargo hermano en modo estricto sin ejecutarlo y resume MIGRATION.md.
```

## Ejemplo reproducible: `word_frequency` (`.rt` → Cargo ZIP) y bloqueos por línea

1. **Probar en el navegador (sin instalar):** Abre [`word_frequency` en Playground](https://unrattle.online/playground/?lang=es&example=word_frequency), revisa el Rust generado, `MIGRATION.md` y `Cargo.toml`, pulsa **Download Cargo ZIP**, descomprime y ejecuta `cargo run --offline`.
2. **O ejecuta la CLI sobre el archivo upstream** de [`anthropics/rattle`](https://github.com/anthropics/rattle) (`3237c14`):

```sh
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

Salida verificada (coincide byte a byte con [`expected.txt`](tests/fixtures/official/first_programs/word_frequency/expected.txt); se muestran las primeras 4 líneas de resumen, seguidas del histograma de las 5 palabras más frecuentes y la lista `Used only once`):

```text
Words: 31
Sentences: 4
Average word length: 3.94
Longest word: lighthouse
...
```

3. **Cuando hay demostraciones o atributos de verificación reconocidos, UnRattle se detiene y señala la línea** (en modo estricto no escribe archivos y lista los bloqueos reconocidos en `MIGRATION.md`):

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-blocker-dark.png" />
    <img src="docs/assets/playground-blocker-light.png" width="960" alt="Playground de UnRattle resaltando la línea 3 (#[total]) y la línea 5 (ensures) de contract.rt como bloqueos de conversión" />
  </picture>
  <br />
  <sub>Playground v0.6.10 en vivo con <code>rejected/contract</code> (modo estricto): resalta las líneas 3 y 5 como bloqueos y no escribe archivos.</sub>
</div>

```text
contract.rt:3: Unsupported Rattle attribute "#[total]"; Rust cannot enforce its verification obligations. [rejected]
contract.rt:5: ensures clause needs migration because strict conversion cannot preserve formal contracts: "result ≡ specs.larger x y" [rejected]
```

> **Las demostraciones no se transfieren.** El Rust generado no hereda ninguna garantía formal de Rattle. Los archivos AnTT, la sintaxis ghost, los atributos de verificación y las demostraciones complejas deben migrarse manualmente; UnRattle informa los bloqueos reconocidos con archivo, línea y motivo sin traducirlos ni omitirlos en silencio.

**[v0.6.37 CLI](https://github.com/wnzai/unrattle/releases/tag/v0.6.37) · [Sitio oficial](https://unrattle.online/?lang=es) ([Espejo de GitHub Pages](https://wnzai.github.io/unrattle/?lang=es)) · [Importar repo / ZIP](docs/repository-import.md) · [APK Android (firma oficial)](android/README.md) · [Inicio rápido](#inicio-rápido) · [Instalación](docs/installation.md) · [Matriz de compatibilidad](docs/support-matrix.md) · [Resultados de las pruebas](#resultados-de-las-pruebas) · [Demo sin conexión](demo/index.html) · [Historial de cambios](CHANGELOG.md) · [Debates](https://github.com/wnzai/unrattle/discussions)** · [espejo pages.dev (más rápido en China continental)](https://unrattle.pages.dev/playground/)

## `unrattle <target>` · v0.6.37

Sin `--out` se crea una carpeta junto a la entrada (`hello` → `hello-rs`, `foo.rt` → `foo-rs`) o en el directorio actual para una URL. Si ya existe, elige otra con `--out`. Tras la conversión, `--check` comprueba la compilación y `--run` ejecuta el programa. Si Cargo falla, se conserva el proyecto y se devuelve 1. Ambas opciones son incompatibles con `--audit`.

```sh
unrattle new hello
unrattle hello --run
unrattle hello --check --out hello-checked
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

> **Comprueba y ejecuta solo código de confianza. Cargo funciona sin conexión y sin aislamiento.** Los archivos locales se procesan en el navegador. Solo las importaciones de GitHub contactan con api.github.com + raw.githubusercontent.com.

- CLI · `curl` · HTTPS · `/tree/<ref>/<dir>` (GitHub API + `raw.githubusercontent.com` bajo demanda; 60/h anónimo, `GITHUB_TOKEN` amplía el límite) · raíz `github.com/<owner>/<repo>` (`codeload.github.com` ZIP, ≤ 256 MiB) · `blob`/`raw` `.rt` (≤ 1 MiB)
- WebAssembly · UTF-8 · ≤ 256 × (`.rt`, `.rs`, `.antt`, `BUILD.bazel`) · ≤ 1 MiB
- `word_frequency` → `Words: 31` · `Sentences: 4` · `Average word length: 3.94`
- [`modules`](tests/fixtures/samples/modules) → ZIP → `cargo run --offline` → `total: 7.14`

## Editor en línea

El [editor en línea](https://unrattle.online/playground/?lang=es) ejecuta el mismo conversor que la CLI, compilado a WebAssembly. Pega código Rattle para ver al instante el Rust, el informe `MIGRATION.md` y las líneas rechazadas. Descarga el proyecto Cargo en un `.zip`. No se sube nada.

Edita Rattle a la izquierda para actualizar el Rust, `MIGRATION.md` y `Cargo.toml` a la derecha. Se resaltan las líneas rechazadas. Se usa `unrattle::project::migrate` de la CLI (`wasm/`). Prueba los tres modos con 14 ejemplos, 6 programas de `first_programs` y 5 casos de rechazo. Comparte el código en el fragmento de la URL. La interfaz ofrece ocho idiomas, sigue el idioma del navegador y el tema del sistema y recuerda la selección del menú o de `?lang=es`.

**Apple M5 · Chrome (headless) · WebAssembly**

- macOS arm64 (Rust 1.88, Binaryen 134) · `unrattle_wasm_bg.wasm` · 801,282 B → **312 KB** (312,280 B, gzip -9, 1 KB = 1,000 B) + 2,776 B JS
- `rattle/library/std` · 76,975 LOC · 1.61 s · **21.0 ms / 1,000 LOC** (CLI 30.2 ms)
- El informe, `Cargo.toml` y los archivos fuente coinciden byte a byte con la CLI en los tres modos. Se verificaron 213/213 ejecuciones con todos los casos de CI y 2,070/2,070 con los 690 crates originales.

### Cómo reproducir las medidas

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

## ¿Por qué elegir UnRattle?

`anthropics/rattle` oficial ([repo](https://github.com/anthropics/rattle)) apunta a `x86_64-linux` con Bazel, y los ports comunitarios (como PR #1704 para Windows/ARM64/macOS) señalan capas de SO sin demostrar. Para código `#![dialect(Rust)]` compatible, UnRattle ofrece una salida local a Cargo estándar (solo validación de sintaxis; compila y prueba con `cargo`, sin heredar pruebas):

| Dimensión | Seguir en Rattle / Bazel | Reescritura manual | **UnRattle (WASM + CLI + Android)** |
| --- | --- | --- | --- |
| **Plataformas destino** | `x86_64-linux` oficial (ports comunitarios sin prueba completa) | Cualquier destino Rust | **Proyecto Cargo estándar para macOS, Linux, Windows y ARM64** |
| **Qué necesitas instalar** | Bazel + repo Rattle + toolchain C++/Rust | Editor + port manual | **Nada en navegador (WASM)** · o **1 CLI sin conexión** |
| **Tamaño de descarga** | Binario Bazel + repo Rattle + caché | N/A | **312 KB** WASM gzip · **871 KB** CLI macOS · **996 KB** CLI Linux · **547 KB** APK |
| **Velocidad de conversión** | Configuración + build Bazel (minutos) | Horas o días a mano | **3,92 s** para **690 crates (76.595 líneas)** · WASM **21,0 ms / 1k líneas** |
| **`first_programs` oficiales** | Solo toolchain Rattle | Pruebas manuales | **26/26 (100%)** directo a Rust ejecutable, **idéntico byte a byte** |
| **Corpus upstream ejecutable** | Solo toolchain Rattle | Propenso a omisiones | **84/97** byte a byte · **0** fallos de compilación · **0** desvíos |
| **Pruebas y `unsafe`** | Verificado en Rattle | Fácil de perder en silencio | **Informe exacto `archivo:línea`** — el modo estricto no escribe nada |
| **Privacidad y sin conexión** | Toolchain local | Local | **0 B subidos** · 100% WASM local, CLI y APK sin conexión |
| **Encierro y portabilidad** | Atado a `.rt` + `BUILD.bazel` | Cargo estándar | **ZIP estándar `Cargo.toml` + `src/*.rs` en un clic** — corre en cualquier parte |

<sub>Todos los números son reales y reproducibles: mediciones upstream en <code>anthropics/rattle@3237c14</code> con <code>sh scripts/measure-upstream.sh</code>; tamaños de release en <code>gh release view v0.6.37</code>; tamaño WASM gzip con <code>sh scripts/build-wasm.sh</code>.</sub>

<a id="quick-start"></a>

## Inicio rápido

Para compilar el proyecto generado necesitas `cargo` y Rust 1.88 o posterior. [rustup](https://rustup.rs)

**1. Instalación**

El conversor es un único binario sin dependencias adicionales. En Linux x86_64 y macOS con Apple Silicon, el script comprueba el SHA-256 e instala el binario en `~/.local/bin`.

```sh
curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/v0.6.37/scripts/install.sh | sh -s -- v0.6.37
export PATH="$HOME/.local/bin:$PATH"
unrattle --version
```

Consulta la [guía de instalación](docs/installation.md) para Windows y la verificación SHA-256.

**2. `unrattle new`**

Crea un ejemplo o usa tu propio crate con `src/main.rt` o `src/lib.rt`. La versión v0.6.37 incluye `unrattle new` y correcciones en la migración. [Desde el código fuente](docs/installation.md#install-from-source)

```sh
unrattle new hello
```

**3. `unrattle convert`**

```sh
unrattle convert hello --out hello-rs
cd hello-rs && cargo run
```

Si la conversión se bloquea, no se escribe nada y se muestra `file:line: reason [rejected]` por cada problema. El código de salida es 0 en caso de éxito, 1 si hay bloqueos y 2 si hay errores de uso o de E/S. El directorio de `--out` debe ser nuevo o estar vacío y quedar fuera de la entrada. No se sobrescriben archivos.

## Tres modos

| Comando | Resultado |
| --- | --- |
| `unrattle convert <file-or-dir> --out <dir>` (strict, predeterminado) | Solo escribe el proyecto Cargo y `MIGRATION.md` si todas las entradas son compatibles. Si hay bloqueos, envía el informe a stderr y termina con un código distinto de cero sin escribir archivos. |
| `unrattle convert <file-or-dir> --out <dir> --checked` | Amplía el modo estricto convirtiendo los contratos de igualdad admitidos para enteros sin signo en aserciones en tiempo de ejecución. Solo se comprueban las llamadas ejecutadas, incluso en compilaciones de producción. |
| `unrattle convert <file-or-dir> --out <dir> --audit` | Solo escribe `MIGRATION.md` con los criterios del modo estricto e incluye los bloqueos. Devuelve `0` al finalizar la auditoría. |
| `unrattle new <dir>` | Crea un ejemplo o usa tu propio crate con `src/main.rt` o `src/lib.rt`. |
| `unrattle --help`, `unrattle --version` | Uso y versión |

Solo se comprueban funciones libres sencillas. Se admite `requires { x ≡ 7 }` para un parámetro entero sin signo y `ensures { result ≡ 7 }` si el retorno es un entero sin signo y el cuerpo consta de un literal entero o un identificador. La constante debe caber en el tipo correspondiente y se requieren espacios a ambos lados de `≡`. Otros contratos bloquean la conversión.

## Entrada y salida

Solo se admite parte del dialecto Rust. Cada archivo `.rt` debe declarar `#![dialect(Rust)]`. (`.rt` / `.rs`)

Coloca `main.rt`, `lib.rt`, `main.rs` o `lib.rs` en la raíz o en `src/`. Si en una de esas ubicaciones hay un solo archivo fuente de primer nivel, puede tener cualquier nombre. Un punto de entrada personalizado con `main` de primer nivel produce un binario y los demás producen bibliotecas. Las rutas de los destinos de Cargo son relativas al proyecto. Se conservan las rutas de módulos relativas al código y se cambia `.rt` por `.rs`. El paquete toma el nombre del directorio o `migrated-rattle` si no es válido.

Un archivo suelto es un destino independiente y se rechaza si contiene `mod name;`. Convierte el directorio del crate con el archivo correspondiente `name.rt`, `name.rs` o `name/mod.*`. Se siguen los enlaces simbólicos a fuentes y se buscan archivos AnTT en todo el árbol. Con un archivo suelto solo se examina ese archivo.

Las bibliotecas anidadas como `name/src/lib.rs` no se convierten en dependencias. Se rechazan referencias como `name::item` y los siguientes ajustes en un `BUILD.bazel` contiguo a la entrada porque alteran la semántica.

`crate_edition` · `crate_features` · `crate_env` · `debug_assertions`

El proyecto contiene los archivos siguientes. Ambos perfiles comprueban desbordamientos y abortan ante un pánico.

`Cargo.toml` · `src/…` · `MIGRATION.md`

```toml
[profile.dev]
overflow-checks = true
panic = "abort"

[profile.release]
overflow-checks = true
panic = "abort"
```

El informe detalla los atributos conservados, los marcadores de dialecto transformados, las aserciones añadidas y las construcciones rechazadas, con ruta relativa a la entrada, línea y motivo. Ejemplo en modo estricto · `tests/fixtures/contracts.rt`

```text
contracts.rt:1: #![dialect(Rust)] removed; edition is set in Cargo.toml. [lowered]
contracts.rt:4: requires clause needs migration because strict conversion cannot preserve formal contracts: "x ≡ 7" [rejected]
```

## Límites y migración manual

- Las demostraciones no se transfieren. El Rust generado pierde las garantías formales de Rattle. El modo con comprobaciones solo verifica un patrón concreto de contrato en las llamadas que se ejecutan.
- Los archivos AnTT y las demostraciones complejas requieren migración manual. Se indican el archivo, la línea y el motivo sin traducirlos.
- También se señalan sin convertir la sintaxis fantasma, los atributos de verificación como `#[total]`, el código unsafe y el estado de salida numérico de `main`.
- Solo se comprueba la sintaxis. Compila y prueba en las plataformas de destino y revisa las dependencias, las macros, la resolución de módulos y las diferencias de la biblioteca estándar.

## Pruebas sin conexión

Rust 1.88 o posterior. Las dependencias se incluyen para compilar sin conexión. Las dependencias están en `vendor/` y `.cargo/config.toml` redirige allí crates.io. Las 18 pruebas de integración de `tests/cli.rs` compilan y ejecutan los proyectos sin conexión. Comparan la salida estándar de 26 originales sin modificar y 14 ejemplos por área con `expected.txt` byte a byte. Los 10 rechazos deben indicar línea y motivo sin escribir archivos. También se comprueban ayuda, versión, uso incorrecto, códigos de salida, `new` y protección contra sobrescritura.

```sh
cargo fmt --check
cargo test --offline --locked -- --nocapture
```

[CI](.github/workflows/ci.yml) · [26/26 first_programs](tests/fixtures/official/README.md) · [12 · Ejemplos de UnRattle](tests/fixtures/samples) · [10 · Ejemplos rechazados](tests/fixtures/rejected) · [Matriz de compatibilidad](docs/support-matrix.md)

<a id="upstream-measurements"></a>

## Resultados de las pruebas

Apple M5 · release · [anthropics/rattle](https://github.com/anthropics/rattle) · `3237c1496bb7566637d2bacf51c67d8c984d4e56`

`rattle/tests` + `rattle/examples` · `src/main.*` / `src/lib.*`

| Corpus | Resultado |
| --- | --- |
| Programas iniciales oficiales (`tests/first_programs`, 26) | **26/26 (100%)** convertidos directamente a Rust estándar ejecutable con salida idéntica byte a byte a `expected.txt` (**0** fallos de compilación, **0** discrepancias) |
| Todos los programas ejecutables con `expected.txt` y `src/` (97) | **84/97 (86%)** convertidos con salida idéntica byte a byte, **0** fallos de compilación, **0** discrepancias; los **13** restantes contienen demostraciones formales, `unsafe` o semántica exclusiva de Rattle y se bloquean de forma proactiva con archivo y línea exactos |
| Todos los directorios de crates (`src/main.*` / `src/lib.*`, 690) | **201/690 (29%)** pasan la conversión estricta; la mayoría de los demás son crates de Rattle con contratos y demostraciones formales |

Cada uno de los 13 programas ejecutables bloqueados se rechaza de forma deliberada en lugar de generar Rust roto en silencio (por ejemplo, `language/futures/many_awaits` se bloquea en `src/main.rs:41` y `language/hidden/stores` en `src/main.rs:56`).

- CLI · 690 crates · 76.595 líneas · **3.92 s** · 51,2 ms / 1.000 líneas (arranque de proceso incluido)
- CLI · `rattle/library/std` · audit · 76.975 líneas · 2.33 s · 30,2 ms / 1.000 líneas

```sh
git clone https://github.com/anthropics/rattle.git /tmp/rattle
cargo build --release --offline --locked
sh scripts/measure-upstream.sh /tmp/rattle target/release/unrattle
```

[Instalación](docs/installation.md) · [Arquitectura](docs/architecture.md) · [Matriz de compatibilidad](docs/support-matrix.md) · [Guía de migración](docs/migration-guide.md) · [Pages](site/README.md)

## [Sitio web](https://unrattle.online/?lang=es) · [Demo sin conexión](demo/index.html)

El sitio solo carga recursos del mismo origen. La demo estática se abre desde el disco y muestra `tests/fixtures/` y sus resultados reales sin convertir en directo. Los enlaces siguientes explican la vista previa, el despliegue en Pages y la generación del logotipo, la grabación y la imagen para redes sociales.

[site/index.html](site/index.html) · [1280×640 · docs/assets/](docs/assets/) · [scripts/brand/](scripts/brand/) · [site/README.md](site/README.md#brand-assets)

## Preguntas frecuentes (FAQ)

<details>
<summary><strong>¿UnRattle sube mi código a algún servidor?</strong></summary>

No. Tanto la CLI nativa como el Playground en el navegador se ejecutan 100 % en local: el Playground ejecuta exactamente el mismo conversor de Rust compilado a WebAssembly dentro de tu navegador. Solo hay tráfico de red si pegas explícitamente una URL pública de GitHub para importar (`api.github.com` y `raw.githubusercontent.com`).

</details>

<details>
<summary><strong>¿Cómo se tratan las pruebas formales, contratos (<code>requires</code> / <code>ensures</code>) y <code>unsafe</code>?</strong></summary>

UnRattle nunca descarta pruebas en silencio ni escribe Rust roto. En el modo predeterminado `strict`, cualquier contrato formal, atributo de verificación de Rattle (como `#[total]`), archivo de prueba `.antt`, sintaxis ghost o bloque `unsafe` detiene la conversión con diagnósticos exactos `archivo:línea` sin escribir ningún archivo. Usa `--audit` para ver el informe completo `MIGRATION.md` o `--checked` para bajar contratos de igualdad sin signo compatibles a aserciones en tiempo de ejecución.

</details>

<details>
<summary><strong>¿El proyecto Rust Cargo generado se puede compilar y ejecutar sin conexión?</strong></summary>

Sí. UnRattle genera un `Cargo.toml` estándar y autónomo (con comprobaciones de desbordamiento y `panic = "abort"`) junto con `src/*.rs`, sin dependencia de Bazel ni de Rattle. Los proyectos basados en la biblioteca estándar compilan y se ejecutan directamente con `cargo run --offline`.

</details>

<details>
<summary><strong>¿El Playground del navegador (WASM) y la CLI producen exactamente la misma salida?</strong></summary>

Sí, byte a byte. Ambos se compilan desde el mismo crate núcleo en Rust y CI comprueba continuamente la equivalencia byte a byte entre el módulo WebAssembly y la CLI nativa en todo el corpus de pruebas (`wasm/tests/parity.mjs`).

</details>

<details>
<summary><strong>¿UnRattle puede sobrescribir mis archivos existentes?</strong></summary>

No. `--out` debe apuntar a un directorio nuevo o vacío fuera del árbol de entrada, y ante cualquier bloqueo en modo `strict` o `checked` UnRattle sale con código distinto de cero sin escribir archivos parciales.

</details>

## Documentación

| Documento | Descripción |
| --- | --- |
| [Arquitectura](docs/architecture.md) | Pipeline de conversión, estructura de crates e invariantes de diseño |
| [Matriz de compatibilidad](docs/support-matrix.md) | Construcciones compatibles, ejemplos oficiales y rechazos deliberados |
| [Guía de migración](docs/migration-guide.md) | Cómo migrar construcciones bloqueadas de Rattle a Rust estándar |
| [Instalación y lanzamientos](docs/installation.md) | Compilación sin conexión, binarios precompilados y verificación SHA-256 |
| [Importación de repositorios](docs/repository-import.md) | Importación de carpetas locales, archivos ZIP y repositorios públicos de GitHub |
| [Sitio web y Playground](site/README.md) | Vista previa local, flujo de GitHub Pages y recursos de marca |
| [Historial de cambios](CHANGELOG.md) | Notas de lanzamiento y cambios destacados |
| [Política de seguridad](SECURITY.md) | Garantías sin conexión y reporte de vulnerabilidades |

## Contribuciones y comunidad

Las contribuciones son bienvenidas: nuevos ejemplos de sintaxis de Rattle, pruebas de regresión de conversión, correcciones o traducciones de documentación e interfaz. Consulta [CONTRIBUTING.md](CONTRIBUTING.md) para ver las pautas.

Ejecuta esta verificación local antes de abrir un pull request:

```sh
cargo fmt --check && cargo test --locked
```

- Preguntas e ideas: [GitHub Discussions](https://github.com/wnzai/unrattle/discussions)
- Reporte de errores y sugerencias: [GitHub Issues](https://github.com/wnzai/unrattle/issues)

## Proyectos relacionados y agradecimientos

### Más proyectos de `@wnzai`

- **[Magpie-Rust](https://github.com/wnzai/magpie-rust)** — Pasarela local ultraligera en Rust puro para Claude Code / Codex / OpenCode (puente de protocolos bidireccional, protección anti-bucle de presupuesto y corte de emergencia con un toque desde el móvil).
- **[Curtain](https://github.com/wnzai/curtain)** — Visualiza y oculta lo que los agentes de control de escritorio ven en tu pantalla de Mac (capa local de auditoría y censura para Skydive / Claude Computer Use).
- **[Parachute](https://github.com/wnzai/parachute)** — Censura automáticamente en local texto privado y capturas de pantalla antes de enviarlos a la IA y escanea páginas web en busca de instrucciones ocultas.
- **[PortaPlug](https://github.com/wnzai/portaplug)** — Convierte y ejecuta plugins de OpenAI/Codex sin fricción en Claude Code, Cursor y OpenCode.

### Agradecimientos upstream

- **[`anthropics/rattle`](https://github.com/anthropics/rattle)** — Lenguaje, compilador y corpus oficial Apache-2.0 (`tests/first_programs`) usados para la verificación byte a byte.
- **Ecosistema Rust y WebAssembly** — `rustc`, `cargo` y `wasm-bindgen`, que impulsan CLI sin conexión y WASM local idénticos desde un único crate en Rust puro.

Comunidad · [LINUX DO](https://linux.do/)

[Más herramientas ↗](https://github.com/wnzai) · [PixelPatch](https://github.com/wnzai/pixelpatch) · [Kerf3D](https://github.com/wnzai/kerf3d)

## ⭐ Star History

<a href="https://www.star-history.com/?repos=wnzai%2Funrattle&type=date&legend=top-left">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&theme=dark&legend=top-left" />
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&legend=top-left" />
    <img alt="Star History Chart for wnzai/unrattle" src="https://api.star-history.com/chart?repos=wnzai/unrattle&type=date&legend=top-left" />
  </picture>
</a>

## Licencia

UnRattle usa la licencia MIT. Los casos de prueba originales conservan Apache-2.0. [MIT](LICENSE) · [Apache-2.0](tests/fixtures/official/)

---

<sub>Proyecto de código abierto independiente; sin afiliación ni respaldo de Anthropic.</sub>
