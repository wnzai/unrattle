// Only canonical public GitHub hosts (raw.githubusercontent.com and
// codeload.github.com) reach curl. HTTPS only; never follow redirects.
use crate::Failure;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

const FILE_LIMIT: u64 = 1_048_576; // 1 MiB for single .rt files
const ARCHIVE_LIMIT: u64 = 256 * 1024 * 1024; // 256 MiB for codeload repo ZIPs

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    File {
        url: String,
        filename: String,
    },
    Archive {
        owner: String,
        repo: String,
        git_ref: Option<String>,
        subdir: Option<String>,
        zip_url: String,
        default_name: String,
    },
}

fn is_safe_segment(s: &str) -> bool {
    !matches!(s, "" | "." | "..")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

pub fn parse(url: &str) -> Result<Target, Failure> {
    let invalid = || {
        Failure(
            "expected a public HTTPS GitHub repository, /tree/<ref>/<dir>, blob .rt, or raw .rt URL"
                .into(),
        )
    };
    let url = url.split('#').next().unwrap();
    if url.contains('?') || url.len() > 2048 {
        return Err(invalid());
    }
    if let Some(path) = url.strip_prefix("https://raw.githubusercontent.com/") {
        let parts: Vec<_> = path.split('/').collect();
        if parts.len() < 4 || !path.ends_with(".rt") || parts.iter().any(|s| !is_safe_segment(s)) {
            return Err(invalid());
        }
        let filename = (*parts.last().unwrap()).to_owned();
        return Ok(Target::File {
            url: format!("https://raw.githubusercontent.com/{}", parts.join("/")),
            filename,
        });
    }
    let Some(path) = url.strip_prefix("https://github.com/") else {
        return Err(invalid());
    };
    let path = path.trim_end_matches('/');
    let parts: Vec<_> = path.split('/').collect();
    if parts.len() < 2 || parts.iter().any(|s| !is_safe_segment(s)) {
        return Err(invalid());
    }
    let owner = parts[0].to_owned();
    let repo = parts[1].strip_suffix(".git").unwrap_or(parts[1]).to_owned();
    if !is_safe_segment(&repo) {
        return Err(invalid());
    }
    if parts.len() == 2 {
        let zip_url = format!("https://codeload.github.com/{owner}/{repo}/zip/HEAD");
        return Ok(Target::Archive {
            default_name: repo.clone(),
            owner,
            repo,
            git_ref: None,
            subdir: None,
            zip_url,
        });
    }
    match parts[2] {
        "blob" => {
            if parts.len() < 5 || !path.ends_with(".rt") {
                return Err(invalid());
            }
            let mut raw_parts = vec![owner.as_str(), repo.as_str()];
            raw_parts.extend_from_slice(&parts[3..]);
            let filename = (*parts.last().unwrap()).to_owned();
            Ok(Target::File {
                url: format!("https://raw.githubusercontent.com/{}", raw_parts.join("/")),
                filename,
            })
        }
        "tree" => {
            if parts.len() < 4 {
                return Err(invalid());
            }
            let git_ref = parts[3].to_owned();
            let subdir = if parts.len() > 4 {
                Some(parts[4..].join("/"))
            } else {
                None
            };
            let default_name = parts[4..]
                .last()
                .map(|s| (*s).to_owned())
                .unwrap_or_else(|| repo.clone());
            let zip_url = format!("https://codeload.github.com/{owner}/{repo}/zip/{git_ref}");
            Ok(Target::Archive {
                owner,
                repo,
                git_ref: Some(git_ref),
                subdir,
                zip_url,
                default_name,
            })
        }
        _ => Err(invalid()),
    }
}

pub fn download_file(url: &str) -> Result<String, Failure> {
    fetch_file(url, "=https")
}

fn fetch_file(url: &str, protocol: &str) -> Result<String, Failure> {
    let fail = |e| Failure(format!("GitHub download requires curl: {e}"));
    let mut child = Command::new("curl")
        .args([
            "--disable",
            "--silent",
            "--show-error",
            "--fail",
            "--globoff",
            "--proto",
            protocol,
            "--connect-timeout",
            "5",
            "--max-time",
            "15",
            "--max-filesize",
            "1048576",
            "--write-out",
            "%{http_code}",
            "--url",
            url,
        ])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(fail)?;
    let mut data = Vec::new();
    let read = child
        .stdout
        .take()
        .unwrap()
        .take(FILE_LIMIT + 4)
        .read_to_end(&mut data);
    let status = child.wait().map_err(fail)?;
    read.map_err(fail)?;
    if !status.success() || data.len() > FILE_LIMIT as usize + 3 || !data.ends_with(b"200") {
        return Err(Failure(
            "GitHub download failed (requires HTTP 200, maximum 1 MiB)".into(),
        ));
    }
    data.truncate(data.len() - 3);
    String::from_utf8(data).map_err(|_| Failure("expected UTF-8 source".into()))
}

pub struct TempArchive {
    path: PathBuf,
}

impl TempArchive {
    pub fn open(&self) -> Result<File, Failure> {
        File::open(&self.path).map_err(|e| Failure(format!("cannot open downloaded archive: {e}")))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempArchive {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn unique_temp_zip() -> Result<PathBuf, Failure> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let base = std::env::temp_dir();
    for _ in 0..100 {
        let candidate = base.join(format!(
            "unrattle-gh-{}-{}.zip",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(_) => return Ok(candidate),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(Failure(format!("cannot create temporary ZIP file: {e}"))),
        }
    }
    Err(Failure("cannot allocate temporary ZIP file".into()))
}

pub fn download_archive(url: &str) -> Result<TempArchive, Failure> {
    fetch_archive(url, "=https", ARCHIVE_LIMIT)
}

pub(crate) fn fetch_archive(
    url: &str,
    protocol: &str,
    max_bytes: u64,
) -> Result<TempArchive, Failure> {
    let path = unique_temp_zip()?;
    let archive = TempArchive { path };
    let fail = |e| Failure(format!("GitHub archive download requires curl: {e}"));
    let max_str = max_bytes.to_string();
    let output = Command::new("curl")
        .args([
            "--disable",
            "--silent",
            "--show-error",
            "--fail",
            "--globoff",
            "--proto",
            protocol,
            "--connect-timeout",
            "10",
            "--max-time",
            "300",
            "--max-filesize",
            &max_str,
            "--write-out",
            "%{http_code}",
            "--output",
        ])
        .arg(archive.path())
        .args(["--url", url])
        .output()
        .map_err(fail)?;
    let code = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() || code.trim() != "200" {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        let suffix = if detail.is_empty() {
            String::new()
        } else {
            format!(": {detail}")
        };
        return Err(Failure(format!(
            "GitHub archive download failed (requires HTTP 200, maximum {} MiB){suffix}",
            max_bytes / (1024 * 1024)
        )));
    }
    let meta = fs::metadata(archive.path())
        .map_err(|e| Failure(format!("cannot inspect downloaded archive: {e}")))?;
    if meta.len() > max_bytes {
        return Err(Failure(format!(
            "GitHub archive exceeds {} MiB size limit",
            max_bytes / (1024 * 1024)
        )));
    }
    Ok(archive)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn github_urls() {
        let target = "https://raw.githubusercontent.com/a/b/main/src/main.rt";
        assert_eq!(
            parse("https://github.com/a/b/blob/main/src/main.rt#L1").unwrap(),
            Target::File {
                url: target.into(),
                filename: "main.rt".into(),
            }
        );
        assert_eq!(
            parse(target).unwrap(),
            Target::File {
                url: target.into(),
                filename: "main.rt".into(),
            }
        );
        assert_eq!(
            parse("https://github.com/anthropics/rattle").unwrap(),
            Target::Archive {
                owner: "anthropics".into(),
                repo: "rattle".into(),
                git_ref: None,
                subdir: None,
                zip_url: "https://codeload.github.com/anthropics/rattle/zip/HEAD".into(),
                default_name: "rattle".into(),
            }
        );
        assert_eq!(
            parse("https://github.com/anthropics/rattle/tree/main/rattle/tests/first_programs/")
                .unwrap(),
            Target::Archive {
                owner: "anthropics".into(),
                repo: "rattle".into(),
                git_ref: Some("main".into()),
                subdir: Some("rattle/tests/first_programs".into()),
                zip_url: "https://codeload.github.com/anthropics/rattle/zip/main".into(),
                default_name: "first_programs".into(),
            }
        );
        assert_eq!(
            parse("https://github.com/anthropics/rattle/tree/main").unwrap(),
            Target::Archive {
                owner: "anthropics".into(),
                repo: "rattle".into(),
                git_ref: Some("main".into()),
                subdir: None,
                zip_url: "https://codeload.github.com/anthropics/rattle/zip/main".into(),
                default_name: "rattle".into(),
            }
        );
        for bad in [
            "file:///tmp/a.rt",
            "http://127.0.0.1/a.rt",
            "https://github.com@localhost/a/b/blob/main/x.rt",
            "https://github.com/a/b/blob/../x.rt",
            "https://raw.githubusercontent.com/a/b/main/x.rs",
            "https://github.com/a/b/tree/main/../x",
            "https://github.com/a/b/issues/1",
            "https://github.com/a/b?token=1",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn fixture_download_converts() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file.rt", server.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut socket, _) = server.accept().unwrap();
            let mut request = [0; 4096];
            let _ = socket.read(&mut request).unwrap();
            socket
                .write_all(
                    b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n#![dialect(Rust)]\nfn main() {}\n",
                )
                .unwrap();
        });
        let input = crate::single("file.rt", fetch_file(&url, "=http").unwrap());
        let result = crate::project::migrate(input, crate::Mode::Strict);
        assert!(result.write && result.files.len() == 1);
    }

    #[test]
    fn fixture_zip_archive_downloads_and_batch_converts() {
        let zip_bytes = crate::zip_read::make_stored_zip(&[
            (
                "demo-main/crates/good/BUILD.bazel",
                b"rattle_binary(name = \"good\", deps = [\"//library/std\"])\n",
            ),
            (
                "demo-main/crates/good/src/main.rt",
                b"#![dialect(Rust)]\nfn main() { println!(\"ok\"); }\n",
            ),
            (
                "demo-main/crates/blocked/src/main.rt",
                b"#![dialect(Rust)]\n#[total]\nfn main() {}\n",
            ),
        ]);
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/demo-main.zip", server.local_addr().unwrap());
        let payload = zip_bytes.clone();
        std::thread::spawn(move || {
            let (mut socket, _) = server.accept().unwrap();
            let mut request = [0; 4096];
            let _ = socket.read(&mut request).unwrap();
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                payload.len()
            );
            socket.write_all(header.as_bytes()).unwrap();
            socket.write_all(&payload).unwrap();
        });
        let temp = fetch_archive(&url, "=http", 1024 * 1024).unwrap();
        let file = temp.open().unwrap();
        let mut archive =
            crate::zip_read::ZipArchive::open(file, crate::zip_read::Limits::default()).unwrap();
        assert_eq!(archive.entries().len(), 3);
        let first = String::from_utf8(archive.read_entry(1).unwrap()).unwrap();
        assert!(first.contains("println!(\"ok\")"));
    }
}
