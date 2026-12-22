<div align="center">

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · **Español** · [Deutsch](README.de.md) · [Français](README.fr.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-dark.svg" />
  <img src="docs/assets/logo.svg" alt="UnRattle" width="320" />
</picture>

### Convierte Rattle en un proyecto Cargo ejecutable de Rust 2024 con un solo comando.

En el navegador, arrastra un archivo o carpeta o importa un enlace .rt público de GitHub, revisa los archivos y descarga el ZIP.

Conversión local sin conexión · `MIGRATION.md` · `#![dialect(Rust)]`

**`unrattle new hello && unrattle hello --run`**

[![CI](https://github.com/wunianze666-netizen/unrattle/actions/workflows/ci.yml/badge.svg)](https://github.com/wunianze666-netizen/unrattle/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/wunianze666-netizen/unrattle?label=Release&color=b4470f)](https://github.com/wunianze666-netizen/unrattle/releases/latest)
[![License](https://img.shields.io/github/license/wunianze666-netizen/unrattle?label=License&color=4a505b)](LICENSE)
[![Rust](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fwunianze666-netizen%2Funrattle%2Fmain%2FCargo.toml&query=%24.package%5B%27rust-version%27%5D&label=Rust&suffix=%2B&color=b4470f)](Cargo.toml)

**[▶ Editor en línea](https://wunianze666-netizen.github.io/unrattle/playground/?lang=es) · [Inicio rápido](#quick-start) · [Instalación](docs/installation.md) · [Sitio web](https://wunianze666-netizen.github.io/unrattle/?lang=es) · [Matriz de compatibilidad](docs/support-matrix.md) · [Resultados de las pruebas](#upstream-measurements) · [Demo sin conexión](demo/index.html)**

[Historial de cambios](CHANGELOG.md) · [Cómo contribuir](CONTRIBUTING.md) · [Seguridad](SECURITY.md)

</div>

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/hero-dark.svg" />
  <img src="docs/assets/hero.svg" alt="word_frequency · 76/97 programas con salida idéntica · 10.7 ms por 1.000 líneas" width="1200" />
</picture>
</div>

<p align="center">
  <a href="https://wunianze666-netizen.github.io/unrattle/playground/?lang=es"><b>▶ Probar en el navegador</b></a>
  <br />
  <sub>WebAssembly se ejecuta en el navegador. Tu código nunca sale de esta página.</sub>
</p>

<p align="center">
  <a href="https://wunianze666-netizen.github.io/unrattle/playground/?lang=es">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="docs/assets/playground-dark.png" />
      <img src="docs/assets/playground.png" alt="Editor en línea · Código Rattle → Rust · MIGRATION.md" width="900" />
    </picture>
  </a>
</p>

<p align="center">
  <img src="docs/assets/terminal.gif" alt="Sesión de terminal · unrattle new → convert → cargo run · linear_drop.rt:3" width="860" />
  <br />
  <sub>Sesión de terminal · <a href="https://github.com/asciinema/agg">agg</a> · <a href="scripts/brand/gif.sh">scripts/brand/gif.sh</a> · new → convert → cargo run = expected.txt · strict → linear_drop.rt:3</sub>
</p>

> Las demostraciones no se transfieren. El Rust generado pierde las garantías formales de Rattle. El modo con comprobaciones solo verifica un patrón concreto de contrato en las llamadas que se ejecutan. Los archivos AnTT y las demostraciones complejas requieren migración manual. Se indican el archivo, la línea y el motivo sin traducirlos.

## `unrattle <target>` · v0.3.0

Sin `--out` se crea una carpeta junto a la entrada (`hello` → `hello-rs`, `foo.rt` → `foo-rs`) o en el directorio actual para una URL. Si ya existe, elige otra con `--out`. Tras la conversión, `--check` comprueba la compilación y `--run` ejecuta el programa. Si Cargo falla, se conserva el proyecto y se devuelve 1. Ambas opciones son incompatibles con `--audit`.

```sh
unrattle new hello
unrattle hello --run
unrattle hello --check --out hello-checked
unrattle https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/first_programs/word_frequency/src/main.rt --run
```

> **Comprueba y ejecuta solo código de confianza. Cargo funciona sin conexión y sin aislamiento.** Los archivos locales se procesan en el navegador. Solo las importaciones de GitHub contactan con raw.githubusercontent.com.

- CLI · `curl` · HTTPS · `github.com/…/blob/…/*.rt` / `raw.githubusercontent.com/…/*.rt` · 1 MiB · 15 s
- WebAssembly · UTF-8 · ≤ 256 × (`.rt`, `.rs`, `.antt`, `BUILD.bazel`) · ≤ 1 MiB
- `word_frequency` → `Words: 31` · `Sentences: 4` · `Average word length: 3.94`
- [`modules`](tests/fixtures/samples/modules) → ZIP → `cargo run --offline` → `total: 7.14`

## Editor en línea

El [editor en línea](https://wunianze666-netizen.github.io/unrattle/playground/?lang=es) ejecuta el mismo conversor que la CLI, compilado a WebAssembly. Pega código Rattle para ver al instante el Rust, el informe `MIGRATION.md` y las líneas rechazadas. Descarga el proyecto Cargo en un `.zip`. No se sube nada.

Edita Rattle a la izquierda para actualizar el Rust, `MIGRATION.md` y `Cargo.toml` a la derecha. Se resaltan las líneas rechazadas. Se usa `unrattle::project::migrate` de la CLI (`wasm/`). Prueba los tres modos con 12 ejemplos, 6 programas de `first_programs` y 4 casos de rechazo. Comparte el código en el fragmento de la URL. La interfaz ofrece ocho idiomas, sigue el idioma del navegador y el tema del sistema y recuerda la selección del menú o de `?lang=es`.

**2026-12-22 · Apple M5 · Chrome (headless) · WebAssembly**

- Linux / Pages v0.2.0 · `unrattle_wasm_bg.wasm` · 830,131 B · **266 KB (265,802 B, gzip -9)** · 273 KB (272,852 B, GitHub Pages, gzip) + 2.8 KB (JS, gzip)
- macOS v0.3.0 · 830,131 B → 266 KB (265,859 B, gzip -9)
- `rattle/library/std` · 76,975 LOC · 1.61 s · **21.0 ms / 1,000 LOC** (CLI 10.7 ms)
- El informe, `Cargo.toml` y los archivos fuente coinciden byte a byte con la CLI en los tres modos. Se verificaron 177/177 ejecuciones con todos los casos de CI y 2,070/2,070 con los 690 crates originales.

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
curl -fsSL https://raw.githubusercontent.com/wunianze666-netizen/unrattle/main/scripts/install.sh | sh
export PATH="$HOME/.local/bin:$PATH"
unrattle --version
```

Consulta la [guía de instalación](docs/installation.md) para Windows y la verificación SHA-256.

**2. `unrattle new`**

Crea un ejemplo o usa tu propio crate con `src/main.rt` o `src/lib.rt`. La versión v0.3.0 incluye `unrattle new` y correcciones en la migración. [Desde el código fuente](docs/installation.md#install-from-source)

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

Rust 1.88 o posterior. Las dependencias se incluyen para compilar sin conexión. Las dependencias están en `vendor/` y `.cargo/config.toml` redirige allí crates.io. Las 15 pruebas de integración de `tests/cli.rs` compilan y ejecutan los proyectos sin conexión. Comparan la salida estándar de 26 originales sin modificar y 12 ejemplos por área con `expected.txt` byte a byte. Los 10 rechazos deben indicar línea y motivo sin escribir archivos. También se comprueban ayuda, versión, uso incorrecto, códigos de salida, `new` y protección contra sobrescritura.

```sh
cargo fmt --check
cargo test --offline --locked -- --nocapture
```

[CI](.github/workflows/ci.yml) · [26/26 first_programs](tests/fixtures/official/README.md) · [12 · Ejemplos de UnRattle](tests/fixtures/samples) · [10 · Ejemplos rechazados](tests/fixtures/rejected) · [Matriz de compatibilidad](docs/support-matrix.md)

<a id="upstream-measurements"></a>

## Resultados de las pruebas

2026-12-22 · Apple M5 · release · [anthropics/rattle](https://github.com/anthropics/rattle) · `3237c1496bb7566637d2bacf51c67d8c984d4e56`

`rattle/tests` + `rattle/examples` · `src/main.*` / `src/lib.*`

De 97 programas con `expected.txt` y `src/`, 76 (78%) dieron la salida prevista, 19 se rechazaron con informe y 2 no compilaron. Ninguno imprimió algo distinto. De 690 crates con punto de entrada, 166 (24%) pasaron el modo estricto. La mayoría de los demás usan Rattle convencional con contratos y demostraciones.

| Rattle | Resultado |
| --- | --- |
| `expected.txt` | 76/97 programas con salida idéntica |
| `tests/first_programs` | 26/26 |
| strict | 166/690 |
| Se convierten pero no compilan por las reglas de `Send` y dyn de Rust | `language/futures/many_awaits`, `language/hidden/stores` |

En el primero, el futuro solo es `Send` en Rattle. En el segundo, un trait usado como `dyn` contiene una `async fn`. La comprobación sintáctica no los detecta. La medida global incluye el arranque de un proceso por crate.

- CLI · 690 crates · 76,595 LOC · 2.97 s · 38.8 ms / 1,000 LOC
- CLI · `rattle/library/std` · audit · 76,975 LOC · 0.82 s · 10.7 ms / 1,000 LOC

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
