// Only canonical public GitHub hosts (api.github.com, raw.githubusercontent.com,
// and codeload.github.com) reach curl. HTTPS only; never follow redirects.
use crate::{Failure, interrupt};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use unrattle::project::{self, extension, slash};

const FILE_LIMIT: u64 = 1_048_576; // 1 MiB for single .rt files and per-file tree limit
const ARCHIVE_LIMIT: u64 = 256 * 1024 * 1024; // 256 MiB for codeload repo ZIPs
const TREE_JSON_LIMIT: u64 = 16 * 1024 * 1024; // 16 MiB max for Git Trees API JSON
const TREE_MAX_FILES: usize = 500;
const TREE_MAX_TOTAL_BYTES: u64 = 16 * 1024 * 1024; // 16 MiB combined raw file downloads
pub(crate) const TREE_CONCURRENCY: usize = 8;
const SYMLINK_LIMIT: u64 = 4096;
const REPO_META_LIMIT: u64 = 1_048_576;
const HEADER_OVERHEAD: u64 = 65_536;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    File {
        url: String,
        filename: String,
    },
    Tree {
        owner: String,
        repo: String,
        git_ref: String,
        subdir: String,
        default_name: String,
    },
    Archive {
        owner: String,
        repo: String,
        git_ref: Option<String>,
        zip_url: String,
        default_name: String,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct TreeLimits {
    pub max_files: usize,
    pub max_file_bytes: u64,
    pub max_total_bytes: u64,
    pub max_json_bytes: u64,
    pub concurrency: usize,
}

impl Default for TreeLimits {
    fn default() -> Self {
        Self {
            max_files: TREE_MAX_FILES,
            max_file_bytes: FILE_LIMIT,
            max_total_bytes: TREE_MAX_TOTAL_BYTES,
            max_json_bytes: TREE_JSON_LIMIT,
            concurrency: TREE_CONCURRENCY,
        }
    }
}

/// Downloaded files from a `/tree/<ref>/<subdir>` GitHub URL.
/// Keys are relative paths inside `subdir` (using `/`).
/// `.antt` proof files are recorded with empty `Vec` without fetching their payload.
#[derive(Debug)]
pub struct FetchedTree {
    pub files: BTreeMap<String, Vec<u8>>,
}

fn is_safe_segment(s: &str) -> bool {
    !matches!(s, "" | "." | "..")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

pub fn has_hidden_or_target(rel: &str) -> bool {
    rel.split('/')
        .any(|seg| seg.starts_with('.') || seg == "target" || seg == "__MACOSX")
}

pub fn is_safe_tree_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 512
        && !path.starts_with('/')
        && !path.ends_with('/')
        && !path.contains('\\')
        && !path.bytes().any(|b| b < 0x20 || b == 0x7f)
        && path.split('/').all(|seg| !matches!(seg, "" | "." | ".."))
}

pub fn resolve_relative_symlink(link_path: &str, target: &str) -> Option<String> {
    if target.is_empty()
        || target.len() > 512
        || target.starts_with('/')
        || target.contains('\\')
        || target.contains(':')
        || target.bytes().any(|b| b < 0x20 || b == 0x7f)
    {
        return None;
    }
    let mut parts: Vec<&str> = link_path
        .rsplit_once('/')
        .map(|(dir, _)| dir.split('/').filter(|s| !s.is_empty()).collect())
        .unwrap_or_default();
    for seg in target.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() {
        return None;
    }
    Some(parts.join("/"))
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
            if parts.len() > 4 {
                let subdir = parts[4..].join("/");
                let default_name = (*parts.last().unwrap()).to_owned();
                Ok(Target::Tree {
                    owner,
                    repo,
                    git_ref,
                    subdir,
                    default_name,
                })
            } else {
                let zip_url = format!("https://codeload.github.com/{owner}/{repo}/zip/{git_ref}");
                Ok(Target::Archive {
                    default_name: repo.clone(),
                    owner,
                    repo,
                    git_ref: Some(git_ref),
                    zip_url,
                })
            }
        }
        _ => Err(invalid()),
    }
}

pub(crate) fn env_github_token() -> Option<String> {
    sanitize_token(std::env::var("GITHUB_TOKEN").ok().as_deref())
}

fn sanitize_token(token: Option<&str>) -> Option<String> {
    let trimmed = token?.trim();
    if trimmed.is_empty()
        || trimmed
            .bytes()
            .any(|b| b < 0x20 || b == 0x7f || b == b'"' || b == b'\\')
    {
        return None;
    }
    Some(trimmed.to_owned())
}

