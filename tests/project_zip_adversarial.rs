//! Adversarial resilience tests for the ZIP reader, directory conversion, and
//! the update cache. Runs in the default `cargo test --locked`.
//!
//! The ZIP reader lives in the `unrattle` binary (not the library), so it is
//! compiled into this test directly from source.

#[path = "../src/zip_read.rs"]
#[allow(dead_code)]
mod zip_read;

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use unrattle::convert::Mode;
use unrattle::project::{self, Input, SourceFile};
use zip_read::{Limits, ZipArchive};

// ---------- helpers ----------

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "unrattle-adv-{tag}-{}-{}",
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
        #[cfg(unix)]
        restore_writable(&self.0);
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(unix)]
fn restore_writable(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = fs::symlink_metadata(dir)
        && meta.is_dir()
    {
        let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o755));
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                restore_writable(&entry.path());
            }
        }
    }
}

fn unrattle() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_unrattle"));
    cmd.env("UNRATTLE_NO_UPDATE_CHECK", "1")
        .env("UNRATTLE_OFFLINE", "1")
        .stdin(Stdio::null());
    cmd
}

/// Runs `cmd`, killing it and failing the test if it does not exit in time.
fn output_within(mut cmd: Command, limit: Duration) -> Output {
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let start = Instant::now();
    loop {
        if child.try_wait().unwrap().is_some() {
            return child.wait_with_output().unwrap();
        }
        if start.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            panic!("command did not finish within {limit:?}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn write_crate(root: &Path) {
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("src/main.rt"),
        "#![dialect(Rust)]\nmod util;\nfn main() { println!(\"{}\", util::n()); }\n",
    )
    .unwrap();
    fs::write(root.join("src/util.rt"), "pub fn n() -> u8 { 7 }\n").unwrap();
}

/// Snapshot of every file under `root` as (relative path, bytes), sorted.
fn tree(root: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(base, &path, out);
            } else {
                let rel = path
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                out.push((rel, fs::read(&path).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

// ---------- minimal ZIP writer (stored + raw DEFLATE payloads) ----------

struct ZipFile<'a> {
    name: &'a [u8],
    method: u16,
    payload: Vec<u8>,
    crc: u32,
    uncompressed: u32,
    external_attr: u32,
}

impl<'a> ZipFile<'a> {
    fn stored(name: &'a str, data: &[u8]) -> Self {
        Self {
            name: name.as_bytes(),
            method: 0,
            payload: data.to_vec(),
            crc: zip_read::crc32(data),
            uncompressed: data.len() as u32,
            external_attr: 0,
        }
    }

    fn deflated(name: &'a str, payload: Vec<u8>, real: &[u8]) -> Self {
        Self {
            name: name.as_bytes(),
            method: 8,
            payload,
            crc: zip_read::crc32(real),
            uncompressed: real.len() as u32,
            external_attr: 0,
        }
    }
}

fn build_zip(files: &[ZipFile<'_>]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for f in files {
        let offset = out.len() as u32;
        let header = |buf: &mut Vec<u8>, central_dir: bool| {
            if central_dir {
                buf.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
                buf.extend_from_slice(&20u16.to_le_bytes()); // made by
            } else {
                buf.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            }
            buf.extend_from_slice(&20u16.to_le_bytes()); // needed
            buf.extend_from_slice(&0u16.to_le_bytes()); // flags
            buf.extend_from_slice(&f.method.to_le_bytes());
            buf.extend_from_slice(&0u32.to_le_bytes()); // time + date
            buf.extend_from_slice(&f.crc.to_le_bytes());
            buf.extend_from_slice(&(f.payload.len() as u32).to_le_bytes());
            buf.extend_from_slice(&f.uncompressed.to_le_bytes());
            buf.extend_from_slice(&(f.name.len() as u16).to_le_bytes());
            buf.extend_from_slice(&0u16.to_le_bytes()); // extra
            if central_dir {
                buf.extend_from_slice(&0u16.to_le_bytes()); // comment
                buf.extend_from_slice(&0u16.to_le_bytes()); // disk
                buf.extend_from_slice(&0u16.to_le_bytes()); // internal attr
                buf.extend_from_slice(&f.external_attr.to_le_bytes());
                buf.extend_from_slice(&offset.to_le_bytes());
            }
            buf.extend_from_slice(f.name);
        };
        header(&mut out, false);
        out.extend_from_slice(&f.payload);
        header(&mut central, true);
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

/// LSB-first bit writer for hand-built fixed-Huffman DEFLATE streams.
struct Bits {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl Bits {
    fn new() -> Self {
        Self {
            out: Vec::new(),
            acc: 0,
            n: 0,
        }
    }

    fn put(&mut self, value: u32, len: u32) {
        self.acc |= (value as u64) << self.n;
        self.n += len;
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }

    /// Huffman codes are packed MSB-first.
    fn put_code(&mut self, code: u32, len: u32) {
        self.put(code.reverse_bits() >> (32 - len), len);
    }

    fn finish(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.out.push(self.acc as u8);
        }
        self.out
    }
}

/// Fixed-Huffman stream: literal `b'a'`, then `runs` matches of length 258 at
/// distance 1. Expands to `1 + 258 * runs` bytes from ~`runs * 1.1` bytes —
/// a real high-ratio bomb payload, not just a forged header.
fn deflate_run_of_a(runs: usize) -> (Vec<u8>, Vec<u8>) {
    let mut bits = Bits::new();
    bits.put(1, 1); // BFINAL
    bits.put(1, 2); // BTYPE = fixed
    bits.put_code(0x30 + u32::from(b'a'), 8); // literal 0..=143: 8 bits
    for _ in 0..runs {
        bits.put_code(0b1100_0101, 8); // length symbol 285 (= 258): 8 bits
        bits.put_code(0, 5); // distance code 0 (= 1)
    }
    bits.put_code(0, 7); // end of block (256): 7 zero bits
    let real = vec![b'a'; 1 + 258 * runs];
    (bits.finish(), real)
}

// ---------- ZIP reader ----------

#[test]
fn zip_slip_absolute_unc_drive_and_nul_paths_are_rejected_at_open() {
    for bad in [
        "../escape.rt",
        "..\\escape.rt",
        "repo/../../escape.rt",
        "repo\\..\\..\\escape.rt",
        "repo/./main.rt",
        "/etc/passwd",
        "\\Windows\\win.ini",
        "\\\\server\\share\\x.rt",
        "//server/share/x.rt",
        "C:/x.rt",
        "c:\\x.rt",
        "repo/src/main.rt\0.txt",
        "repo/src/\u{1}.rt",
        "repo//main.rt",
        "repo/ads.rt:stream",
    ] {
        let zip = build_zip(&[ZipFile::stored(bad, b"x")]);
        let err = ZipArchive::open(Cursor::new(zip), Limits::default())
            .err()
            .unwrap_or_else(|| panic!("unsafe path accepted: {bad:?}"));
        assert!(!err.is_empty(), "{bad:?}");
    }
}

#[test]
fn zip_symlink_entries_are_never_read_as_file_contents() {
    let mut link = ZipFile::stored("repo/src/main.rt", b"/etc/passwd");
    link.external_attr = 0o120777 << 16;
    let zip = build_zip(&[link]);
    let mut archive = ZipArchive::open(Cursor::new(zip), Limits::default()).unwrap();
    assert!(archive.entries()[0].is_symlink);
    let err = archive.read_entry(0).unwrap_err();
    assert!(err.contains("symbolic link"), "{err}");
    // Only the bounded link-target string is readable, never host files.
    assert_eq!(archive.read_symlink_target(0).unwrap(), "/etc/passwd");
}

#[test]
fn zip_exact_and_separator_duplicates_are_rejected() {
    for (a, b) in [
        ("repo/src/main.rt", "repo/src/main.rt"),
        ("repo\\src\\main.rt", "repo/src/main.rt"),
        ("repo/src/", "repo/src"),
    ] {
        let zip = build_zip(&[ZipFile::stored(a, b"1"), ZipFile::stored(b, b"2")]);
        let err = ZipArchive::open(Cursor::new(zip), Limits::default())
            .err()
            .unwrap_or_else(|| panic!("duplicate accepted: {a} / {b}"));
        assert!(err.contains("duplicate"), "{err}");
    }
}

#[test]
fn zip_case_folded_duplicates_block_conversion_without_any_overwrite() {
    // ZIP treats `Util.rt` and `util.rt` as distinct names and UnRattle never
    // extracts entries to disk, so the archive opens; the project layer must
    // then reject the case-colliding *output* paths before anything is written.
    let zip = build_zip(&[
        ZipFile::stored(
            "repo/src/main.rt",
            b"#![dialect(Rust)]\nmod util;\nfn main() {}\n",
        ),
        ZipFile::stored("repo/src/util.rt", b"pub fn a() {}\n"),
        ZipFile::stored("repo/src/Util.rt", b"pub fn b() {}\n"),
    ]);
    let mut archive = ZipArchive::open(Cursor::new(zip), Limits::default()).unwrap();
    let mut files = Vec::new();
    for idx in 0..archive.entries().len() {
        let name = archive.entries()[idx].name.clone();
        let bytes = archive.read_entry(idx).unwrap();
        files.push(SourceFile {
            path: PathBuf::from(name.strip_prefix("repo/").unwrap()),
            text: project::decode_source(bytes),
        });
    }
    let migration = project::migrate(
        Input {
            directory: true,
            files,
            build_bazel: None,
            package: "repo".into(),
        },
        Mode::Strict,
    );
    assert!(!migration.write, "case collision must block strict output");
    assert!(
        migration
            .entries
            .iter()
            .any(|e| e.code == "UR4007" && e.message.contains("case-colliding")),
        "{}",
        migration.report
    );
}

#[test]
fn zip_bomb_forged_declared_ratio_is_rejected_before_inflating() {
    // 20 bytes of payload claiming to expand to 4 MiB (> 1032:1, impossible
    // for DEFLATE) is refused before any output buffer is allocated.
    let (payload, _) = deflate_run_of_a(16);
    let mut forged = ZipFile::deflated("repo/src/main.rt", payload, b"");
    forged.uncompressed = 4 * 1024 * 1024;
    let zip = build_zip(&[forged]);
    let mut archive = ZipArchive::open(Cursor::new(zip), Limits::default()).unwrap();
    let err = archive.read_entry(0).unwrap_err();
    assert!(err.contains("expansion ratio"), "{err}");
}

#[test]
fn zip_bomb_actual_stream_is_capped_at_declared_size_while_inflating() {
    // A real stream inflating to ~258 KB whose header declares only 1 KiB:
    // decompression must stop at the declared size, not after expanding it all.
    let (payload, real) = deflate_run_of_a(1000);
    assert!(real.len() > 250_000);
    let mut lying = ZipFile::deflated("repo/src/main.rt", payload.clone(), &real[..1024]);
    lying.uncompressed = 1024;
    let zip = build_zip(&[lying]);
    let mut archive = ZipArchive::open(Cursor::new(zip), Limits::default()).unwrap();
    let err = archive.read_entry(0).unwrap_err();
    assert!(err.contains("exceeds declared size"), "{err}");

    // The same honest stream decodes exactly, so the cap is not a false positive.
    let zip = build_zip(&[ZipFile::deflated("repo/src/main.rt", payload, &real)]);
    let mut archive = ZipArchive::open(Cursor::new(zip), Limits::default()).unwrap();
    assert_eq!(archive.read_entry(0).unwrap(), real);
}

#[test]
fn zip_per_file_and_total_extraction_limits_hold_across_entries() {
    let big = vec![b'x'; 4096];
    let zip = build_zip(&[
        ZipFile::stored("repo/a.rt", &big),
        ZipFile::stored("repo/b.rt", &big),
        ZipFile::stored("repo/c.rt", &big),
    ]);
    let limits = Limits {
        max_entries: 10,
        max_file_bytes: 4096,
        max_total_bytes: 8192,
    };
    let mut archive = ZipArchive::open(Cursor::new(zip), limits).unwrap();
    archive.read_entry(0).unwrap();
    archive.read_entry(1).unwrap();
    let err = archive.read_entry(2).unwrap_err();
    assert!(err.contains("exceeds limit"), "{err}");
}

#[test]
fn zip_truncated_and_corrupted_central_directories_fail_cleanly() {
    let good = build_zip(&[
        ZipFile::stored("repo/src/main.rt", b"#![dialect(Rust)]\nfn main() {}\n"),
        ZipFile::stored("repo/src/util.rt", b"pub fn n() {}\n"),
    ]);
    assert!(ZipArchive::open(Cursor::new(good.clone()), Limits::default()).is_ok());

    // Every truncation length must yield an error, never a panic or a hang.
    for len in 0..good.len() {
        let _ = ZipArchive::open(Cursor::new(good[..len].to_vec()), Limits::default())
            .err()
            .unwrap_or_else(|| panic!("truncated archive ({len} bytes) accepted"));
    }

    // Flipping any single byte of the central directory / EOCD must not panic;
    // a payload byte flip must surface as a CRC error rather than bad data.
    let cd_start = good
        .windows(4)
        .position(|w| w == 0x0201_4b50u32.to_le_bytes())
        .unwrap();
    for pos in cd_start..good.len() {
        for flip in [0x01u8, 0x80, 0xFF] {
            let mut bad = good.clone();
            bad[pos] ^= flip;
            if let Ok(mut archive) = ZipArchive::open(Cursor::new(bad), Limits::default()) {
                for idx in 0..archive.entries().len() {
                    let _ = archive.read_entry(idx);
                }
            }
        }
    }
    let mut bad_payload = good.clone();
    let payload_pos = good.windows(6).position(|w| w == b"#![dia").unwrap();
    bad_payload[payload_pos] ^= 0x20;
    let mut archive = ZipArchive::open(Cursor::new(bad_payload), Limits::default()).unwrap();
    assert!(archive.read_entry(0).unwrap_err().contains("CRC-32"));
}

#[test]
fn zip_corrupted_deflate_streams_never_panic() {
    let (payload, real) = deflate_run_of_a(64);
    let mut state = 0x9E37_79B9u32;
    for _ in 0..2000 {
        let mut bad = payload.clone();
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let pos = state as usize % bad.len();
        bad[pos] ^= (state >> 24) as u8 | 1;
        let _ = zip_read::inflate_raw(&bad, real.len());
    }
    // Random junk of every small length must also fail cleanly.
    for len in 0..64 {
        let junk: Vec<u8> = (0..len).map(|i| (i * 37 + 11) as u8).collect();
        let _ = zip_read::inflate_raw(&junk, 1 << 16);
    }
}

// ---------- directory conversion ----------

#[cfg(unix)]
#[test]
fn symlink_cycles_and_dangling_links_fail_fast_without_output() {
    use std::os::unix::fs::symlink;
    type Setup = fn(&Path);
    let s = Scratch::new("symlinks");
    let cases: [(&str, Setup); 3] = [
        ("file-cycle", |src| {
            symlink("b.rt", src.join("a.rt")).unwrap();
            symlink("a.rt", src.join("b.rt")).unwrap();
        }),
        ("dir-loop", |src| symlink("..", src.join("loop")).unwrap()),
        ("dangling", |src| {
            symlink("missing.rt", src.join("gone.rt")).unwrap()
        }),
    ];
    for (name, setup) in cases {
        let input = s.0.join(name);
        write_crate(&input);
        setup(&input.join("src"));
        let out = s.0.join(format!("{name}-out"));
        let mut cmd = unrattle();
        cmd.arg("convert").arg(&input).arg("--out").arg(&out);
        let result = output_within(cmd, Duration::from_secs(30));
        assert!(!result.status.success(), "{name} must fail");
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(stderr.contains("symlink"), "{name}: {stderr}");
        assert!(!out.exists(), "{name} must not create output");
    }
}

#[test]
fn unicode_space_and_quote_paths_convert_and_compile_paths_stay_intact() {
    let s = Scratch::new("unicode");
    // Windows rejects ASCII double quotes in directory names (ERROR_INVALID_NAME).
    #[cfg(windows)]
    let input = s.0.join("项目 it's “quoted” dir");
    #[cfg(not(windows))]
    let input = s.0.join("项目 it's \"quoted\" dir");
    write_crate(&input);
    fs::write(
        input.join("src/main.rt"),
        "#![dialect(Rust)]\nmod util;\nfn main() { println!(\"Grüße {}\", util::n()); }\n",
    )
    .unwrap();
    let out = s.0.join("输出 out dir 'q'");
    let result = unrattle()
        .arg("convert")
        .arg(&input)
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(out.join("Cargo.toml").is_file());
    assert!(
        fs::read_to_string(out.join("src/main.rs"))
            .unwrap()
            .contains("Grüße")
    );
    assert!(out.join("src/util.rs").is_file());
}

#[test]
fn existing_output_is_never_clobbered_or_half_written() {
    let s = Scratch::new("noclobber");
    let input = s.0.join("crate");
    write_crate(&input);

    // A non-empty directory and a regular file at --out both stay byte-identical.
    let dir_out = s.0.join("busy");
    fs::create_dir(&dir_out).unwrap();
    fs::write(dir_out.join("Cargo.toml"), "precious = true\n").unwrap();
    let file_out = s.0.join("file-out");
    fs::write(&file_out, "keep me\n").unwrap();
    for out in [&dir_out, &file_out] {
        let before = fs::read(if out.is_dir() {
            out.join("Cargo.toml")
        } else {
            out.to_path_buf()
        })
        .unwrap();
        let result = unrattle()
            .arg("convert")
            .arg(&input)
            .arg("--out")
            .arg(out)
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("never overwrites"));
        let after = fs::read(if out.is_dir() {
            out.join("Cargo.toml")
        } else {
            out.to_path_buf()
        })
        .unwrap();
        assert_eq!(before, after);
    }
    assert_eq!(fs::read_dir(&dir_out).unwrap().count(), 1);
    assert_no_staging_dirs(&s.0);
}

#[cfg(unix)]
#[test]
fn read_only_output_locations_fail_with_guidance_and_no_partial_files() {
    use std::os::unix::fs::PermissionsExt;
    let s = Scratch::new("readonly");
    let input = s.0.join("crate");
    write_crate(&input);
    let ro_parent = s.0.join("ro-parent");
    fs::create_dir(&ro_parent).unwrap();
    let ro_empty = s.0.join("ro-empty");
    fs::create_dir(&ro_empty).unwrap();
    for dir in [&ro_parent, &ro_empty] {
        fs::set_permissions(dir, fs::Permissions::from_mode(0o555)).unwrap();
    }
    // Root ignores permission bits; nothing meaningful to assert there.
    if fs::write(ro_parent.join("probe"), "").is_ok() {
        return;
    }
    for out in [ro_parent.join("out"), ro_empty.clone()] {
        let result = unrattle()
            .arg("convert")
            .arg(&input)
            .arg("--out")
            .arg(&out)
            .output()
            .unwrap();
        assert!(!result.status.success());
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            stderr.contains("permission") || stderr.contains("read-only"),
            "{stderr}"
        );
    }
    assert_eq!(fs::read_dir(&ro_parent).unwrap().count(), 0);
    assert_eq!(fs::read_dir(&ro_empty).unwrap().count(), 0);
}

fn assert_no_staging_dirs(dir: &Path) {
    let stray: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(".unrattle-"))
        .collect();
    assert!(stray.is_empty(), "leftover staging dirs: {stray:?}");
}

#[test]
fn concurrent_processes_produce_identical_output_and_one_winner_per_target() {
    let s = Scratch::new("concurrent");
    let input = s.0.join("crate");
    write_crate(&input);

    // Distinct outputs: every process succeeds with byte-identical projects.
    let children: Vec<_> = (0..8)
        .map(|i| {
            unrattle()
                .arg("convert")
                .arg(&input)
                .arg("--out")
                .arg(s.0.join(format!("out-{i}")))
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    for child in children {
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let reference = tree(&s.0.join("out-0"));
    assert!(reference.iter().any(|(p, _)| p.ends_with("main.rs")));
    for i in 1..8 {
        assert_eq!(tree(&s.0.join(format!("out-{i}"))), reference);
    }

    // One shared output: exactly one process wins and the result is complete.
    let shared = s.0.join("shared");
    let children: Vec<_> = (0..8)
        .map(|_| {
            unrattle()
                .arg("convert")
                .arg(&input)
                .arg("--out")
                .arg(&shared)
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let mut winners = 0;
    for child in children {
        let out = child.wait_with_output().unwrap();
        if out.status.success() {
            winners += 1;
        } else {
            let stderr = String::from_utf8_lossy(&out.stderr);
            assert!(stderr.contains("already exists"), "{stderr}");
        }
    }
    assert_eq!(winners, 1);
    assert_eq!(tree(&shared), reference);
    assert_no_staging_dirs(&s.0);
}

// ---------- update cache ----------

fn corrupt_cache_dirs(root: &Path) -> Vec<(&'static str, PathBuf)> {
    let mut dirs = Vec::new();
    let make = |name: &'static str, config: &[u8], state: &[u8]| {
        let dir = root.join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("config.toml"), config).unwrap();
        fs::write(dir.join("update-state.toml"), state).unwrap();
        (name, dir)
    };
    dirs.push(make(
        "non-utf8",
        b"\xff\xfe\x00auto_update_check = \xc3\x28\n",
        b"\x80\x81last_checked_unix = 1\n",
    ));
    dirs.push(make(
        "truncated",
        b"auto_update_check = tr",
        b"latest_version = \"9.9",
    ));
    dirs.push(make(
        "garbage-values",
        b"auto_update_check = maybe\nskip_version = \"v1.2.3.4\\\"\n",
        b"last_checked_unix = 99999999999999999999999\nlatest_version = \"99999999999999999999999.0.0\"\nlatest_url = \"javascript:alert(1)\"\n",
    ));
    dirs.push(make("oversized", &vec![b'#'; 2 * 1024 * 1024], b""));
    let as_dirs = root.join("directories");
    fs::create_dir_all(as_dirs.join("config.toml")).unwrap();
    fs::create_dir_all(as_dirs.join("update-state.toml")).unwrap();
    dirs.push(("directories", as_dirs));
    dirs
}

#[test]
fn corrupt_update_cache_never_panics_or_blocks_conversion() {
    let s = Scratch::new("cache");
    let input = s.0.join("crate");
    write_crate(&input);
    for (name, dir) in corrupt_cache_dirs(&s.0) {
        let env = |cmd: &mut Command| {
            cmd.env("UNRATTLE_CONFIG_DIR", &dir)
                .env("UNRATTLE_CACHE_DIR", &dir)
                .env_remove("UNRATTLE_NO_UPDATE_CHECK");
        };
        let mut convert = unrattle();
        env(&mut convert);
        convert
            .arg("convert")
            .arg(&input)
            .arg("--out")
            .arg(s.0.join(format!("out-{name}")));
        let out = output_within(convert, Duration::from_secs(30));
        assert!(
            out.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&out.stderr)
        );

        for args in [
            &["update", "--status"][..],
            &["doctor", "--offline", "--json"],
        ] {
            let mut cmd = unrattle();
            env(&mut cmd);
            cmd.args(args);
            let out = output_within(cmd, Duration::from_secs(30));
            let stderr = String::from_utf8_lossy(&out.stderr);
            assert!(!stderr.contains("panicked"), "{name} {args:?}: {stderr}");
            assert!(out.status.code().is_some(), "{name} {args:?} crashed");
        }
    }
}

#[cfg(unix)]
#[test]
fn fifo_update_cache_files_do_not_hang_the_cli() {
    let s = Scratch::new("fifo");
    let dir = s.0.join("cfg");
    fs::create_dir(&dir).unwrap();
    for name in ["config.toml", "update-state.toml"] {
        let status = Command::new("mkfifo")
            .arg(dir.join(name))
            .status()
            .expect("mkfifo");
        assert!(status.success());
    }
    let input = s.0.join("crate");
    write_crate(&input);
    let commands: [&[&str]; 3] = [
        &["update", "--status"],
        &["doctor", "--offline", "--json"],
        &["update", "--disable", "--offline"],
    ];
    for args in commands {
        let mut cmd = unrattle();
        cmd.env("UNRATTLE_CONFIG_DIR", &dir)
            .env("UNRATTLE_CACHE_DIR", &dir)
            .args(args);
        let out = output_within(cmd, Duration::from_secs(20));
        assert!(
            !String::from_utf8_lossy(&out.stderr).contains("panicked"),
            "{args:?}"
        );
    }
    let mut convert = unrattle();
    convert
        .env("UNRATTLE_CONFIG_DIR", &dir)
        .env("UNRATTLE_CACHE_DIR", &dir)
        .arg("convert")
        .arg(&input)
        .arg("--out")
        .arg(s.0.join("out"));
    assert!(
        output_within(convert, Duration::from_secs(20))
            .status
            .success()
    );
}

#[cfg(unix)]
#[test]
fn read_only_update_cache_does_not_block_conversion() {
    use std::os::unix::fs::PermissionsExt;
    let s = Scratch::new("rocache");
    let dir = s.0.join("cfg");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("update-state.toml"), "last_checked_unix = 0\n").unwrap();
    fs::set_permissions(
        dir.join("update-state.toml"),
        fs::Permissions::from_mode(0o444),
    )
    .unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
    let input = s.0.join("crate");
    write_crate(&input);

    let mut convert = unrattle();
    convert
        .env("UNRATTLE_CONFIG_DIR", &dir)
        .env("UNRATTLE_CACHE_DIR", &dir)
        .env_remove("UNRATTLE_NO_UPDATE_CHECK")
        .arg("convert")
        .arg(&input)
        .arg("--out")
        .arg(s.0.join("out"));
    assert!(
        output_within(convert, Duration::from_secs(30))
            .status
            .success()
    );

    // Writing settings fails with a readable error instead of a panic.
    let mut disable = unrattle();
    disable
        .env("UNRATTLE_CONFIG_DIR", &dir)
        .args(["update", "--disable"]);
    let out = output_within(disable, Duration::from_secs(20));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!stderr.contains("panicked"), "{stderr}");
}

#[cfg(unix)]
#[test]
fn update_settings_write_through_symlinks_without_breaking_them() {
    use std::os::unix::fs::symlink;
    let s = Scratch::new("cfglink");
    let dir = s.0.join("cfg");
    fs::create_dir(&dir).unwrap();
    let real = dir.join("real.toml");
    fs::write(&real, "auto_update_check = false\n").unwrap();
    symlink(&real, dir.join("config.toml")).unwrap();

    let mut enable = unrattle();
    enable
        .env("UNRATTLE_CONFIG_DIR", &dir)
        .args(["update", "--enable", "--offline"]);
    let out = output_within(enable, Duration::from_secs(20));
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        fs::symlink_metadata(dir.join("config.toml"))
            .unwrap()
            .file_type()
            .is_symlink(),
        "config.toml symlink was replaced by a regular file"
    );
    assert!(
        fs::read_to_string(&real)
            .unwrap()
            .contains("auto_update_check = true")
    );

    // `--disable` through the same link flips the real target back.
    let mut disable = unrattle();
    disable
        .env("UNRATTLE_CONFIG_DIR", &dir)
        .args(["update", "--disable", "--offline"]);
    assert!(
        output_within(disable, Duration::from_secs(20))
            .status
            .success()
    );
    assert!(
        fs::read_to_string(&real)
            .unwrap()
            .contains("auto_update_check = false")
    );
    assert!(
        fs::symlink_metadata(dir.join("config.toml"))
            .unwrap()
            .file_type()
            .is_symlink()
    );
}

#[cfg(unix)]
#[test]
fn update_settings_refuse_fifo_and_dangling_symlinks_without_hanging() {
    use std::os::unix::fs::symlink;
    let s = Scratch::new("badcfglink");
    let fifo = s.0.join("pipe");
    assert!(
        Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success()
    );
    for (name, target) in [("fifo", fifo.clone()), ("dangling", s.0.join("gone.toml"))] {
        let dir = s.0.join(name);
        fs::create_dir(&dir).unwrap();
        let link = dir.join("config.toml");
        symlink(&target, &link).unwrap();
        let mut enable = unrattle();
        enable
            .env("UNRATTLE_CONFIG_DIR", &dir)
            .args(["update", "--enable", "--offline"]);
        let out = output_within(enable, Duration::from_secs(20));
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{name}: must fail cleanly");
        assert!(stderr.contains("cannot write config"), "{name}: {stderr}");
        assert!(!stderr.contains("panicked"), "{name}: {stderr}");
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read_link(&link).unwrap(), target, "{name}");
    }
}
