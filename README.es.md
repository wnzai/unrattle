<div align="center">

<img src="docs/assets/icon.png" width="64" height="64" alt="UnRattle" />

# UnRattle

Cargo no puede leer archivos `.rt` ni objetivos Bazel de [`anthropics/rattle`](https://github.com/anthropics/rattle), y las demostraciones formales no se transfieren automáticamente. UnRattle convierte el subconjunto del dialecto Rust (`#![dialect(Rust)]`) en un proyecto Cargo ejecutable de Rust 2024 o en un ZIP, e informa cada bloqueo por archivo y número de línea.

**[▶ Probar `word_frequency` en el navegador (WASM)](https://wunianze666-netizen.github.io/unrattle/playground/?lang=es&example=word_frequency)** · [v0.5.1 CLI (macOS / Windows / Linux)](https://github.com/wunianze666-netizen/unrattle/releases/tag/v0.5.1) · [Sitio oficial](https://wunianze666-netizen.github.io/unrattle/?lang=es) · [Importar repo / ZIP](docs/repository-import.md) · [APK Android (firma de prueba)](android/README.md)

**Medido en [`anthropics/rattle`](https://github.com/anthropics/rattle) (`3237c14`, 2026-12-22, Apple M5):** 76/97 programas con `expected.txt` convierten, compilan y coinciden en stdout (26/26 `first_programs`, 20 bloqueados con informe por línea, 1 fallo de compilación); 165/690 crates totales pasan el modo estricto. **Las demostraciones no se conservan.** [Condiciones de medición](#resultados-de-las-pruebas)

[![Release](https://img.shields.io/badge/release-v0.5.1-blue)](https://github.com/wunianze666-netizen/unrattle/releases/tag/v0.5.1)
[![CI](https://img.shields.io/github/actions/workflow/status/wunianze666-netizen/unrattle/ci.yml?label=CI)](https://github.com/wunianze666-netizen/unrattle/actions/workflows/ci.yml)
[![WASM](https://img.shields.io/badge/WASM-271_KB_gzip-7356c5)](wasm)
[![License](https://img.shields.io/badge/license-MIT-287d68)](LICENSE)

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · **Español** · [Deutsch](README.de.md) · [Français](README.fr.md)

<a href="https://wunianze666-netizen.github.io/unrattle/playground/?lang=es&example=word_frequency">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-wordfreq-dark.png" />
    <img src="docs/assets/playground-wordfreq-light.png" width="1000" alt="Playground WebAssembly de UnRattle en línea convirtiendo word_frequency (.rt) de anthropics/rattle a Rust 2024 con descarga de Cargo ZIP" />
  </picture>
</a>
<br />
<sub>Playground v0.5.1 en producción (WebAssembly local, sin envíos): convierte <code>word_frequency/src/main.rt</code> de upstream a Rust 2024 + Cargo ZIP. Haz clic para abrir este ejemplo directamente.</sub>

</div>

## Ejemplo reproducible: `word_frequency` (`.rt` → Cargo ZIP) y bloqueos por línea

1. **Probar en el navegador (sin instalar):** Abre [`word_frequency` en Playground](https://wunianze666-netizen.github.io/unrattle/playground/?lang=es&example=word_frequency), revisa el Rust generado, `MIGRATION.md` y `Cargo.toml`, pulsa **Download Cargo ZIP**, descomprime y ejecuta `cargo run --offline`.
2. **O ejecuta la CLI sobre el archivo upstream** de [`anthropics/rattle`](https://github.com/anthropics/rattle) (`3237c14`):

```sh
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

Salida verificada (coincide byte a byte con [`expected.txt`](tests/fixtures/official/first_programs/word_frequency/expected.txt)):

```text
Words: 31
Sentences: 4
Average word length: 3.94
Longest word: lighthouse
```

3. **Cuando hay demostraciones o atributos de verificación, UnRattle se detiene y señala la línea exacta** (en modo estricto no escribe archivos y lista cada bloqueo en `MIGRATION.md`):

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-blocker-dark.png" />
    <img src="docs/assets/playground-blocker-light.png" width="960" alt="Playground de UnRattle resaltando la línea 3 (#[total]) y la línea 5 (ensures) de contract.rt como bloqueos de conversión" />
  </picture>
  <br />
  <sub>Playground v0.5.1 en vivo con <code>rejected/contract</code> (modo estricto): resalta las líneas 3 y 5 como bloqueos y no escribe archivos.</sub>
</div>

```text
contract.rt:3: Unsupported Rattle attribute "#[total]"; Rust cannot enforce its verification obligations. [rejected]
contract.rt:5: ensures requires migration because strict conversion cannot preserve formal contracts: "result ≡ specs.larger x y" [rejected]
```

> **Las demostraciones no se conservan.** El Rust generado no hereda ninguna garantía formal de Rattle. Los archivos AnTT, la sintaxis ghost, los atributos de verificación y las demostraciones complejas deben migrarse manualmente; UnRattle informa el archivo, la línea y el motivo sin traducirlos ni omitirlos en silencio.

**[Inicio rápido](#inicio-rápido) · [Instalación](docs/installation.md) · [Matriz de compatibilidad](docs/support-matrix.md) · [Resultados de las pruebas](#resultados-de-las-pruebas) · [Demo sin conexión](demo/index.html) · [Historial de cambios](CHANGELOG.md) · [Debates](https://github.com/wunianze666-netizen/unrattle/discussions)**

### Instalación con una frase para tu agente de IA (Claude Code · Codex)

> Verifica la suma de comprobación de la versión oficial de [GitHub](https://github.com/wunianze666-netizen/unrattle/releases/tag/v0.5.1), instala UnRattle y convierte el directorio Rattle actual en modo estricto a un proyecto Cargo nuevo en el directorio padre, sin ejecutar código, y resume MIGRATION.md.

## `unrattle <target>` · v0.5.1

Sin `--out` se crea una carpeta junto a la entrada (`hello` → `hello-rs`, `foo.rt` → `foo-rs`) o en el directorio actual para una URL. Si ya existe, elige otra con `--out`. Tras la conversión, `--check` comprueba la compilación y `--run` ejecuta el programa. Si Cargo falla, se conserva el proyecto y se devuelve 1. Ambas opciones son incompatibles con `--audit`.

```sh
unrattle new hello
unrattle hello --run
unrattle hello --check --out hello-checked
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

> **Comprueba y ejecuta solo código de confianza. Cargo funciona sin conexión y sin aislamiento.** Los archivos locales se procesan en el navegador. Solo las importaciones de GitHub contactan con api.github.com + raw.githubusercontent.com.

- CLI · `curl` · HTTPS · `github.com/…/blob/…/*.rt` / `raw.githubusercontent.com/…/*.rt` · 1 MiB · 15 s
- WebAssembly · UTF-8 · ≤ 256 × (`.rt`, `.rs`, `.antt`, `BUILD.bazel`) · ≤ 1 MiB
- `word_frequency` → `Words: 31` · `Sentences: 4` · `Average word length: 3.94`
- [`modules`](tests/fixtures/samples/modules) → ZIP → `cargo run --offline` → `total: 7.14`

## Editor en línea

El [editor en línea](https://wunianze666-netizen.github.io/unrattle/playground/?lang=es) ejecuta el mismo conversor que la CLI, compilado a WebAssembly. Pega código Rattle para ver al instante el Rust, el informe `MIGRATION.md` y las líneas rechazadas. Descarga el proyecto Cargo en un `.zip`. No se sube nada.

Edita Rattle a la izquierda para actualizar el Rust, `MIGRATION.md` y `Cargo.toml` a la derecha. Se resaltan las líneas rechazadas. Se usa `unrattle::project::migrate` de la CLI (`wasm/`). Prueba los tres modos con 12 ejemplos, 6 programas de `first_programs` y 4 casos de rechazo. Comparte el código en el fragmento de la URL. La interfaz ofrece ocho idiomas, sigue el idioma del navegador y el tema del sistema y recuerda la selección del menú o de `?lang=es`.

**2026-12-22 · Apple M5 · Chrome (headless) · WebAssembly**

- macOS arm64 · v0.4.0 · `unrattle_wasm_bg.wasm` · 848,571 B → **270 KB** (270,495 B, gzip -9) + 2,776 B JS
- `rattle/library/std` · 76,975 LOC · 1.61 s · **21.0 ms / 1,000 LOC** (CLI 30.2 ms)
- El informe, `Cargo.toml` y los archivos fuente coinciden byte a byte con la CLI en los tres modos. Se verificaron 192/192 ejecuciones con todos los casos de CI y 2,070/2,070 con los 690 crates originales.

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

<a id="quick-start"></a>

## Inicio rápido

Para compilar el proyecto generado necesitas `cargo` y Rust 1.88 o posterior. [rustup](https://rustup.rs)

**1. Instalación**

El conversor es un único binario sin dependencias adicionales. En Linux x86_64 y macOS con Apple Silicon, el script comprueba el SHA-256 e instala el binario en `~/.local/bin`.

```sh
curl -fsSL https://raw.githubusercontent.com/wunianze666-netizen/unrattle/v0.5.1/scripts/install.sh | sh -s -- v0.5.1
export PATH="$HOME/.local/bin:$PATH"
unrattle --version
```

Consulta la [guía de instalación](docs/installation.md) para Windows y la verificación SHA-256.

**2. `unrattle new`**

Crea un ejemplo o usa tu propio crate con `src/main.rt` o `src/lib.rt`. La versión v0.5.1 incluye `unrattle new` y correcciones en la migración. [Desde el código fuente](docs/installation.md#install-from-source)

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
contracts.rt:1: #![dialect(Rust)] expressed by the Cargo Rust 2024 edition and replaced with a source comment. [lowered]
contracts.rt:4: requires requires migration because strict conversion cannot preserve formal contracts: "x ≡ 7" [rejected]
```

## Límites y migración manual

- Las demostraciones no se transfieren. El Rust generado pierde las garantías formales de Rattle. El modo con comprobaciones solo verifica un patrón concreto de contrato en las llamadas que se ejecutan.
- Los archivos AnTT y las demostraciones complejas requieren migración manual. Se indican el archivo, la línea y el motivo sin traducirlos.
- También se señalan sin convertir la sintaxis fantasma, los atributos de verificación como `#[total]`, el código unsafe y el estado de salida numérico de `main`.
- Solo se comprueba la sintaxis. Compila y prueba en las plataformas de destino y revisa las dependencias, las macros, la resolución de módulos y las diferencias de la biblioteca estándar.

## Pruebas sin conexión

Rust 1.88 o posterior. Las dependencias se incluyen para compilar sin conexión. Las dependencias están en `vendor/` y `.cargo/config.toml` redirige allí crates.io. Las 18 pruebas de integración de `tests/cli.rs` compilan y ejecutan los proyectos sin conexión. Comparan la salida estándar de 26 originales sin modificar y 12 ejemplos por área con `expected.txt` byte a byte. Los 10 rechazos deben indicar línea y motivo sin escribir archivos. También se comprueban ayuda, versión, uso incorrecto, códigos de salida, `new` y protección contra sobrescritura.

```sh
cargo fmt --check
cargo test --offline --locked -- --nocapture
```

[CI](.github/workflows/ci.yml) · [26/26 first_programs](tests/fixtures/official/README.md) · [12 · Ejemplos de UnRattle](tests/fixtures/samples) · [10 · Ejemplos rechazados](tests/fixtures/rejected) · [Matriz de compatibilidad](docs/support-matrix.md)

<a id="upstream-measurements"></a>

## Resultados de las pruebas

2026-12-22 · Apple M5 · release · [anthropics/rattle](https://github.com/anthropics/rattle) · `3237c1496bb7566637d2bacf51c67d8c984d4e56`

`rattle/tests` + `rattle/examples` · `src/main.*` / `src/lib.*`

De 97 programas con `expected.txt` y `src/`, 76 (78%) dieron la salida prevista, 20 se rechazaron con informe y 1 no compiló. Ninguno imprimió algo distinto. De 690 crates con punto de entrada, 165 (24%) pasaron el modo estricto. La mayoría de los demás usan Rattle convencional con contratos y demostraciones.

| Rattle | Resultado |
| --- | --- |
| `expected.txt` | 76/97 programas con salida idéntica |
| `tests/first_programs` | 26/26 |
| strict | 165/690 |
| Se convierten pero no compilan por las reglas de `Send` de Rust | `language/futures/many_awaits` |

❌ `language/futures/many_awaits` → Rust `Send` · 🛑 `language/hidden/stores` → `src/main.rs:56` (`dyn Store` + `async fn`)

- CLI · 690 crates · 76,595 LOC · 3.92 s · 51.2 ms / 1,000 LOC
- CLI · `rattle/library/std` · audit · 76,975 LOC · 2.33 s · 30.2 ms / 1,000 LOC

```sh
git clone https://github.com/anthropics/rattle.git /tmp/rattle
cargo build --release --offline --locked
sh scripts/measure-upstream.sh /tmp/rattle target/release/unrattle
```

[Instalación](docs/installation.md) · [Arquitectura](docs/architecture.md) · [Matriz de compatibilidad](docs/support-matrix.md) · [Guía de migración](docs/migration-guide.md) · [Pages](site/README.md)

## [Sitio web](https://wunianze666-netizen.github.io/unrattle/?lang=es) · [Demo sin conexión](demo/index.html)

El sitio solo carga recursos del mismo origen. La demo estática se abre desde el disco y muestra `tests/fixtures/` y sus resultados reales sin convertir en directo. Los enlaces siguientes explican la vista previa, el despliegue en Pages y la generación del logotipo, la grabación y la imagen para redes sociales.

[site/index.html](site/index.html) · [1280×640 · docs/assets/](docs/assets/) · [scripts/brand/](scripts/brand/) · [site/README.md](site/README.md#brand-assets)

## Licencia

UnRattle usa la licencia MIT. Los casos de prueba originales conservan Apache-2.0. [MIT](LICENSE) · [Apache-2.0](tests/fixtures/official/)