fn encode_url_path(path: &str, encode_slash: bool) -> String {
    let mut out = String::with_capacity(path.len());
    for byte in path.bytes() {
        let keep = byte.is_ascii_alphanumeric()
            || matches!(byte, b'.' | b'_' | b'-' | b'~')
            || (!encode_slash && byte == b'/');
        if keep {
            out.push(byte as char);
        } else {
            use std::fmt::Write as _;
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

fn curl_config_for_headers(headers: &[String]) -> String {
    let mut cfg = String::new();
    for h in headers {
        if h.bytes()
            .any(|b| b < 0x20 || b == 0x7f || b == b'"' || b == b'\\')
        {
            continue;
        }
        cfg.push_str("header = \"");
        cfg.push_str(h);
        cfg.push_str("\"\n");
    }
    cfg
}

#[derive(Debug)]
pub(crate) struct HttpResponse {
    pub(crate) status: u16,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: Vec<u8>,
}

impl HttpResponse {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

fn find_header_end(buf: &[u8]) -> Option<(usize, usize)> {
    for i in 0..buf.len() {
        if i + 4 <= buf.len() && &buf[i..i + 4] == b"\r\n\r\n" {
            return Some((i, i + 4));
        }
        if i + 2 <= buf.len() && &buf[i..i + 2] == b"\n\n" {
            return Some((i, i + 2));
        }
    }
    None
}

fn parse_http_response(raw: &[u8]) -> Result<HttpResponse, Failure> {
    let mut slice = raw;
    loop {
        let Some((hdr_end, body_start)) = find_header_end(slice) else {
            return Err(Failure(
                "malformed HTTP response from curl (missing header boundary)".into(),
            ));
        };
        let hdr_text = String::from_utf8_lossy(&slice[..hdr_end]);
        let mut lines = hdr_text.lines();
        let status_line = lines.next().unwrap_or("");
        let mut parts = status_line.split_whitespace();
        let _proto = parts.next();
        let status: u16 = parts
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| Failure(format!("unexpected HTTP status line: {status_line}")))?;
        let rest = &slice[body_start..];
        // curl --include emits the proxy CONNECT response before the origin
        // response.  Proxies use a variety of successful reason phrases, so
        // identify the tunnel response by its 2xx status and the following
        // HTTP response block rather than by a particular phrase.
        let has_following_response = rest.starts_with(b"HTTP/");
        let named_connect_response = status_line
            .to_ascii_lowercase()
            .contains("connection established");
        let is_interim = (100..200).contains(&status)
            || ((200..300).contains(&status) && (has_following_response || named_connect_response));
        if is_interim {
            if has_following_response {
                slice = rest;
                continue;
            }
            return Err(Failure(format!(
                "incomplete HTTP response from curl (missing final response after '{status_line}'). {NETWORK_NEXT_STEP}"
            )));
        }
        if (status == 407 || status == 502) && !has_following_response {
            return Err(Failure(format!(
                "HTTPS proxy CONNECT failed with status {status}. {NETWORK_NEXT_STEP}"
            )));
        }
        let mut headers = Vec::new();
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                headers.push((k.trim().to_ascii_lowercase(), v.trim().to_owned()));
            }
        }
        return Ok(HttpResponse {
            status,
            headers,
            body: rest.to_vec(),
        });
    }
}

const NETWORK_NEXT_STEP: &str = "Next: check your network or proxy (HTTPS_PROXY) settings and retry, or convert a local checkout.";

fn format_network_failure(prefix: &str, url: &str, detail: &str) -> String {
    let base = if detail.is_empty() {
        format!("{prefix} for {url}")
    } else {
        format!("{prefix}: {}", detail.trim_end_matches('.'))
    };
    format!("{base}. {NETWORK_NEXT_STEP}")
}

struct Curl {
    child: Child,
    slot: Option<&'static AtomicUsize>,
}

impl Curl {
    fn spawn(cmd: &mut Command) -> io::Result<Self> {
        interrupt::updating(|| {
            interrupt::check()?;
            let mut child = cmd.spawn()?;
            let Some(slot) = interrupt::register(&child) else {
                let _ = child.kill();
                let _ = child.wait();
                return Err(io::Error::other("too many concurrent curl requests"));
            };
            Ok(Self {
                child,
                slot: Some(slot),
            })
        })
    }

    fn poll(&mut self) -> io::Result<Option<ExitStatus>> {
        let result = interrupt::updating(|| {
            interrupt::check()?;
            let status = self.child.try_wait()?;
            if status.is_some() {
                self.slot.take().unwrap().store(0, Ordering::Relaxed);
            }
            Ok(status)
        });
        if result.is_err() {
            // Close the writer before scoped readers join.
            self.stop();
        }
        result
    }

    fn stop(&mut self) {
        let Some(slot) = self.slot.take() else { return };
        interrupt::updating(|| {
            let _ = self.child.kill();
            slot.store(0, Ordering::Relaxed);
        });
        let _ = self.child.wait();
    }
}

impl Drop for Curl {
    fn drop(&mut self) {
        self.stop();
    }
}

pub(crate) fn http_get_with_timeouts(
    url: &str,
    protocol: &str,
    headers: &[String],
    max_body_bytes: u64,
    connect_timeout_secs: u64,
    timeout_secs: u64,
) -> Result<HttpResponse, Failure> {
    let fail = |e: io::Error| Failure(format!("GitHub download requires curl: {e}"));
    let connect_str = connect_timeout_secs.to_string();
    let timeout_str = timeout_secs.to_string();
    let max_filesize = max_body_bytes.to_string();
    let mut cmd = Command::new("curl");
    cmd.args([
        "--disable",
        "--silent",
        "--show-error",
        "--globoff",
        "--include",
        "--proto",
        protocol,
        "--connect-timeout",
        &connect_str,
        "--max-time",
        &timeout_str,
        "--max-filesize",
        &max_filesize,
    ]);
    let config = curl_config_for_headers(headers);
    if !config.is_empty() {
        cmd.args(["--config", "-"]);
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }
    cmd.args(["--url", url])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut curl = Curl::spawn(&mut cmd).map_err(fail)?;
    let child = &mut curl.child;
    if !config.is_empty()
        && let Some(mut stdin) = child.stdin.take()
    {
        let _ = stdin.write_all(config.as_bytes());
        drop(stdin);
    }

    let read_cap = max_body_bytes
        .saturating_add(HEADER_OVERHEAD)
        .saturating_add(1);
    let mut raw = Vec::new();
    let mut err_buf = Vec::new();
    let stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    // Drain both pipes while retaining control of the child. Killing curl
    // closes its pipe ends, so even a stalled response releases the readers.
    let status = std::thread::scope(|scope| -> io::Result<ExitStatus> {
        let reader = scope.spawn(|| stdout.take(read_cap).read_to_end(&mut raw));
        scope.spawn(|| {
            let _ = stderr.read_to_end(&mut err_buf);
        });
        let status = loop {
            if let Some(status) = curl.poll()? {
                break status;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        reader.join().expect("curl reader panicked")?;
        interrupt::check()?;
        Ok(status)
    })
    .map_err(fail)?;

    let exceeded_cap = raw.len() as u64 >= read_cap;
    if !status.success() {
        if exceeded_cap || status.code() == Some(63) {
            return Err(Failure(format!(
                "GitHub response exceeds {max_body_bytes} byte limit"
            )));
        }
        let detail = String::from_utf8_lossy(&err_buf).trim().to_owned();
        return Err(Failure(format_network_failure(
            "GitHub request failed",
            url,
            &detail,
        )));
    }
    let resp = parse_http_response(&raw)?;
    if resp.body.len() as u64 > max_body_bytes {
        return Err(Failure(format!(
            "GitHub response exceeds {max_body_bytes} byte limit"
        )));
    }
    Ok(resp)
}

fn http_get(
    url: &str,
    protocol: &str,
    headers: &[String],
    max_body_bytes: u64,
    timeout_secs: u64,
) -> Result<HttpResponse, Failure> {
    http_get_with_timeouts(url, protocol, headers, max_body_bytes, 10, timeout_secs)
}

fn format_wait_duration(secs: u64) -> String {
    if secs <= 120 {
        format!("{secs}s")
    } else {
        format!("~{} min", secs.div_ceil(60))
    }
}

fn rate_limit_wait_hint(headers: &[(String, String)]) -> String {
    if let Some(retry_raw) = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("retry-after"))
        .map(|(_, v)| v.trim())
        .filter(|v| !v.is_empty())
    {
        if let Ok(secs) = retry_raw.parse::<u64>() {
            if secs > 0 {
                return format!(" (retry after {})", format_wait_duration(secs));
            }
        } else {
            let safe: String = retry_raw
                .chars()
                .filter(|c| c.is_ascii_graphic() || *c == ' ')
                .take(64)
                .collect();
            let safe = safe.trim();
            if !safe.is_empty() {
                return format!(" (retry after {safe})");
            }
        }
    }
    let Some(reset_str) = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("x-ratelimit-reset"))
        .map(|(_, v)| v.as_str())
    else {
        return String::new();
    };
    let Ok(reset_epoch) = reset_str.trim().parse::<u64>() else {
        return String::new();
    };
    let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return String::new();
    };
    let now_secs = now.as_secs();
    if reset_epoch <= now_secs {
        return String::new();
    }
    format!(
        " (resets in {})",
        format_wait_duration(reset_epoch - now_secs)
    )
}

fn api_error_message(body: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(body).ok()?;
    let json = parse_json(text).ok()?;
    json.get_str("message").map(str::to_owned)
}

pub(crate) fn check_rate_limit(resp: &HttpResponse, has_token: bool) -> Option<Failure> {
    if resp.status != 403 && resp.status != 429 {
        return None;
    }
    let remaining_zero = resp
        .header("x-ratelimit-remaining")
        .is_some_and(|v| v.trim() == "0");
    let has_retry_after = resp
        .header("retry-after")
        .is_some_and(|v| !v.trim().is_empty());
    let body_lower = std::str::from_utf8(&resp.body)
        .ok()
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let is_secondary = body_lower.contains("secondary rate") || body_lower.contains("abuse");
    let body_mentions_limit = body_lower.contains("rate limit") || is_secondary;
    if resp.status == 429 || remaining_zero || has_retry_after || body_mentions_limit {
        let wait = rate_limit_wait_hint(&resp.headers);
        if is_secondary {
            if !has_token {
                return Some(Failure(format!(
                    "GitHub secondary rate limit exceeded (HTTP {}){wait}. Wait before retrying, set GITHUB_TOKEN for authenticated limits, or convert a local checkout.",
                    resp.status
                )));
            }
            return Some(Failure(format!(
                "GitHub secondary rate limit exceeded (HTTP {}){wait}. Wait before retrying or convert a local checkout.",
                resp.status
            )));
        }
        if !has_token {
            return Some(Failure(format!(
                "GitHub API rate limit exceeded (HTTP {}){wait}: anonymous requests are limited to 60/hour. Set GITHUB_TOKEN to raise the limit to 5,000/hour, wait until reset, or convert a local checkout.",
                resp.status
            )));
        }
        return Some(Failure(format!(
            "GitHub API rate limit exceeded (HTTP {}){wait}. Wait until the quota resets and retry, or convert a local checkout.",
            resp.status
        )));
    }
    None
}

pub(crate) fn github_api_headers(token: Option<&str>) -> Vec<String> {
    let mut headers = vec![
        "User-Agent: unrattle".to_owned(),
        "Accept: application/vnd.github+json".to_owned(),
    ];
    if let Some(tok) = sanitize_token(token) {
        headers.push(format!("Authorization: Bearer {tok}"));
    }
    headers
}

fn github_raw_headers(token: Option<&str>) -> Vec<String> {
    let mut headers = vec!["User-Agent: unrattle".to_owned()];
    if let Some(tok) = sanitize_token(token) {
        headers.push(format!("Authorization: Bearer {tok}"));
    }
    headers
}

