// Only the canonical raw GitHub host reaches curl. Never follow redirects.
use crate::Failure;
use std::io::Read;
use std::process::{Command, Stdio};

pub fn raw(url: &str) -> Result<String, Failure> {
    let invalid = || Failure("expected a public HTTPS GitHub blob or raw .rt URL".into());
    let url = url.split('#').next().unwrap();
    let (path, blob) = if let Some(path) = url.strip_prefix("https://github.com/") {
        (path, true)
    } else {
        (
            url.strip_prefix("https://raw.githubusercontent.com/")
                .ok_or_else(invalid)?,
            false,
        )
    };
    let mut parts: Vec<_> = path.split('/').collect();
    if blob {
        if parts.get(2) != Some(&"blob") {
            return Err(invalid());
        }
        parts.remove(2);
    }
    if parts.len() < 4
        || !path.ends_with(".rt")
        || path.len() > 2048
        || parts.iter().any(|s| {
            matches!(*s, "" | "." | "..")
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
    {
        return Err(invalid());
    }
    Ok(format!(
        "https://raw.githubusercontent.com/{}",
        parts.join("/")
    ))
}

pub fn download(url: &str) -> Result<String, Failure> {
    fetch(url, "=https")
}

fn fetch(url: &str, protocol: &str) -> Result<String, Failure> {
    const LIMIT: u64 = 1_048_576;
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
        .take(LIMIT + 4)
        .read_to_end(&mut data);
    let status = child.wait().map_err(fail)?;
    read.map_err(fail)?;
    if !status.success() || data.len() > LIMIT as usize + 3 || !data.ends_with(b"200") {
        return Err(Failure(
            "GitHub download failed (requires HTTP 200, maximum 1 MiB)".into(),
        ));
    }
    data.truncate(data.len() - 3);
    String::from_utf8(data).map_err(|_| Failure("expected UTF-8 source".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    #[test]
    fn github_urls() {
        let target = "https://raw.githubusercontent.com/a/b/main/src/main.rt";
        assert_eq!(
            raw("https://github.com/a/b/blob/main/src/main.rt#L1").unwrap(),
            target
        );
        assert_eq!(raw(target).unwrap(), target);
        for bad in [
            "file:///tmp/a.rt",
            "http://127.0.0.1/a.rt",
            "https://github.com@localhost/a/b/blob/main/x.rt",
            "https://github.com/a/b/blob/../x.rt",
            "https://raw.githubusercontent.com/a/b/main/x.rs",
            "https://github.com/a/b/tree/main/x.rt",
        ] {
            assert!(raw(bad).is_err());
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
            socket.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n#![dialect(Rust)]\nfn main() {}\n").unwrap();
        });
        let input = crate::single("file.rt", fetch(&url, "=http").unwrap());
        let result = crate::project::migrate(input, crate::Mode::Strict);
        assert!(result.write && result.files.len() == 1);
    }
}
