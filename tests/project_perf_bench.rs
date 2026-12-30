//! Reproducible 50- and 200-file multi-module directory + ZIP benchmark.
//!
//! Fast sanity check (default `cargo test`): generates both projects, checks
//! the ZIP and directory pipelines produce identical Cargo projects, and that
//! the generated sources are well-formed.
//!
//! Timing bench (opt-in, use a release build):
//!
//! ```sh
//! cargo test --release --locked --test project_perf_bench -- --ignored --nocapture
//! ```
//!
//! Set `UNRATTLE_BENCH_ROUNDS` (default 7) to change the number of rounds, and
//! `UNRATTLE_BENCH_BIN` to time another `unrattle` binary (e.g. a baseline).

#[path = "../src/zip_read.rs"]
#[allow(dead_code)]
mod zip_read;

use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use unrattle::convert::Mode;
use unrattle::project::{self, Input, Migration, SourceFile};
use zip_read::{Limits, ZipArchive};

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "unrattle-bench-{tag}-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => panic!("{e}"),
            }
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn module_source(id: usize) -> String {
    format!(
        r#"#![dialect(Rust)]

#[derive(Debug, Clone, PartialEq)]
pub struct Item{id} {{
    pub id: u32,
    pub name: String,
    pub weights: Vec<u32>,
}}

pub enum Kind{id} {{
    Empty,
    One(u32),
    Pair(u32, u32),
}}

impl Kind{id} {{
    pub fn total(&self) -> u32 {{
        match self {{
            Kind{id}::Empty => 0,
            Kind{id}::One(a) => *a,
            Kind{id}::Pair(a, b) => a + b,
        }}
    }}
}}

impl Item{id} {{
    pub fn new(id: u32) -> Self {{
        let weights: Vec<u32> = (0..8).map(|w| w * id + {seed}).collect();
        Self {{ id, name: format!("item-{{}}", id), weights }}
    }}

    pub fn score(&self) -> u32 {{
        let mut acc = 0u32;
        for (idx, w) in self.weights.iter().enumerate() {{
            if idx % 2 == 0 {{
                acc = acc.wrapping_add(*w);
            }} else {{
                acc = acc.wrapping_sub(*w / 2);
            }}
        }}
        acc.wrapping_add(self.name.len() as u32)
    }}
}}

pub fn run() -> u32 {{
    let items: Vec<Item{id}> = (1..5).map(Item{id}::new).collect();
    let kinds = [Kind{id}::Empty, Kind{id}::One(3), Kind{id}::Pair(4, 5)];
    let k: u32 = kinds.iter().map(Kind{id}::total).sum();
    items.iter().map(Item{id}::score).fold(k, u32::wrapping_add)
}}
"#,
        seed = id + 1
    )
}

/// `src/main.rt` + groups of `gN/mod.rt` with up to 9 `gN/mK.rt` modules each,
/// `file_count` source files in total. Returns sorted (relative path, text).
fn generate(file_count: usize) -> Vec<(String, String)> {
    let mut files = Vec::with_capacity(file_count);
    let mut count = 1;
    let mut groups = 0;
    while count < file_count {
        count += 1;
        let mut mods = Vec::new();
        while mods.len() < 9 && count < file_count {
            let m = mods.len();
            files.push((
                format!("src/g{groups}/m{m}.rt"),
                module_source(groups * 100 + m),
            ));
            mods.push(m);
            count += 1;
        }
        let mut text = String::from("#![dialect(Rust)]\n");
        for m in &mods {
            text.push_str(&format!("pub mod m{m};\n"));
        }
        text.push_str("\npub fn run_all() -> u32 {\n    let mut t = 0u32;\n");
        for m in &mods {
            text.push_str(&format!("    t = t.wrapping_add(m{m}::run());\n"));
        }
        text.push_str("    t\n}\n");
        files.push((format!("src/g{groups}/mod.rt"), text));
        groups += 1;
    }
    let mut main = String::from("#![dialect(Rust)]\n");
    for g in 0..groups {
        main.push_str(&format!("mod g{g};\n"));
    }
    main.push_str("\nfn main() {\n    let mut t = 0u32;\n");
    for g in 0..groups {
        main.push_str(&format!("    t = t.wrapping_add(g{g}::run_all());\n"));
    }
    main.push_str("    println!(\"{t}\");\n}\n");
    files.push(("src/main.rt".into(), main));
    files.sort();
    assert_eq!(files.len(), file_count);
    files
}