pub fn download_file(url: &str) -> Result<Vec<u8>, Failure> {
    let token = env_github_token();
    fetch_file(url, "=https", token.as_deref())
}

fn fetch_file(url: &str, protocol: &str, token: Option<&str>) -> Result<Vec<u8>, Failure> {
    let headers = github_raw_headers(token);
    let resp = http_get(url, protocol, &headers, FILE_LIMIT, 30)?;
    if let Some(err) = check_rate_limit(&resp, token.is_some()) {
        return Err(err);
    }
    if resp.status != 200 {
        return Err(Failure(format!(
            "GitHub download failed (HTTP {}, maximum 1 MiB)",
            resp.status
        )));
    }
    Ok(resp.body)
}

fn fetch_raw_bytes(
    url: &str,
    protocol: &str,
    token: Option<&str>,
    max_bytes: u64,
) -> Result<Vec<u8>, Failure> {
    let headers = github_raw_headers(token);
    let resp = http_get(url, protocol, &headers, max_bytes, 30)?;
    if let Some(err) = check_rate_limit(&resp, token.is_some()) {
        return Err(err);
    }
    if resp.status != 200 {
        return Err(Failure(format!(
            "GitHub raw download failed for {url} (HTTP {})",
            resp.status
        )));
    }
    Ok(resp.body)
}

/// Returns true for `.rt`/`.rs`, `BUILD.bazel`, Cargo manifests/lockfiles, and
/// small test data files (e.g. `expected.txt`, `.json`, `.csv`, `.in`, `.out`).
/// `.antt` proof files are handled separately without downloading their payloads.
pub fn is_tree_file_wanted(rel: &str) -> bool {
    if has_hidden_or_target(rel) {
        return false;
    }
    let name = rel.rsplit('/').next().unwrap_or(rel);
    if matches!(name, "BUILD.bazel" | "Cargo.toml" | "Cargo.lock") {
        return true;
    }
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());
    matches!(
        ext.as_deref(),
        Some("rt" | "rs" | "txt" | "json" | "csv" | "in" | "out" | "dat" | "toml")
    )
}

#[derive(Debug)]
struct TreeEntry {
    path: String,
    mode: String,
    kind: String,
    size: Option<u64>,
}

fn parse_tree_response(body: &[u8]) -> Result<(bool, Vec<TreeEntry>), Failure> {
    let text = std::str::from_utf8(body)
        .map_err(|_| Failure("GitHub Git Trees API returned non-UTF-8 JSON".into()))?;
    let root = parse_json(text)
        .map_err(|e| Failure(format!("cannot parse GitHub Git Trees JSON: {e}")))?;
    let truncated = root.get_bool("truncated").unwrap_or(false);
    let arr = root
        .get_array("tree")
        .ok_or_else(|| Failure("GitHub Git Trees JSON missing 'tree' array".into()))?;
    let mut entries = Vec::with_capacity(arr.len());
    for item in arr {
        let Some(path) = item.get_str("path") else {
            continue;
        };
        let mode = item.get_str("mode").unwrap_or("").to_owned();
        let kind = item.get_str("type").unwrap_or("").to_owned();
        let size = item.get_u64("size");
        entries.push(TreeEntry {
            path: path.to_owned(),
            mode,
            kind,
            size,
        });
    }
    Ok((truncated, entries))
}

pub fn download_tree(
    owner: &str,
    repo: &str,
    git_ref: &str,
    subdir: &str,
) -> Result<FetchedTree, Failure> {
    let token = env_github_token();
    fetch_tree(
        "https://api.github.com",
        "https://raw.githubusercontent.com",
        "=https",
        owner,
        repo,
        git_ref,
        subdir,
        token.as_deref(),
        TreeLimits::default(),
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn fetch_tree(
    api_base: &str,
    raw_base: &str,
    protocol: &str,
    owner: &str,
    repo: &str,
    git_ref: &str,
    subdir: &str,
    token: Option<&str>,
    limits: TreeLimits,
) -> Result<FetchedTree, Failure> {
    let subdir_clean = subdir.trim_matches('/');
    let encoded_subdir = encode_url_path(subdir_clean, true);
    let tree_url = format!(
        "{}/repos/{owner}/{repo}/git/trees/{git_ref}:{encoded_subdir}?recursive=1",
        api_base.trim_end_matches('/')
    );
    let api_headers = github_api_headers(token);
    let resp = http_get(&tree_url, protocol, &api_headers, limits.max_json_bytes, 30)?;
    if let Some(err) = check_rate_limit(&resp, token.is_some()) {
        return Err(err);
    }
    if resp.status == 404 || resp.status == 422 {
        return Err(Failure(format!(
            "GitHub directory '{subdir_clean}' at ref '{git_ref}' was not found (HTTP {}). Check the repository URL, ref, and path.",
            resp.status
        )));
    }
    if resp.status == 403 {
        let msg = api_error_message(&resp.body).unwrap_or_default();
        let suffix = if msg.is_empty() {
            String::new()
        } else {
            format!(": {msg}")
        };
        return Err(Failure(format!(
            "GitHub API access denied (HTTP 403){suffix}. If this is a private repository or rate-limited, set GITHUB_TOKEN."
        )));
    }
    if resp.status != 200 {
        let msg = api_error_message(&resp.body).unwrap_or_default();
        let suffix = if msg.is_empty() {
            String::new()
        } else {
            format!(": {msg}")
        };
        return Err(Failure(format!(
            "GitHub Git Trees API failed (HTTP {}){suffix}",
            resp.status
        )));
    }

    let (truncated, entries) = parse_tree_response(&resp.body)?;
    if truncated {
        return Err(Failure(format!(
            "GitHub directory '{subdir_clean}' is too large for the Git Trees API (truncated). Narrow the /tree/<ref>/<subdir> URL or pass the repository root URL for a ZIP download."
        )));
    }

    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut to_fetch: Vec<(String, bool, u64)> = Vec::new(); // (rel_path, is_symlink, declared_size)
    let mut other_blobs: BTreeMap<String, u64> = BTreeMap::new();
    let mut planned_bytes: u64 = 0;

    for entry in entries {
        if entry.kind == "tree" {
            continue;
        }
        if !is_safe_tree_path(&entry.path) || has_hidden_or_target(&entry.path) {
            continue;
        }
        let is_symlink = entry.mode == "120000";
        if is_symlink {
            return Err(Failure::rejected(
                "symlink",
                &entry.path,
                format!(
                    "GitHub entry '{}' is a symlink, which is not supported; replace it with a regular file and retry",
                    entry.path
                ),
            ));
        }
        if extension(Path::new(&entry.path)) == Some("antt") {
            files.insert(entry.path, Vec::new());
            continue;
        }
        let is_regular = matches!(entry.mode.as_str(), "100644" | "100755" | "");
        if !is_symlink && !is_regular {
            continue;
        }
        let size = entry.size.unwrap_or(0);
        if is_tree_file_wanted(&entry.path) {
            if !is_symlink && size > limits.max_file_bytes {
                // Skip oversized non-source test data; fail on oversized source/build files.
                let is_core = matches!(extension(Path::new(&entry.path)), Some("rt" | "rs"))
                    || entry.path == "BUILD.bazel"
                    || entry.path.ends_with("/BUILD.bazel");
                if is_core {
                    return Err(Failure(format!(
                        "file '{}' ({} bytes) exceeds {} byte per-file limit",
                        entry.path, size, limits.max_file_bytes
                    )));
                }
                continue;
            }
            if to_fetch.len() >= limits.max_files {
                return Err(Failure(format!(
                    "directory '{subdir_clean}' exceeds the {} file download limit; use a narrower /tree/<ref>/<subdir> URL or the repository root URL",
                    limits.max_files
                )));
            }
            planned_bytes = planned_bytes.saturating_add(size);
            if planned_bytes > limits.max_total_bytes {
                return Err(Failure(format!(
                    "directory '{subdir_clean}' exceeds the {} MiB total download limit; use a narrower /tree/<ref>/<subdir> URL or the repository root URL",
                    limits.max_total_bytes.div_ceil(1024 * 1024)
                )));
            }
            to_fetch.push((entry.path, is_symlink, size));
        } else if is_regular {
            other_blobs.insert(entry.path, size);
        }
    }

    let fetched = fetch_raw_batch(
        raw_base,
        protocol,
        owner,
        repo,
        git_ref,
        subdir_clean,
        &to_fetch,
        token,
        limits,
        0,
    )?;
    let mut downloaded_bytes: u64 = 0;
    for (rel, bytes) in fetched {
        downloaded_bytes = downloaded_bytes.saturating_add(bytes.len() as u64);
        files.insert(rel, bytes);
    }

    // Fetch any extra non-.rs files referenced via `#[path = "..."]` in downloaded `.rs` files.
    let mut fetched_count = to_fetch.len();
    for _ in 0..8 {
        let readable: Vec<(PathBuf, String)> = files
            .iter()
            .filter_map(|(p, b)| {
                std::str::from_utf8(b)
                    .ok()
                    .map(|s| (PathBuf::from(p), s.to_owned()))
            })
            .collect();
        let extra = project::extra_path_targets(&readable);
        let mut batch = Vec::new();
        let mut seen = BTreeSet::new();
        for rel_pb in extra {
            let rel = slash(&rel_pb);
            if files.contains_key(&rel) || !seen.insert(rel.clone()) {
                continue;
            }
            if let Some(&size) = other_blobs.get(&rel) {
                if size > limits.max_file_bytes {
                    return Err(Failure(format!(
                        "#[path] target '{rel}' exceeds {} byte per-file limit",
                        limits.max_file_bytes
                    )));
                }
                if fetched_count + batch.len() >= limits.max_files {
                    return Err(Failure(format!(
                        "directory '{subdir_clean}' exceeds the {} file download limit",
                        limits.max_files
                    )));
                }
                batch.push((rel, false, size));
            }
        }
        if batch.is_empty() {
            break;
        }
        fetched_count += batch.len();
        let more = fetch_raw_batch(
            raw_base,
            protocol,
            owner,
            repo,
            git_ref,
            subdir_clean,
            &batch,
            token,
            limits,
            downloaded_bytes,
        )?;
        for (rel, bytes) in more {
            downloaded_bytes = downloaded_bytes.saturating_add(bytes.len() as u64);
            files.insert(rel, bytes);
        }
    }

    Ok(FetchedTree { files })
}

#[allow(clippy::too_many_arguments)]
fn fetch_raw_batch(
    raw_base: &str,
    protocol: &str,
    owner: &str,
    repo: &str,
    git_ref: &str,
    subdir_clean: &str,
    items: &[(String, bool, u64)],
    token: Option<&str>,
    limits: TreeLimits,
    already_downloaded: u64,
) -> Result<Vec<(String, Vec<u8>)>, Failure> {
    if items.is_empty() {
        return Ok(Vec::new());
    }
    let raw_prefix = format!(
        "{}/{owner}/{repo}/{git_ref}/",
        raw_base.trim_end_matches('/')
    );
    let next_idx = AtomicUsize::new(0);
    let total_bytes = AtomicU64::new(already_downloaded);
    let results: Mutex<Vec<(String, Vec<u8>)>> = Mutex::new(Vec::with_capacity(items.len()));
    let first_err: Mutex<Option<Failure>> = Mutex::new(None);
    let workers = limits.concurrency.max(1).min(items.len());

    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    if interrupt::check().is_err() || first_err.lock().unwrap().is_some() {
                        break;
                    }
                    let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                    let Some((rel, is_symlink, _declared_size)) = items.get(idx) else {
                        break;
                    };
                    let repo_rel = if subdir_clean.is_empty() {
                        rel.clone()
                    } else {
                        format!("{subdir_clean}/{rel}")
                    };
                    let url = format!("{raw_prefix}{}", encode_url_path(&repo_rel, false));
                    let fetched = if *is_symlink {
                        match fetch_raw_bytes(&url, protocol, token, SYMLINK_LIMIT) {
                            Ok(link_bytes) => {
                                let Ok(target_text) = std::str::from_utf8(&link_bytes) else {
                                    continue;
                                };
                                let Some(resolved) =
                                    resolve_relative_symlink(&repo_rel, target_text.trim())
                                else {
                                    continue;
                                };
                                if has_hidden_or_target(&resolved) {
                                    continue;
                                }
                                let target_url =
                                    format!("{raw_prefix}{}", encode_url_path(&resolved, false));
                                fetch_raw_bytes(&target_url, protocol, token, limits.max_file_bytes)
                            }
                            Err(e) => Err(e),
                        }
                    } else {
                        fetch_raw_bytes(&url, protocol, token, limits.max_file_bytes)
                    };

                    match fetched {
                        Ok(bytes) => {
                            let new_total = total_bytes
                                .fetch_add(bytes.len() as u64, Ordering::Relaxed)
                                + bytes.len() as u64;
                            if new_total > limits.max_total_bytes {
                                let mut slot = first_err.lock().unwrap();
                                if slot.is_none() {
                                    *slot = Some(Failure(format!(
                                        "downloaded files exceed the {} MiB total size limit",
                                        limits.max_total_bytes.div_ceil(1024 * 1024)
                                    )));
                                }
                                break;
                            }
                            results.lock().unwrap().push((rel.clone(), bytes));
                        }
                        Err(e) => {
                            let mut slot = first_err.lock().unwrap();
                            if slot.is_none() {
                                *slot = Some(e);
                            }
                            break;
                        }
                    }
                }
            });
        }
    });

    interrupt::check().map_err(|e| Failure(e.to_string()))?;
    if let Some(err) = first_err.into_inner().unwrap() {
        return Err(err);
    }
    Ok(results.into_inner().unwrap())
}

// ---------- Repository root codeload ZIP archive download ----------

pub struct TempArchive {
    path: PathBuf,
    #[cfg(unix)]
    _registered: interrupt::DownloadPath,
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

struct TempFileGuard(PathBuf);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn download_pid(name: &str) -> Option<u32> {
    for (prefix, ext) in [("unrattle-gh-", ".zip"), ("unrattle-hdr-", ".txt")] {
        if let Some(rest) = name.strip_prefix(prefix) {
            let (pid, index) = rest.strip_suffix(ext)?.split_once('-')?;
            let pid = pid.parse::<u32>().ok()?;
            let index = index.parse::<usize>().ok()?;
            return (pid > 0 && name == format!("{prefix}{pid}-{index}{ext}")).then_some(pid);
        }
    }
    None
}

pub fn clean_stale_downloads(input: &Path, out: &Path) {
    let Ok(entries) = fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(download_pid) else {
            continue;
        };
        if !entry.file_type().is_ok_and(|ty| ty.is_file()) || !interrupt::definitely_dead(pid) {
            continue;
        }
        let path = entry.path();
        let Ok(candidate) = fs::canonicalize(&path) else {
            continue;
        };
        if fs::canonicalize(input).is_ok_and(|src| candidate.starts_with(src))
            || fs::canonicalize(out).is_ok_and(|dest| candidate.starts_with(dest))
        {
            continue;
        }
        match fs::remove_file(&path) {
            Ok(()) => eprintln!("已清理过期下载文件 {}", path.display()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => eprintln!("无法清理下载文件 {}: {e}", path.display()),
        }
    }
}

fn unique_temp_file(prefix: &str, ext: &str) -> Result<PathBuf, Failure> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let base = std::env::temp_dir();
    for _ in 0..100 {
        let candidate = base.join(format!(
            "{prefix}-{}-{}.{ext}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(_) => return Ok(candidate),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(Failure(format!("cannot create temporary file: {e}"))),
        }
    }
    Err(Failure("cannot allocate temporary file".into()))
}

fn fetch_repo_size_kb(
    api_base: &str,
    protocol: &str,
    owner: &str,
    repo: &str,
    token: Option<&str>,
) -> Option<u64> {
    let url = format!("{}/repos/{owner}/{repo}", api_base.trim_end_matches('/'));
    let headers = github_api_headers(token);
    let resp = http_get(&url, protocol, &headers, REPO_META_LIMIT, 5).ok()?;
    if resp.status != 200 {
        return None;
    }
    let text = std::str::from_utf8(&resp.body).ok()?;
    let json = parse_json(text).ok()?;
    json.get_u64("size").filter(|&kb| kb > 0)
}

fn parse_headers_from_file(path: &Path) -> Vec<(String, String)> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut headers = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("HTTP/") {
            headers.clear();
            continue;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            headers.push((k.trim().to_ascii_lowercase(), v.trim().to_owned()));
        }
    }
    headers
}