fn write_dir(root: &Path, files: &[(String, String)]) {
    for (rel, text) in files {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
}

/// Stored ZIP with a GitHub-style `<repo>-main/` wrapper directory.
fn build_zip(prefix: &str, files: &[(String, String)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (rel, text) in files {
        let name = format!("{prefix}/{rel}");
        let data = text.as_bytes();
        let crc = zip_read::crc32(data);
        let offset = out.len() as u32;
        for (buf, cd) in [(&mut out, false), (&mut central, true)] {
            if cd {
                buf.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
                buf.extend_from_slice(&20u16.to_le_bytes());
            } else {
                buf.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            }
            buf.extend_from_slice(&20u16.to_le_bytes());
            buf.extend_from_slice(&[0; 8]); // flags, method, time, date
            buf.extend_from_slice(&crc.to_le_bytes());
            buf.extend_from_slice(&(data.len() as u32).to_le_bytes());
            buf.extend_from_slice(&(data.len() as u32).to_le_bytes());
            buf.extend_from_slice(&(name.len() as u16).to_le_bytes());
            buf.extend_from_slice(&0u16.to_le_bytes());
            if cd {
                // comment len, disk start, internal attrs (2 bytes each), external attrs (4)
                buf.extend_from_slice(&[0; 10]);
                buf.extend_from_slice(&offset.to_le_bytes());
            }
            buf.extend_from_slice(name.as_bytes());
            if !cd {
                buf.extend_from_slice(data);
            }
        }
    }
    let cd_offset = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// Reads every regular entry of a wrapped archive into a directory `Input`.
fn zip_input(zip: &[u8], package: &str) -> Input {
    let mut archive = ZipArchive::open(Cursor::new(zip), Limits::default()).unwrap();
    let mut files = Vec::with_capacity(archive.entries().len());
    for idx in 0..archive.entries().len() {
        let entry = &archive.entries()[idx];
        if entry.is_dir || entry.is_symlink {
            continue;
        }
        let rel = entry.name.split_once('/').unwrap().1.to_owned();
        let bytes = archive.read_entry(idx).unwrap();
        files.push(SourceFile {
            path: PathBuf::from(rel),
            text: project::decode_source(bytes),
        });
    }
    Input {
        directory: true,
        files,
        build_bazel: None,
        package: package.into(),
    }
}

fn dir_input(files: &[(String, String)], package: &str) -> Input {
    Input {
        directory: true,
        files: files
            .iter()
            .map(|(rel, text)| SourceFile {
                path: PathBuf::from(rel),
                text: Ok(text.clone()),
            })
            .collect(),
        build_bazel: None,
        package: package.into(),
    }
}

fn write_project(out: &Path, migration: &Migration) {
    fs::create_dir(out).unwrap();
    fs::write(out.join("MIGRATION.md"), &migration.report).unwrap();
    fs::write(out.join("Cargo.toml"), &migration.manifest).unwrap();
    for (rel, text) in &migration.files {
        let path = out.join("src").join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
    }
}

#[test]
fn bench_projects_convert_identically_from_directory_and_zip() {
    for count in [50, 200] {
        let files = generate(count);
        let zip = build_zip(&format!("proj{count}-main"), &files);
        let from_zip = project::migrate(zip_input(&zip, "bench"), Mode::Strict);
        let from_dir = project::migrate(dir_input(&files, "bench"), Mode::Strict);
        assert!(from_zip.write, "{}", from_zip.report);
        assert_eq!(from_zip.counts, [count, 0, 0, 0]);
        assert_eq!(from_zip.report, from_dir.report);
        assert_eq!(from_zip.manifest, from_dir.manifest);
        assert_eq!(from_zip.files, from_dir.files);
        assert_eq!(from_zip.files.len(), count);
        // Repeated runs are deterministic despite parallel conversion.
        let again = project::migrate(dir_input(&files, "bench"), Mode::Strict);
        assert_eq!(again.report, from_dir.report);
        assert_eq!(again.files, from_dir.files);
    }
}

#[test]
fn bench_cli_directory_conversion_matches_library_output() {
    let s = Scratch::new("cli");
    let files = generate(50);
    let input = s.0.join("bench");
    write_dir(&input, &files);
    let out = s.0.join("out");
    let status = Command::new(env!("CARGO_BIN_EXE_unrattle"))
        .env("UNRATTLE_NO_UPDATE_CHECK", "1")
        .args(["convert", "--quiet"])
        .arg(&input)
        .arg("--out")
        .arg(&out)
        .status()
        .unwrap();
    assert!(status.success());
    let migration = project::migrate(dir_input(&files, "bench"), Mode::Strict);
    assert_eq!(
        fs::read_to_string(out.join("MIGRATION.md")).unwrap(),
        migration.report
    );
    for (rel, text) in &migration.files {
        assert_eq!(
            &fs::read_to_string(out.join("src").join(rel)).unwrap(),
            text
        );
    }
}

fn percentile(sorted: &[Duration], pct: f64) -> Duration {
    let rank = ((pct / 100.0) * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

fn report(label: &str, files: usize, loc: usize, mut samples: Vec<Duration>) {
    samples.sort();
    let p50 = percentile(&samples, 50.0);
    let p95 = percentile(&samples, 95.0);
    println!(
        "{label:<28} files={files:<4} loc={loc:<6} rounds={:<3} p50={:>8.2}ms p95={:>8.2}ms throughput={:>8.0} files/s loc/s={:>10.0}",
        samples.len(),
        p50.as_secs_f64() * 1e3,
        p95.as_secs_f64() * 1e3,
        files as f64 / p50.as_secs_f64(),
        loc as f64 / p50.as_secs_f64(),
    );
}

#[test]
#[ignore = "timing benchmark; run with --release -- --ignored --nocapture"]
fn bench_50_and_200_file_directory_and_zip_pipelines() {
    let rounds: usize = std::env::var("UNRATTLE_BENCH_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(7)
        .max(1);
    let bin = std::env::var_os("UNRATTLE_BENCH_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_unrattle")));
    let s = Scratch::new("timing");
    println!("binary: {}", bin.display());
    for count in [50, 200] {
        let files = generate(count);
        let input = s.0.join(format!("proj{count}"));
        write_dir(&input, &files);
        let zip = build_zip(&format!("proj{count}-main"), &files);

        // CLI directory conversion (process spawn + walk + convert + write).
        let mut cli = Vec::new();
        for round in 0..rounds + 1 {
            let out = s.0.join(format!("cli-{count}-{round}"));
            let start = Instant::now();
            let status = Command::new(&bin)
                .env("UNRATTLE_NO_UPDATE_CHECK", "1")
                .args(["convert", "--quiet"])
                .arg(&input)
                .arg("--out")
                .arg(&out)
                .stdout(Stdio::null())
                .status()
                .unwrap();
            let elapsed = start.elapsed();
            assert!(status.success());
            if round > 0 {
                cli.push(elapsed); // round 0 warms the page cache
            }
            let _ = fs::remove_dir_all(&out);
        }
        let loc = files.iter().map(|(_, text)| text.lines().count()).sum();
        report("cli directory", count, loc, cli);

        // ZIP -> Cargo project pipeline (read + inflate + CRC + convert + write).
        let mut zip_pipeline = Vec::new();
        let mut zip_read_only = Vec::new();
        let mut convert_only = Vec::new();
        let mut write_only = Vec::new();
        for round in 0..rounds + 1 {
            let out = s.0.join(format!("zip-{count}-{round}"));
            let start = Instant::now();
            let input = zip_input(&zip, "bench");
            let read = start.elapsed();
            let convert_start = Instant::now();
            let migration = project::migrate(input, Mode::Strict);
            let converted = convert_start.elapsed();
            let write_start = Instant::now();
            write_project(&out, &migration);
            let written = write_start.elapsed();
            let elapsed = start.elapsed();
            if round > 0 {
                zip_pipeline.push(elapsed);
                zip_read_only.push(read);
                convert_only.push(converted);
                write_only.push(written);
            }
            let _ = fs::remove_dir_all(&out);
        }
        report("zip pipeline (in-process)", count, loc, zip_pipeline);
        report("zip read+inflate+crc", count, loc, zip_read_only);
        report("phase convert", count, loc, convert_only);
        report("phase disk write", count, loc, write_only);
    }
}