fn parse_content_length_from_file(path: &Path) -> Option<u64> {
    let text = fs::read_to_string(path).ok()?;
    for line in text.lines() {
        if let Some((k, v)) = line.split_once(':')
            && k.trim().eq_ignore_ascii_case("content-length")
            && let Ok(n) = v.trim().parse::<u64>()
            && n > 0
        {
            return Some(n);
        }
    }
    None
}

fn format_archive_progress(
    downloaded: u64,
    content_length: Option<u64>,
    approx_kb: Option<u64>,
) -> String {
    let dl_mb = downloaded as f64 / (1024.0 * 1024.0);
    if let Some(total) = content_length {
        let total_mb = total as f64 / (1024.0 * 1024.0);
        format!("Downloading repository archive: {dl_mb:.1} MB / {total_mb:.1} MB")
    } else if let Some(kb) = approx_kb {
        let approx_mb = kb as f64 / 1024.0;
        format!("Downloading repository archive: {dl_mb:.1} MB / ~{approx_mb:.1} MB")
    } else {
        format!("Downloading repository archive: {dl_mb:.1} MB")
    }
}

pub fn download_archive_for_repo(
    owner: &str,
    repo: &str,
    zip_url: &str,
) -> Result<TempArchive, Failure> {
    let token = env_github_token();
    let mut stderr = io::stderr();
    fetch_archive_for_repo(
        "https://api.github.com",
        zip_url,
        "=https",
        owner,
        repo,
        token.as_deref(),
        ARCHIVE_LIMIT,
        |line, inline| {
            if inline {
                let _ = write!(stderr, "\r{line:<72}");
                let _ = stderr.flush();
            } else {
                let _ = writeln!(stderr, "{line}");
            }
        },
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn fetch_archive_for_repo<F>(
    api_base: &str,
    zip_url: &str,
    protocol: &str,
    owner: &str,
    repo: &str,
    token: Option<&str>,
    max_bytes: u64,
    mut report: F,
) -> Result<TempArchive, Failure>
where
    F: FnMut(&str, bool),
{
    let approx_kb = fetch_repo_size_kb(api_base, protocol, owner, repo, token);
    interrupt::check().map_err(|e| Failure(e.to_string()))?;
    if let Some(kb) = approx_kb {
        let approx_mb = kb as f64 / 1024.0;
        report(
            &format!(
                "Full repository archive is approximately {approx_mb:.1} MB; consider pasting a /tree/<ref>/<subdir> URL to download only needed files."
            ),
            false,
        );
    } else {
        report(
            "Downloading full repository archive; consider pasting a /tree/<ref>/<subdir> URL to download only needed files.",
            false,
        );
    }
    fetch_archive_with_progress(
        zip_url,
        protocol,
        token.is_some(),
        max_bytes,
        approx_kb,
        report,
    )
}

pub(crate) fn fetch_archive_with_progress<F>(
    url: &str,
    protocol: &str,
    has_token: bool,
    max_bytes: u64,
    approx_kb: Option<u64>,
    mut report: F,
) -> Result<TempArchive, Failure>
where
    F: FnMut(&str, bool),
{
    let path = unique_temp_file("unrattle-gh", "zip")?;
    let archive = TempArchive {
        #[cfg(unix)]
        _registered: interrupt::DownloadPath::new(0, &path).map_err(|e| Failure(e.to_string()))?,
        path,
    };
    let hdr_guard = TempFileGuard(unique_temp_file("unrattle-hdr", "txt")?);
    #[cfg(unix)]
    let _header =
        interrupt::DownloadPath::new(1, &hdr_guard.0).map_err(|e| Failure(e.to_string()))?;
    let fail = |e: io::Error| Failure(format!("GitHub archive download requires curl: {e}"));
    let max_str = max_bytes.to_string();

    let mut curl = Curl::spawn(
        Command::new("curl")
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
                "--dump-header",
            ])
            .arg(&hdr_guard.0)
            .arg("--output")
            .arg(archive.path())
            .args(["--url", url])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )
    .map_err(fail)?;

    let mut content_length: Option<u64> = None;
    let mut showed_inline = false;
    let status = loop {
        match curl.poll().map_err(fail)? {
            Some(s) => break s,
            None => {
                if content_length.is_none() {
                    content_length = parse_content_length_from_file(&hdr_guard.0);
                }
                let downloaded = fs::metadata(archive.path()).map(|m| m.len()).unwrap_or(0);
                if downloaded > 0 {
                    let msg = format_archive_progress(downloaded, content_length, approx_kb);
                    report(&msg, true);
                    showed_inline = true;
                }
                std::thread::sleep(Duration::from_millis(150));
            }
        }
    };

    let child = &mut curl.child;
    let mut out_buf = Vec::new();
    let _ = child.stdout.take().unwrap().read_to_end(&mut out_buf);
    let mut err_buf = Vec::new();
    let _ = child.stderr.take().unwrap().read_to_end(&mut err_buf);

    if content_length.is_none() {
        content_length = parse_content_length_from_file(&hdr_guard.0);
    }

    let code = String::from_utf8_lossy(&out_buf);
    let trimmed_code = code.trim();
    if !status.success() || trimmed_code != "200" {
        if showed_inline {
            report("", false);
        }
        if status.code() == Some(63) {
            return Err(Failure(format!(
                "GitHub archive exceeds {} MiB size limit",
                max_bytes / (1024 * 1024)
            )));
        }
        if let Ok(http_status) = trimmed_code.parse::<u16>()
            && (http_status == 403 || http_status == 429)
        {
            let dumped_headers = parse_headers_from_file(&hdr_guard.0);
            let synth = HttpResponse {
                status: http_status,
                headers: dumped_headers,
                body: Vec::new(),
            };
            if let Some(err) = check_rate_limit(&synth, has_token) {
                return Err(err);
            }
            if http_status == 403 {
                return Err(Failure(
                    "GitHub archive access denied (HTTP 403). If this is a private repository or rate-limited, set GITHUB_TOKEN or convert a local checkout."
                        .into(),
                ));
            }
        }
        let detail = String::from_utf8_lossy(&err_buf).trim().to_owned();
        let suffix = if detail.is_empty() {
            String::new()
        } else {
            format!(": {}", detail.trim_end_matches('.'))
        };
        return Err(Failure(format!(
            "GitHub archive download failed (requires HTTP 200, maximum {} MiB){suffix}. {NETWORK_NEXT_STEP}",
            max_bytes / (1024 * 1024)
        )));
    }
    let meta = fs::metadata(archive.path())
        .map_err(|e| Failure(format!("cannot inspect downloaded archive: {e}")))?;
    if meta.len() > max_bytes {
        if showed_inline {
            report("", false);
        }
        return Err(Failure(format!(
            "GitHub archive exceeds {} MiB size limit",
            max_bytes / (1024 * 1024)
        )));
    }
    let final_msg = format_archive_progress(meta.len(), content_length, approx_kb);
    if showed_inline {
        report(&final_msg, true);
        report("", false);
    } else {
        report(&final_msg, false);
    }
    Ok(archive)
}

// ---------- Minimal RFC 8259 JSON parser (zero external dependencies) ----------

#[derive(Debug, PartialEq)]
pub(crate) enum Json {
    Null,
    Bool(bool),
    Int(u64),
    Float(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub(crate) fn get(&self, key: &str) -> Option<&Json> {
        let Json::Obj(pairs) = self else {
            return None;
        };
        pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub(crate) fn get_str(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Json::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub(crate) fn get_bool(&self, key: &str) -> Option<bool> {
        match self.get(key)? {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }

    fn get_u64(&self, key: &str) -> Option<u64> {
        match self.get(key)? {
            Json::Int(n) => Some(*n),
            _ => None,
        }
    }

    fn get_array(&self, key: &str) -> Option<&[Json]> {
        match self.get(key)? {
            Json::Arr(a) => Some(a.as_slice()),
            _ => None,
        }
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

pub(crate) fn parse_json(input: &str) -> Result<Json, String> {
    let mut p = JsonParser {
        bytes: input.as_bytes(),
        pos: 0,
    };
    let val = p.parse_value(0)?;
    p.skip_ws();
    if p.pos != p.bytes.len() {
        return Err(format!("trailing bytes at offset {}", p.pos));
    }
    Ok(val)
}

impl<'a> JsonParser<'a> {
    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > 64 {
            return Err("JSON nesting too deep".into());
        }
        self.skip_ws();
        match self.peek() {
            Some(b'"') => self.parse_string().map(Json::Str),
            Some(b'{') => self.parse_object(depth + 1),
            Some(b'[') => self.parse_array(depth + 1),
            Some(b't') => self.expect_literal(b"true", Json::Bool(true)),
            Some(b'f') => self.expect_literal(b"false", Json::Bool(false)),
            Some(b'n') => self.expect_literal(b"null", Json::Null),
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            Some(other) => Err(format!(
                "unexpected byte 0x{other:02x} at offset {}",
                self.pos
            )),
            None => Err("unexpected end of JSON".into()),
        }
    }

    fn expect_literal(&mut self, lit: &[u8], val: Json) -> Result<Json, String> {
        if self.bytes[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(val)
        } else {
            Err(format!("invalid literal at offset {}", self.pos))
        }
    }

    fn parse_hex4(&mut self) -> Result<u16, String> {
        if self.pos + 4 > self.bytes.len() {
            return Err("truncated \\u escape".into());
        }
        let s = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
            .map_err(|_| "invalid \\u escape".to_owned())?;
        let val = u16::from_str_radix(s, 16).map_err(|_| "invalid hex in \\u escape".to_owned())?;
        self.pos += 4;
        Ok(val)
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err(format!("expected '\"' at offset {}", self.pos));
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let Some(&esc) = self.bytes.get(self.pos) else {
                    return Err("truncated escape in string".into());
                };
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code) {
                            if !self.bytes[self.pos..].starts_with(b"\\u") {
                                return Err("unpaired high surrogate".into());
                            }
                            self.pos += 2;
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err("invalid low surrogate".into());
                            }
                            let cp =
                                0x10000 + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                            out.push(char::from_u32(cp).ok_or("invalid unicode scalar")?);
                        } else {
                            out.push(char::from_u32(code as u32).ok_or("invalid unicode scalar")?);
                        }
                    }
                    _ => return Err(format!("invalid escape \\{}", esc as char)),
                }
            } else if b < 0x20 {
                return Err("unescaped control character in string".into());
            } else {
                let start = self.pos;
                while self.pos < self.bytes.len()
                    && self.bytes[self.pos] != b'"'
                    && self.bytes[self.pos] != b'\\'
                    && self.bytes[self.pos] >= 0x20
                {
                    self.pos += 1;
                }
                let chunk = std::str::from_utf8(&self.bytes[start..self.pos])
                    .map_err(|_| "invalid UTF-8 in JSON string".to_owned())?;
                out.push_str(chunk);
            }
        }
        Err("unterminated JSON string".into())
    }

    fn parse_number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let mut is_float = false;
        while let Some(b) = self.peek() {
            match b {
                b'0'..=b'9' => self.pos += 1,
                b'.' | b'e' | b'E' => {
                    is_float = true;
                    self.pos += 1;
                    if matches!(b, b'e' | b'E') && matches!(self.peek(), Some(b'+' | b'-')) {
                        self.pos += 1;
                    }
                }
                _ => break,
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| "invalid number".to_owned())?;
        if !is_float
            && !text.starts_with('-')
            && let Ok(n) = text.parse::<u64>()
        {
            return Ok(Json::Int(n));
        }
        let f = text
            .parse::<f64>()
            .map_err(|_| format!("invalid JSON number '{text}'"))?;
        Ok(Json::Float(f))
    }

    fn parse_array(&mut self, depth: usize) -> Result<Json, String> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Arr(items));
        }
        loop {
            items.push(self.parse_value(depth)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Arr(items));
                }
                _ => return Err(format!("expected ',' or ']' at offset {}", self.pos)),
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<Json, String> {
        self.pos += 1; // '{'
        let mut pairs = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Obj(pairs));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(format!("expected ':' at offset {}", self.pos));
            }
            self.pos += 1;
            let val = self.parse_value(depth)?;
            pairs.push((key, val));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Obj(pairs));
                }
                _ => return Err(format!("expected ',' or '}}' at offset {}", self.pos)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::Arc;

    fn spawn_mock_http<F>(expected_requests: usize, handler: F) -> String
    where
        F: Fn(&str, &str) -> (u16, Vec<(String, String)>, Vec<u8>) + Send + Sync + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handler = Arc::new(handler);
        std::thread::spawn(move || {
            for _ in 0..expected_requests {
                let Ok((mut socket, _)) = listener.accept() else {
                    break;
                };
                let h = Arc::clone(&handler);
                std::thread::spawn(move || {
                    let mut buf = [0u8; 8192];
                    let n = socket.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let path = req
                        .lines()
                        .next()
                        .and_then(|l| l.split_whitespace().nth(1))
                        .unwrap_or("/");
                    let (status, extra_headers, body) = h(path, &req);
                    let reason = match status {
                        200 => "OK",
                        403 => "Forbidden",
                        404 => "Not Found",
                        429 => "Too Many Requests",
                        _ => "Error",
                    };
                    let mut resp = format!("HTTP/1.1 {status} {reason}\r\n");
                    resp.push_str(&format!("Content-Length: {}\r\n", body.len()));
                    for (k, v) in extra_headers {
                        resp.push_str(&format!("{k}: {v}\r\n"));
                    }
                    resp.push_str("Connection: close\r\n\r\n");
                    let _ = socket.write_all(resp.as_bytes());
                    let _ = socket.write_all(&body);
                });
            }
        });
        format!("http://{addr}")
    }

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
                zip_url: "https://codeload.github.com/anthropics/rattle/zip/HEAD".into(),
                default_name: "rattle".into(),
            }
        );
        assert_eq!(
            parse("https://github.com/anthropics/rattle/tree/main/rattle/tests/first_programs/")
                .unwrap(),
            Target::Tree {
                owner: "anthropics".into(),
                repo: "rattle".into(),
                git_ref: "main".into(),
                subdir: "rattle/tests/first_programs".into(),
                default_name: "first_programs".into(),
            }
        );
        assert_eq!(
            parse("https://github.com/anthropics/rattle/tree/main").unwrap(),
            Target::Archive {
                owner: "anthropics".into(),
                repo: "rattle".into(),
                git_ref: Some("main".into()),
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
    fn json_parser_handles_github_payloads() {
        let j = parse_json(
            r#"{"sha":"abc","truncated":false,"size":151161,"tree":[{"path":"src/main.rt","mode":"100644","type":"blob","size":42},{"path":"a\"b\\c\n\u0041","mode":"100644","type":"blob","size":1}]}"#,
        )
        .unwrap();
        assert_eq!(j.get_bool("truncated"), Some(false));
        assert_eq!(j.get_u64("size"), Some(151161));
        let tree = j.get_array("tree").unwrap();
        assert_eq!(tree.len(), 2);
        assert_eq!(tree[0].get_str("path"), Some("src/main.rt"));
        assert_eq!(tree[0].get_u64("size"), Some(42));
        assert_eq!(tree[1].get_str("path"), Some("a\"b\\c\nA"));
        assert!(parse_json("{unterminated").is_err());
    }

    #[test]
    fn fixture_download_converts() {
        let base = spawn_mock_http(1, |_path, _req| {
            (200, vec![], b"#![dialect(Rust)]\nfn main() {}\n".to_vec())
        });
        let url = format!("{base}/file.rt");
        let input = crate::single("file.rt", fetch_file(&url, "=http", None).unwrap());
        let result = crate::project::migrate(input, crate::Mode::Strict);
        assert!(result.write && result.files.len() == 1);
    }

    #[test]
    fn mock_tree_rejects_symlink_entries_with_actionable_path() {
        let tree_json = r#"{
            "sha": "deadbeef", "truncated": false,
            "tree": [
                {"path": "src/main.rt", "mode": "100644", "type": "blob", "size": 45},
                {"path": "linked/src/main.rt", "mode": "120000", "type": "blob", "size": 29}
            ]
        }"#;
        let base = spawn_mock_http(1, move |path, _req| {
            if path == "/repos/acme/demo/git/trees/main:examples%2Fwf?recursive=1" {
                (200, vec![], tree_json.as_bytes().to_vec())
            } else {
                (404, vec![], b"unexpected".to_vec())
            }
        });
        let err = fetch_tree(
            &base,
            &base,
            "=http",
            "acme",
            "demo",
            "main",
            "examples/wf",
            None,
            TreeLimits::default(),
        )
        .unwrap_err();
        assert!(
            err.message.contains("linked/src/main.rt")
                && err.message.contains("symlink")
                && err.message.contains("regular file"),
            "{}",
            err.message
        );
    }

    #[test]
    fn mock_tree_rejects_symlinked_antt_by_name() {
        let tree_json = r#"{
            "sha": "deadbeef", "truncated": false,
            "tree": [
                {"path": "src/main.rt", "mode": "100644", "type": "blob", "size": 45},
                {"path": "proofs/lemma.antt", "mode": "120000", "type": "blob", "size": 12}
            ]
        }"#;
        let base = spawn_mock_http(1, move |path, _req| {
            if path == "/repos/acme/demo/git/trees/main:proj?recursive=1" {
                (200, vec![], tree_json.as_bytes().to_vec())
            } else {
                (404, vec![], b"unexpected".to_vec())
            }
        });
        let err = fetch_tree(
            &base,
            &base,
            "=http",
            "acme",
            "demo",
            "main",
            "proj",
            None,
            TreeLimits::default(),
        )
        .unwrap_err();
        assert!(
            err.message.contains("proofs/lemma.antt") && err.message.contains("symlink"),
            "{}",
            err.message
        );
    }

    #[test]
    fn mock_tree_rate_limit_gives_friendly_hint() {
        let base_anon = spawn_mock_http(1, |_path, _req| {
            (
                403,
                vec![
                    ("X-RateLimit-Remaining".into(), "0".into()),
                    ("X-RateLimit-Reset".into(), "9999999999".into()),
                ],
                br#"{"message":"API rate limit exceeded for 127.0.0.1"}"#.to_vec(),
            )
        });
        let err = fetch_tree(
            &base_anon,
            &base_anon,
            "=http",
            "acme",
            "demo",
            "main",
            "sub",
            None,
            TreeLimits::default(),
        )
        .unwrap_err();
        assert!(
            err.message.contains("60/hour") && err.message.contains("GITHUB_TOKEN"),
            "{}",
            err.message
        );

        let base_tok = spawn_mock_http(1, |_path, _req| {
            (
                429,
                vec![("X-RateLimit-Remaining".into(), "0".into())],
                br#"{"message":"rate limit"}"#.to_vec(),
            )
        });
        let err_tok = fetch_tree(
            &base_tok,
            &base_tok,
            "=http",
            "acme",
            "demo",
            "main",
            "sub",
            Some("tok"),
            TreeLimits::default(),
        )
        .unwrap_err();
        assert!(
            err_tok.message.contains("rate limit exceeded") && !err_tok.message.contains("60/hour"),
            "{}",
            err_tok.message
        );
    }

    #[test]
    fn mock_tree_enforces_file_count_and_size_limits_and_truncation() {
        let truncated_base = spawn_mock_http(1, |_path, _req| {
            (200, vec![], br#"{"truncated":true,"tree":[]}"#.to_vec())
        });
        let err = fetch_tree(
            &truncated_base,
            &truncated_base,
            "=http",
            "acme",
            "demo",
            "main",
            "big",
            None,
            TreeLimits::default(),
        )
        .unwrap_err();
        assert!(err.message.contains("truncated"), "{}", err.message);

        let too_many_base = spawn_mock_http(1, |_path, _req| {
            (
                200,
                vec![],
                br#"{"truncated":false,"tree":[
                    {"path":"a.rt","mode":"100644","type":"blob","size":10},
                    {"path":"b.rt","mode":"100644","type":"blob","size":10},
                    {"path":"c.rt","mode":"100644","type":"blob","size":10}
                ]}"#
                .to_vec(),
            )
        });
        let err = fetch_tree(
            &too_many_base,
            &too_many_base,
            "=http",
            "acme",
            "demo",
            "main",
            "many",
            None,
            TreeLimits {
                max_files: 2,
                ..TreeLimits::default()
            },
        )
        .unwrap_err();
        assert!(
            err.message.contains("2 file download limit"),
            "{}",
            err.message
        );

        let too_big_base = spawn_mock_http(1, |_path, _req| {
            (
                200,
                vec![],
                br#"{"truncated":false,"tree":[
                    {"path":"a.rt","mode":"100644","type":"blob","size":60},
                    {"path":"b.rt","mode":"100644","type":"blob","size":60}
                ]}"#
                .to_vec(),
            )
        });
        let err = fetch_tree(
            &too_big_base,
            &too_big_base,
            "=http",
            "acme",
            "demo",
            "main",
            "big",
            None,
            TreeLimits {
                max_total_bytes: 100,
                ..TreeLimits::default()
            },
        )
        .unwrap_err();
        assert!(
            err.message.contains("total download limit"),
            "{}",
            err.message
        );
    }

    #[test]
    fn fixture_zip_archive_downloads_with_size_hint_and_progress() {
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
        let payload = zip_bytes.clone();
        // 1 repo metadata API call + 1 zip archive download = 2 requests.
        let base = spawn_mock_http(2, move |path, _req| {
            if path == "/repos/acme/demo" {
                (200, vec![], br#"{"size":153600}"#.to_vec())
            } else {
                (200, vec![], payload.clone())
            }
        });
        let zip_url = format!("{base}/demo-main.zip");
        let mut messages = Vec::new();
        let temp = fetch_archive_for_repo(
            &base,
            &zip_url,
            "=http",
            "acme",
            "demo",
            None,
            1024 * 1024,
            |msg, _inline| messages.push(msg.to_owned()),
        )
        .unwrap();

        assert!(
            messages
                .iter()
                .any(|m| m.contains("150.0 MB") && m.contains("/tree/<ref>/<subdir>")),
            "{messages:?}"
        );
        assert!(
            messages
                .iter()
                .any(|m| m.contains("Downloading repository archive:") && m.contains("MB /")),
            "{messages:?}"
        );

        let file = temp.open().unwrap();
        let mut archive =
            crate::zip_read::ZipArchive::open(file, crate::zip_read::Limits::default()).unwrap();
        assert_eq!(archive.entries().len(), 3);
        let first = String::from_utf8(archive.read_entry(1).unwrap()).unwrap();
        assert!(first.contains("println!(\"ok\")"));
    }

    #[test]
    fn parse_http_response_rejects_orphan_interim_and_proxy_headers() {
        let proxy_only = b"HTTP/1.1 200 Connection Established\r\n\r\n";
        let err = parse_http_response(proxy_only).unwrap_err();
        assert!(
            err.message.contains("incomplete HTTP response") && err.message.contains("Next:"),
            "{}",
            err.message
        );

        let continue_only = b"HTTP/1.1 100 Continue\r\n\r\n";
        let err = parse_http_response(continue_only).unwrap_err();
        assert!(
            err.message.contains("incomplete HTTP response"),
            "{}",
            err.message
        );

        let proxy_then_ok =
            b"HTTP/1.1 200 Connection Established\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhi";
        let resp = parse_http_response(proxy_then_ok).unwrap();
        assert_eq!(resp.status, 200);
        assert_eq!(resp.body, b"hi");
    }

    #[test]
    fn parse_http_response_accepts_proxy_success_variants_and_rejects_failures() {
        let cases = [
            "HTTP/1.1 200 OK",
            "HTTP/1.1 200 Connection established",
            "HTTP/1.0 200 Whatever",
        ];
        for status_line in cases {
            let raw = format!(
                "{status_line}\r\nProxy-Agent: mock\r\nX-Extra: yes\r\n\r\nHTTP/2 200\r\nContent-Length: 4\r\n\r\npass"
            );
            let response = parse_http_response(raw.as_bytes()).unwrap();
            assert_eq!(response.status, 200);
            assert_eq!(response.body, b"pass");
        }

        for status in [407, 502] {
            let raw = format!("HTTP/1.1 {status} Proxy failure\r\nContent-Length: 0\r\n\r\n");
            let error = parse_http_response(raw.as_bytes()).unwrap_err();
            assert!(
                error.message.contains(&format!("status {status}")),
                "{}",
                error.message
            );
            assert!(
                error.message.contains("HTTPS_PROXY") && error.message.contains("local checkout")
            );
        }

        let multiple =
            b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\n\r\nHTTP/1.0 200 OK\r\n\r\nbody";
        assert_eq!(parse_http_response(multiple).unwrap().body, b"body");
    }

    #[test]
    fn http_get_rejects_mid_transfer_truncated_body_with_next_step() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let _ = socket.read(&mut buf);
            // Declare 512 bytes in Content-Length, send only a short prefix, then drop the socket.
            let partial =
                b"HTTP/1.1 200 OK\r\nContent-Length: 512\r\nConnection: close\r\n\r\n#![dialect(Rust)]\n";
            let _ = socket.write_all(partial);
            let _ = socket.flush();
        });

        let url = format!("http://{addr}/src/main.rt");
        let err = http_get_with_timeouts(&url, "=http", &[], 64 * 1024, 2, 5).unwrap_err();
        server.join().unwrap();
        assert!(
            err.message.contains("GitHub request failed") && err.message.contains("Next:"),
            "{}",
            err.message
        );
    }

    #[test]
    fn http_get_timeout_and_connect_error_include_next_step() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        let server = std::thread::spawn(move || {
            let (_socket, _) = listener.accept().unwrap();
            // Hold the connection open until the client times out.
            let _ = rx.recv_timeout(Duration::from_secs(5));
        });

        let url = format!("http://{addr}/stall.rt");
        let err = http_get_with_timeouts(&url, "=http", &[], 64 * 1024, 1, 1).unwrap_err();
        let _ = tx.send(());
        server.join().unwrap();
        assert!(
            err.message.contains("GitHub request failed") && err.message.contains("Next:"),
            "{}",
            err.message
        );
    }

    #[test]
    fn fetch_tree_surfaces_mid_transfer_raw_drop_instead_of_empty_file() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            for _ in 0..2 {
                let Ok((mut socket, _)) = listener.accept() else {
                    break;
                };
                let mut buf = [0u8; 4096];
                let n = socket.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/");
                if path.starts_with("/repos/") {
                    let body = br#"{"sha":"abc","truncated":false,"tree":[{"path":"src/main.rt","mode":"100644","type":"blob","size":100}]}"#;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = socket.write_all(resp.as_bytes());
                    let _ = socket.write_all(body);
                } else {
                    // Simulate proxy/upstream disconnect after headers with truncated body.
                    let _ = socket.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\n",
                    );
                }
            }
        });

        let base = format!("http://{addr}");
        let err = fetch_tree(
            &base,
            &base,
            "=http",
            "acme",
            "demo",
            "main",
            "sub",
            None,
            TreeLimits::default(),
        )
        .unwrap_err();
        server.join().unwrap();
        assert!(
            err.message.contains("GitHub request failed") && err.message.contains("Next:"),
            "{}",
            err.message
        );
    }

    #[test]
    fn mock_rate_limit_403_secondary_and_429_retry_after_across_endpoints() {
        // 1. Secondary rate limit (HTTP 403 + Retry-After: 90 + secondary body) without token
        let base_sec = spawn_mock_http(1, |_path, _req| {
            (
                403,
                vec![("Retry-After".into(), "90".into())],
                br#"{"message":"You have exceeded a secondary rate limit. Please wait a few minutes before you try again."}"#.to_vec(),
            )
        });
        let err_sec = fetch_tree(
            &base_sec,
            &base_sec,
            "=http",
            "acme",
            "demo",
            "main",
            "sub",
            None,
            TreeLimits::default(),
        )
        .unwrap_err();
        assert!(
            err_sec.message.contains("secondary rate limit")
                && err_sec.message.contains("HTTP 403")
                && err_sec.message.contains("retry after 90s")
                && err_sec.message.contains("GITHUB_TOKEN")
                && err_sec.message.contains("local checkout"),
            "{}",
            err_sec.message
        );

        // 2. HTTP 429 on single raw file download with Retry-After > 120s (formats in minutes)
        let base_file_429 = spawn_mock_http(1, |_path, _req| {
            (
                429,
                vec![("Retry-After".into(), "180".into())],
                b"Too Many Requests".to_vec(),
            )
        });
        let file_url = format!("{base_file_429}/src/main.rt");
        let err_file = fetch_file(&file_url, "=http", None).unwrap_err();
        assert!(
            err_file.message.contains("HTTP 429")
                && err_file.message.contains("retry after ~3 min")
                && err_file.message.contains("GITHUB_TOKEN"),
            "{}",
            err_file.message
        );

        // 3. HTTP 429 with HTTP-date Retry-After on authenticated request
        let base_date = spawn_mock_http(1, |_path, _req| {
            (
                429,
                vec![("Retry-After".into(), "Wed, 21 Oct 2026 07:28:00 GMT".into())],
                b"Too Many Requests".to_vec(),
            )
        });
        let err_date = fetch_tree(
            &base_date,
            &base_date,
            "=http",
            "acme",
            "demo",
            "main",
            "sub",
            Some("ghp_test"),
            TreeLimits::default(),
        )
        .unwrap_err();
        assert!(
            err_date.message.contains("HTTP 429")
                && err_date
                    .message
                    .contains("retry after Wed, 21 Oct 2026 07:28:00 GMT")
                && !err_date.message.contains("60/hour"),
            "{}",
            err_date.message
        );

        // 4. Repository archive (codeload ZIP) returning HTTP 429 with Retry-After
        let base_arch_429 = spawn_mock_http(2, |path, _req| {
            if path == "/repos/acme/demo" {
                (
                    403,
                    vec![("X-RateLimit-Remaining".into(), "0".into())],
                    br#"{"message":"API rate limit exceeded"}"#.to_vec(),
                )
            } else {
                (
                    429,
                    vec![("Retry-After".into(), "45".into())],
                    b"Too Many Requests".to_vec(),
                )
            }
        });
        let zip_url = format!("{base_arch_429}/demo-main.zip");
        let err_arch = fetch_archive_for_repo(
            &base_arch_429,
            &zip_url,
            "=http",
            "acme",
            "demo",
            None,
            1024 * 1024,
            |_msg, _inline| {},
        )
        .err()
        .expect("archive 429 must fail");
        assert!(
            err_arch.message.contains("HTTP 429")
                && err_arch.message.contains("retry after 45s")
                && err_arch.message.contains("GITHUB_TOKEN"),
            "{}",
            err_arch.message
        );

        // 5. Repository archive returning HTTP 403 with X-RateLimit-Remaining: 0 + X-RateLimit-Reset
        let future_reset = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
            + 300;
        let base_arch_403 = spawn_mock_http(2, move |path, _req| {
            if path == "/repos/acme/demo" {
                (200, vec![], br#"{"size":512}"#.to_vec())
            } else {
                (
                    403,
                    vec![
                        ("X-RateLimit-Remaining".into(), "0".into()),
                        ("X-RateLimit-Reset".into(), future_reset.to_string()),
                    ],
                    b"Forbidden".to_vec(),
                )
            }
        });
        let zip_url_403 = format!("{base_arch_403}/demo-main.zip");
        let err_arch_403 = fetch_archive_for_repo(
            &base_arch_403,
            &zip_url_403,
            "=http",
            "acme",
            "demo",
            None,
            1024 * 1024,
            |_msg, _inline| {},
        )
        .err()
        .expect("archive 403 must fail");
        assert!(
            err_arch_403.message.contains("HTTP 403")
                && err_arch_403.message.contains("resets in ~")
                && err_arch_403.message.contains("GITHUB_TOKEN"),
            "{}",
            err_arch_403.message
        );
    }
}
