//! Non-intrusive stable release update checker, toolchain doctor, and user config store.
//!
//! Privacy & offline guarantees:
//! - Only contacts `https://api.github.com/repos/wnzai/unrattle/releases/latest` (read-only GET).
//! - Uploads zero user data, source code, filenames, machine IDs, or version telemetry.
//! - Automatic reminders run only on interactive TTY sessions, at most once per 6 hours
//!   (cached in the user's cache directory), with a <= 2s timeout, never in pipes/CI/scripts,
//!   never with `--json`/`--offline`/`--quiet`, never on `--version`/`--help`,
//!   and never fail or block offline usage.
//! - Never performs silent installation; only prints verified upgrade instructions.

use crate::github;
use crate::{Failure, usage};
use std::env;
use std::ffi::OsString;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use unrattle::project::json_quote;

pub const DEFAULT_RELEASE_API_URL: &str =
    "https://api.github.com/repos/wnzai/unrattle/releases/latest";
pub const RELEASES_PAGE_URL: &str = "https://github.com/wnzai/unrattle/releases";
pub const DEFAULT_CHECK_INTERVAL_SECS: u64 = 6 * 60 * 60;
const MIN_RUST_VERSION: SemVer = SemVer {
    major: 1,
    minor: 88,
    patch: 0,
};
const RELEASE_JSON_LIMIT: u64 = 256 * 1024;
const AUTO_CONNECT_TIMEOUT_SECS: u64 = 1;
const AUTO_MAX_TIME_SECS: u64 = 2;
const MANUAL_CONNECT_TIMEOUT_SECS: u64 = 5;
const MANUAL_MAX_TIME_SECS: u64 = 8;

/// Strictly stable `MAJOR.MINOR.PATCH` semantic version (no prerelease or build metadata).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl SemVer {
    pub fn parse_stable(raw: &str) -> Option<Self> {
        let s = raw.trim();
        let s = s.strip_prefix('v').unwrap_or(s);
        let mut parts = s.split('.');
        let major = parse_component(parts.next()?)?;
        let minor = parse_component(parts.next()?)?;
        let patch = parse_component(parts.next()?)?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
        })
    }
}

impl fmt::Display for SemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

fn parse_component(part: &str) -> Option<u64> {
    if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if part.len() > 1 && part.starts_with('0') {
        return None;
    }
    part.parse().ok()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserConfig {
    pub auto_update_check: bool,
    pub skip_version: Option<SemVer>,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            auto_update_check: true,
            skip_version: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateState {
    pub last_checked_unix: u64,
    pub latest_version: Option<SemVer>,
    pub latest_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: SemVer,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckOutcome {
    UpdateAvailable(ReleaseInfo),
    UpToDate { current: SemVer, latest: SemVer },
    NoStableRelease,
}

pub fn current_version() -> SemVer {
    SemVer::parse_stable(env!("CARGO_PKG_VERSION")).expect("CARGO_PKG_VERSION must be valid semver")
}

fn is_truthy_env(name: &str) -> bool {
    match env::var(name) {
        Ok(val) => {
            let trimmed = val.trim();
            !trimmed.is_empty()
                && !matches!(
                    trimmed.to_ascii_lowercase().as_str(),
                    "0" | "false" | "no" | "off"
                )
        }
        Err(_) => false,
    }
}

pub fn is_offline_env() -> bool {
    is_truthy_env("UNRATTLE_OFFLINE")
}

pub fn auto_check_suppressed_by_env() -> bool {
    is_truthy_env("CI")
        || is_truthy_env("NO_UPDATE_NOTIFIER")
        || is_truthy_env("UNRATTLE_NO_UPDATE_CHECK")
        || is_offline_env()
}

pub fn config_dir() -> Option<PathBuf> {
    if let Ok(dir) = env::var("UNRATTLE_CONFIG_DIR") {
        let trimmed = dir.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    #[cfg(windows)]
    {
        if let Ok(appdata) = env::var("APPDATA")
            && !appdata.trim().is_empty()
        {
            return Some(PathBuf::from(appdata).join("unrattle"));
        }
        if let Ok(profile) = env::var("USERPROFILE")
            && !profile.trim().is_empty()
        {
            return Some(PathBuf::from(profile).join(".config").join("unrattle"));
        }
        None
    }
    #[cfg(not(windows))]
    {
        if let Ok(xdg) = env::var("XDG_CONFIG_HOME")
            && !xdg.trim().is_empty()
        {
            return Some(PathBuf::from(xdg).join("unrattle"));
        }
        if let Ok(home) = env::var("HOME")
            && !home.trim().is_empty()
        {
            return Some(PathBuf::from(home).join(".config").join("unrattle"));
        }
        None
    }
}

/// Directory for transient cached release metadata (`update-state.toml`).
/// Honors `UNRATTLE_CACHE_DIR`, then `UNRATTLE_CONFIG_DIR` (for isolated tests/envs),
/// then the OS standard user cache directory.
pub fn cache_dir() -> Option<PathBuf> {
    if let Ok(dir) = env::var("UNRATTLE_CACHE_DIR") {
        let trimmed = dir.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    if let Ok(dir) = env::var("UNRATTLE_CONFIG_DIR") {
        let trimmed = dir.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    #[cfg(windows)]
    {
        if let Ok(local) = env::var("LOCALAPPDATA")
            && !local.trim().is_empty()
        {
            return Some(PathBuf::from(local).join("unrattle").join("cache"));
        }
        if let Ok(profile) = env::var("USERPROFILE")
            && !profile.trim().is_empty()
        {
            return Some(PathBuf::from(profile).join(".cache").join("unrattle"));
        }
        config_dir()
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(xdg) = env::var("XDG_CACHE_HOME")
            && !xdg.trim().is_empty()
        {
            return Some(PathBuf::from(xdg).join("unrattle"));
        }
        if let Ok(home) = env::var("HOME")
            && !home.trim().is_empty()
        {
            return Some(
                PathBuf::from(home)
                    .join("Library")
                    .join("Caches")
                    .join("unrattle"),
            );
        }
        config_dir()
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        if let Ok(xdg) = env::var("XDG_CACHE_HOME")
            && !xdg.trim().is_empty()
        {
            return Some(PathBuf::from(xdg).join("unrattle"));
        }
        if let Ok(home) = env::var("HOME")
            && !home.trim().is_empty()
        {
            return Some(PathBuf::from(home).join(".cache").join("unrattle"));
        }
        config_dir()
    }
}

fn load_state_with_fallback(cache: &Path, config: Option<&Path>) -> UpdateState {
    if state_file_path(cache).is_file() {
        return load_state_from(cache);
    }
    if let Some(cfg) = config
        && cfg != cache
        && state_file_path(cfg).is_file()
    {
        return load_state_from(cfg);
    }
    UpdateState::default()
}

/// Upper bound for `config.toml` / `update-state.toml`. Real files are a few
/// hundred bytes; anything larger is corrupt and treated as absent.
const SMALL_FILE_LIMIT: u64 = 64 * 1024;

/// Reads a small UTF-8 settings file without ever blocking or panicking.
///
/// Returns `None` for missing files, non-regular files (a FIFO would block
/// `read_to_string` forever, a device could stream endlessly), files over
/// [`SMALL_FILE_LIMIT`], unreadable files, and invalid UTF-8. The file is
/// opened non-blocking on Unix so a FIFO swapped in after the metadata check
/// cannot hang the CLI either.
fn read_small_text_file(path: &Path) -> Option<String> {
    if !fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // O_NONBLOCK: 0x0004 on Apple/FreeBSD, 0o4000 on Linux/Android for the
        // architectures listed (MIPS/SPARC/Alpha use other values and rely on
        // the regular-file metadata checks alone).
        #[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd"))]
        opts.custom_flags(0x0004);
        #[cfg(all(
            any(target_os = "linux", target_os = "android"),
            any(
                target_arch = "x86",
                target_arch = "x86_64",
                target_arch = "arm",
                target_arch = "aarch64",
                target_arch = "riscv64",
                target_arch = "powerpc64",
                target_arch = "s390x",
                target_arch = "loongarch64"
            )
        ))]
        opts.custom_flags(0o4000);
    }
    let file = opts.open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(SMALL_FILE_LIMIT + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > SMALL_FILE_LIMIT {
        return None;
    }
    String::from_utf8(bytes).ok()
}

fn config_file_path(dir: &Path) -> PathBuf {
    dir.join("config.toml")
}

fn state_file_path(dir: &Path) -> PathBuf {
    dir.join("update-state.toml")
}

fn parse_toml_string(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        let inner = &trimmed[1..trimmed.len() - 1];
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next()? {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    other => out.push(other),
                }
            } else {
                out.push(c);
            }
        }
        Some(out)
    } else {
        None
    }
}

fn format_toml_string(val: &str) -> String {
    let mut out = String::with_capacity(val.len() + 2);
    out.push('"');
    for c in val.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn load_config_from(dir: &Path) -> UserConfig {
    let Some(text) = read_small_text_file(&config_file_path(dir)) else {
        return UserConfig::default();
    };
    parse_config_text(&text)
}

fn parse_config_text(text: &str) -> UserConfig {
    let mut cfg = UserConfig::default();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, val)) = trimmed.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let val = val.split('#').next().unwrap_or("").trim();
        match key {
            "auto_update_check" => {
                if val == "true" {
                    cfg.auto_update_check = true;
                } else if val == "false" {
                    cfg.auto_update_check = false;
                }
            }
            "skip_version" => {
                if let Some(s) = parse_toml_string(val) {
                    cfg.skip_version = if s.is_empty() {
                        None
                    } else {
                        SemVer::parse_stable(&s)
                    };
                }
            }
            _ => {}
        }
    }
    cfg
}

/// Saves `config.toml` while preserving any unrelated comments or user keys.
pub fn save_config_to(dir: &Path, cfg: &UserConfig) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let path = config_file_path(dir);
    // Refuse FIFOs, dangling links, etc. before reading or rendering anything.
    resolve_write_target(&path)?;
    let existing = read_small_text_file(&path).unwrap_or_default();
    let rendered = render_config_preserving(&existing, cfg);
    atomic_write(&path, rendered.as_bytes())
}

fn render_config_preserving(existing: &str, cfg: &UserConfig) -> String {
    let auto_line = format!("auto_update_check = {}", cfg.auto_update_check);
    let skip_val = cfg.skip_version.map(|v| v.to_string()).unwrap_or_default();
    let skip_line = format!("skip_version = {}", format_toml_string(&skip_val));

    if existing.trim().is_empty() {
        return format!(
            "# UnRattle user configuration (preserved across upgrades)\n{auto_line}\n{skip_line}\n"
        );
    }

    let mut out = Vec::new();
    let mut saw_auto = false;
    let mut saw_skip = false;
    for line in existing.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('#')
            && let Some((key, _)) = trimmed.split_once('=')
        {
            match key.trim() {
                "auto_update_check" => {
                    out.push(auto_line.clone());
                    saw_auto = true;
                    continue;
                }
                "skip_version" => {
                    out.push(skip_line.clone());
                    saw_skip = true;
                    continue;
                }
                _ => {}
            }
        }
        out.push(line.to_owned());
    }
    if !saw_auto {
        out.push(auto_line);
    }
    if !saw_skip {
        out.push(skip_line);
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
}

pub fn load_state_from(dir: &Path) -> UpdateState {
    let Some(text) = read_small_text_file(&state_file_path(dir)) else {
        return UpdateState::default();
    };
    let mut state = UpdateState::default();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, val)) = trimmed.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let val = val.trim();
        match key {
            "last_checked_unix" => {
                if let Ok(ts) = val.parse::<u64>() {
                    state.last_checked_unix = ts;
                }
            }
            "latest_version" => {
                if let Some(s) = parse_toml_string(val) {
                    state.latest_version = SemVer::parse_stable(&s);
                }
            }
            "latest_url" => {
                if let Some(s) = parse_toml_string(val)
                    && is_safe_release_url(&s)
                {
                    state.latest_url = Some(s);
                }
            }
            _ => {}
        }
    }
    state
}

pub fn save_state_to(dir: &Path, state: &UpdateState) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let path = state_file_path(dir);
    let version = state
        .latest_version
        .map(|v| v.to_string())
        .unwrap_or_default();
    let url = state.latest_url.as_deref().unwrap_or("");
    let content = format!(
        "# UnRattle cached release metadata (safe to delete)\nlast_checked_unix = {}\nlatest_version = {}\nlatest_url = {}\n",
        state.last_checked_unix,
        format_toml_string(&version),
        format_toml_string(url),
    );
    atomic_write(&path, content.as_bytes())
}

/// Chooses the file `atomic_write` should replace for `path`.
///
/// A symlinked settings file (GNU Stow, Nix/Home Manager, dotfile repos) is
/// resolved so the real target is updated and the link itself survives.
/// Dangling links, link loops, and anything that is not a regular file (or
/// a link to one), such as a FIFO, socket, device, or directory, are refused
/// with an error instead of being replaced or opened.
fn resolve_write_target(path: &Path) -> io::Result<PathBuf> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(path.to_path_buf()),
        Err(err) => return Err(err),
    };
    let target = if meta.file_type().is_symlink() {
        fs::canonicalize(path).map_err(|err| {
            io::Error::new(
                err.kind(),
                format!(
                    "{} is a dangling or looping symlink ({err}); fix or remove the link",
                    path.display()
                ),
            )
        })?
    } else {
        path.to_path_buf()
    };
    if !fs::metadata(&target)?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{} is not a regular file", target.display()),
        ));
    }
    Ok(target)
}

fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let target = resolve_write_target(path)?;
    let path = target.as_path();
    // Keep an existing file's mode (e.g. 0600) on the replacement.
    #[cfg(unix)]
    let existing_perms = fs::metadata(path).ok().map(|meta| meta.permissions());
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unrattle");
    for _ in 0..32 {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let tmp = parent.join(format!(".{name}.tmp-{}-{n}", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&tmp) {
            Ok(mut file) => {
                let res = file.write_all(bytes).and_then(|()| file.sync_all());
                drop(file);
                #[cfg(unix)]
                let res = res.and_then(|()| match &existing_perms {
                    Some(perms) => fs::set_permissions(&tmp, perms.clone()),
                    None => Ok(()),
                });
                if let Err(err) = res {
                    let _ = fs::remove_file(&tmp);
                    return Err(err);
                }
                if let Err(err) = fs::rename(&tmp, path) {
                    // On Windows rename cannot overwrite an existing file.
                    #[cfg(windows)]
                    {
                        let _ = fs::remove_file(path);
                        if fs::rename(&tmp, path).is_ok() {
                            return Ok(());
                        }
                    }
                    let _ = fs::remove_file(&tmp);
                    return Err(err);
                }
                return Ok(());
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    }
    Err(io::Error::other("could not create temporary config file"))
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn check_interval_secs() -> u64 {
    env::var("UNRATTLE_UPDATE_INTERVAL_SECS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(DEFAULT_CHECK_INTERVAL_SECS)
}

fn resolve_api_endpoint() -> Result<(String, &'static str), Failure> {
    if let Ok(custom) = env::var("UNRATTLE_UPDATE_API_URL") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            if trimmed.starts_with("https://api.github.com/") {
                return Ok((trimmed.to_owned(), "=https"));
            }
            if trimmed.starts_with("http://127.0.0.1:") || trimmed.starts_with("http://localhost:")
            {
                return Ok((trimmed.to_owned(), "=http"));
            }
            return Err(Failure(
                "UNRATTLE_UPDATE_API_URL must point to https://api.github.com/ or a loopback test server"
                    .into(),
            ));
        }
    }
    Ok((DEFAULT_RELEASE_API_URL.to_owned(), "=https"))
}

fn is_safe_release_url(url: &str) -> bool {
    url.starts_with("https://github.com/wnzai/unrattle/releases/")
        && !url.bytes().any(|b| b < 0x20 || b == 0x7f)
}

pub fn parse_stable_release_json(body: &[u8]) -> Result<Option<ReleaseInfo>, Failure> {
    let text = std::str::from_utf8(body)
        .map_err(|_| Failure("GitHub release metadata was not valid UTF-8".into()))?;
    let json = github::parse_json(text)
        .map_err(|e| Failure(format!("invalid GitHub release JSON: {e}")))?;

    if json.get_bool("draft") == Some(true) || json.get_bool("prerelease") == Some(true) {
        return Ok(None);
    }
    let Some(tag) = json.get_str("tag_name") else {
        return Ok(None);
    };
    let Some(version) = SemVer::parse_stable(tag) else {
        // Ignore prerelease tags (e.g. v0.7.0-rc.1) or non-semver tags.
        return Ok(None);
    };
    let url = json
        .get_str("html_url")
        .filter(|u| is_safe_release_url(u))
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{RELEASES_PAGE_URL}/tag/v{version}"));
    Ok(Some(ReleaseInfo { version, url }))
}

pub fn fetch_latest_stable(
    connect_timeout_secs: u64,
    max_time_secs: u64,
) -> Result<Option<ReleaseInfo>, Failure> {
    let (url, protocol) = resolve_api_endpoint()?;
    let token = github::env_github_token();
    let headers = github::github_api_headers(token.as_deref());
    let resp = github::http_get_with_timeouts(
        &url,
        protocol,
        &headers,
        RELEASE_JSON_LIMIT,
        connect_timeout_secs,
        max_time_secs,
    )?;
    if let Some(err) = github::check_rate_limit(&resp, token.is_some()) {
        return Err(err);
    }
    if resp.status == 404 {
        return Ok(None);
    }
    if resp.status != 200 {
        return Err(Failure(format!(
            "update check failed (GitHub API HTTP {})",
            resp.status
        )));
    }
    parse_stable_release_json(&resp.body)
}

pub fn evaluate_release(current: SemVer, latest: Option<ReleaseInfo>) -> CheckOutcome {
    match latest {
        Some(info) if info.version > current => CheckOutcome::UpdateAvailable(info),
        Some(info) => CheckOutcome::UpToDate {
            current,
            latest: info.version,
        },
        None => CheckOutcome::NoStableRelease,
    }
}

fn format_interactive_notice(current: SemVer, latest: SemVer, url: &str) -> String {
    #[cfg(windows)]
    {
        format!(
            "Update available: unrattle {current} -> {latest} | Run `unrattle update` or visit {url}"
        )
    }
    #[cfg(not(windows))]
    {
        let tag = format!("v{latest}");
        format!(
            "Update available: unrattle {current} -> {latest} | Upgrade: curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/{tag}/scripts/install.sh | sh -s -- {tag} | {url}"
        )
    }
}

/// Core interactive reminder implementation, factored for deterministic unit tests.
fn maybe_notify_with(
    is_tty: bool,
    suppressed: bool,
    cfg_dir: &Path,
    cache_path: &Path,
    out: &mut dyn Write,
) {
    if !is_tty || suppressed || auto_check_suppressed_by_env() {
        return;
    }
    let cfg = load_config_from(cfg_dir);
    if !cfg.auto_update_check {
        return;
    }
    let current = current_version();
    let mut state = load_state_with_fallback(cache_path, Some(cfg_dir));
    let now = now_unix();
    let interval = check_interval_secs();

    let needs_refresh = now.saturating_sub(state.last_checked_unix) >= interval;
    if needs_refresh {
        state.last_checked_unix = now;
        if let Ok(maybe_release) =
            fetch_latest_stable(AUTO_CONNECT_TIMEOUT_SECS, AUTO_MAX_TIME_SECS)
        {
            match maybe_release {
                Some(info) => {
                    state.latest_version = Some(info.version);
                    state.latest_url = Some(info.url);
                }
                None => {
                    state.latest_version = None;
                    state.latest_url = None;
                }
            }
        }
        // Best-effort save: never fail or warn on read-only/unwritable cache directories.
        let _ = save_state_to(cache_path, &state);
    }

    if let Some(latest) = state.latest_version
        && latest > current
        && cfg.skip_version != Some(latest)
    {
        let url = state
            .latest_url
            .unwrap_or_else(|| format!("{RELEASES_PAGE_URL}/tag/v{latest}"));
        let _ = writeln!(out, "{}", format_interactive_notice(current, latest, &url));
    }
}

/// Performs a bounded, rate-limited, non-intrusive update reminder on interactive TTY sessions.
/// Never prints to stdout, never blocks offline work, never fails the command, never silently installs.
pub fn maybe_notify_interactive(suppressed: bool) {
    if suppressed || !io::stdout().is_terminal() || !io::stderr().is_terminal() {
        return;
    }
    if auto_check_suppressed_by_env() {
        return;
    }
    let Some(cfg_dir) = config_dir() else {
        return;
    };
    let cache_path = cache_dir().unwrap_or_else(|| cfg_dir.clone());
    let mut err = io::stderr().lock();
    maybe_notify_with(true, false, &cfg_dir, &cache_path, &mut err);
}

#[derive(Debug, Clone)]
struct ToolProbe {
    available: bool,
    version_line: Option<String>,
    semver: Option<SemVer>,
}

fn parse_first_semver(line: &str) -> Option<SemVer> {
    for token in line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-')) {
        let base = token.split('-').next().unwrap_or(token);
        if let Some(v) = SemVer::parse_stable(base) {
            return Some(v);
        }
    }
    None
}

fn probe_tool(cmd: &str) -> ToolProbe {
    let output = Command::new(cmd)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output();
    match output {
        Ok(out) if out.status.success() => {
            let line = String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            let semver = line.as_deref().and_then(parse_first_semver);
            ToolProbe {
                available: true,
                version_line: line,
                semver,
            }
        }
        _ => ToolProbe {
            available: false,
            version_line: None,
            semver: None,
        },
    }
}

fn quick_upgrade_command(version: SemVer) -> String {
    let tag = format!("v{version}");
    #[cfg(windows)]
    {
        format!("unrattle update  # then download unrattle-{tag}-x86_64-pc-windows-msvc.zip")
    }
    #[cfg(not(windows))]
    {
        format!(
            "curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/{tag}/scripts/install.sh | sh -s -- {tag}"
        )
    }
}

pub fn run_check_update_command(args: &[OsString]) -> Result<bool, Failure> {
    let mut offline = false;
    let mut json = false;
    for arg in args {
        match arg.to_str() {
            Some("--offline") => offline = true,
            Some("--json") => json = true,
            _ => {
                return Err(usage(
                    "check-update accepts optional --offline and --json flags",
                ));
            }
        }
    }
    run_check_action(offline, json)
}

fn run_check_action(offline_flag: bool, json: bool) -> Result<bool, Failure> {
    let current = current_version();
    let cache = cache_dir();
    let dir = config_dir();
    let offline = offline_flag || is_offline_env();
    if offline {
        if json {
            println!(
                "{{\"current\":{},\"status\":\"offline\",\"update_available\":false,\"releases_url\":{}}}",
                json_quote(&current.to_string()),
                json_quote(RELEASES_PAGE_URL)
            );
        } else {
            eprintln!(
                "Offline mode (--offline / UNRATTLE_OFFLINE): skipped network update check. Check {RELEASES_PAGE_URL} when online."
            );
        }
        return Ok(false);
    }
    let fetched = match fetch_latest_stable(MANUAL_CONNECT_TIMEOUT_SECS, MANUAL_MAX_TIME_SECS) {
        Ok(info) => info,
        Err(Failure { message: msg, .. }) => {
            if json {
                println!(
                    "{{\"current\":{},\"status\":\"error\",\"error\":{},\"update_available\":false,\"releases_url\":{}}}",
                    json_quote(&current.to_string()),
                    json_quote(&msg),
                    json_quote(RELEASES_PAGE_URL)
                );
            } else {
                eprintln!("Could not check for updates: {msg}");
                eprintln!("Releases page: {RELEASES_PAGE_URL}");
            }
            return Ok(false);
        }
    };
    if let Some(c) = &cache {
        let state = UpdateState {
            last_checked_unix: now_unix(),
            latest_version: fetched.as_ref().map(|r| r.version),
            latest_url: fetched.as_ref().map(|r| r.url.clone()),
        };
        let _ = save_state_to(c, &state);
    }
    match evaluate_release(current, fetched) {
        CheckOutcome::UpdateAvailable(info) => {
            if json {
                println!(
                    "{{\"current\":{},\"latest\":{},\"status\":\"update_available\",\"update_available\":true,\"release_url\":{},\"upgrade_command\":{}}}",
                    json_quote(&current.to_string()),
                    json_quote(&info.version.to_string()),
                    json_quote(&info.url),
                    json_quote(&quick_upgrade_command(info.version))
                );
            } else {
                print_upgrade_instructions(current, &info, dir.as_deref());
            }
        }
        CheckOutcome::UpToDate { current, latest } => {
            if json {
                println!(
                    "{{\"current\":{},\"latest\":{},\"status\":\"up_to_date\",\"update_available\":false,\"releases_url\":{}}}",
                    json_quote(&current.to_string()),
                    json_quote(&latest.to_string()),
                    json_quote(RELEASES_PAGE_URL)
                );
            } else {
                println!("unrattle {current} is up to date (latest stable: {latest}).");
            }
        }
        CheckOutcome::NoStableRelease => {
            if json {
                println!(
                    "{{\"current\":{},\"latest\":null,\"status\":\"no_stable_release\",\"update_available\":false,\"releases_url\":{}}}",
                    json_quote(&current.to_string()),
                    json_quote(RELEASES_PAGE_URL)
                );
            } else {
                println!(
                    "unrattle {current}: no newer stable release found (prereleases are ignored). Releases: {RELEASES_PAGE_URL}"
                );
            }
        }
    }
    Ok(true)
}

pub fn run_doctor_command(args: &[OsString]) -> Result<bool, Failure> {
    let mut offline = false;
    let mut json = false;
    for arg in args {
        match arg.to_str() {
            Some("--offline") => offline = true,
            Some("--json") => json = true,
            _ => {
                return Err(usage("doctor accepts optional --offline and --json flags"));
            }
        }
    }

    let current = current_version();
    let cfg_dir = config_dir();
    let cache = cache_dir();
    let cfg = cfg_dir.as_deref().map(load_config_from).unwrap_or_default();
    let rustc = probe_tool("rustc");
    let cargo = probe_tool("cargo");
    let curl = probe_tool("curl");
    let rustc_meets_min = rustc.semver.is_some_and(|v| v >= MIN_RUST_VERSION);
    let toolchain_ready = rustc.available && rustc_meets_min && cargo.available;

    let offline_mode = offline || is_offline_env();
    let (update_status, latest_ver, release_url, update_err) = if offline_mode {
        ("offline", None, None, None)
    } else {
        match fetch_latest_stable(MANUAL_CONNECT_TIMEOUT_SECS, MANUAL_MAX_TIME_SECS) {
            Ok(fetched) => {
                if let Some(c) = &cache {
                    let state = UpdateState {
                        last_checked_unix: now_unix(),
                        latest_version: fetched.as_ref().map(|r| r.version),
                        latest_url: fetched.as_ref().map(|r| r.url.clone()),
                    };
                    let _ = save_state_to(c, &state);
                }
                match evaluate_release(current, fetched) {
                    CheckOutcome::UpdateAvailable(info) => {
                        ("update_available", Some(info.version), Some(info.url), None)
                    }
                    CheckOutcome::UpToDate { latest, .. } => {
                        ("up_to_date", Some(latest), None, None)
                    }
                    CheckOutcome::NoStableRelease => ("no_stable_release", None, None, None),
                }
            }
            Err(Failure { message: msg, .. }) => ("error", None, None, Some(msg)),
        }
    };

    if json {
        let opt_str = |v: Option<&str>| v.map_or_else(|| "null".to_owned(), json_quote);
        let latest_s = latest_ver.map(|v| v.to_string());
        let upgrade_cmd = latest_ver
            .filter(|_| update_status == "update_available")
            .map(quick_upgrade_command);
        let cfg_path = cfg_dir
            .as_deref()
            .map(|d| config_file_path(d).display().to_string());
        let cache_path = cache
            .as_deref()
            .map(|d| state_file_path(d).display().to_string());
        let skip_s = cfg.skip_version.map(|v| v.to_string());
        println!(
            "{{\"version\":{},\"update\":{{\"status\":{},\"latest\":{},\"release_url\":{},\"upgrade_command\":{},\"error\":{}}},\"toolchain\":{{\"ready\":{},\"min_rust_version\":{},\"rustc\":{{\"available\":{},\"version\":{},\"meets_min\":{}}},\"cargo\":{{\"available\":{},\"version\":{}}},\"curl\":{{\"available\":{},\"version\":{}}}}},\"config\":{{\"config_file\":{},\"cache_file\":{},\"auto_update_check\":{},\"check_interval_secs\":{},\"skip_version\":{}}}}}",
            json_quote(&current.to_string()),
            json_quote(update_status),
            opt_str(latest_s.as_deref()),
            opt_str(release_url.as_deref()),
            opt_str(upgrade_cmd.as_deref()),
            opt_str(update_err.as_deref()),
            toolchain_ready,
            json_quote(&MIN_RUST_VERSION.to_string()),
            rustc.available,
            opt_str(rustc.version_line.as_deref()),
            rustc_meets_min,
            cargo.available,
            opt_str(cargo.version_line.as_deref()),
            curl.available,
            opt_str(curl.version_line.as_deref()),
            opt_str(cfg_path.as_deref()),
            opt_str(cache_path.as_deref()),
            cfg.auto_update_check,
            check_interval_secs(),
            opt_str(skip_s.as_deref()),
        );
        return Ok(toolchain_ready);
    }

    println!("UnRattle Doctor");
    println!("  unrattle:  {current}");
    match update_status {
        "up_to_date" => println!(
            "  updates:   OK (up to date; latest stable: {})",
            latest_ver.unwrap()
        ),
        "update_available" => {
            let latest = latest_ver.unwrap();
            let url = release_url.as_deref().unwrap_or(RELEASES_PAGE_URL);
            println!("  updates:   UPDATE AVAILABLE ({current} -> {latest}, {url})");
            println!("             Upgrade: {}", quick_upgrade_command(latest));
        }
        "offline" => println!("  updates:   skipped (offline mode)"),
        "no_stable_release" => println!("  updates:   no newer stable release found"),
        _ => println!(
            "  updates:   unavailable ({})",
            update_err.as_deref().unwrap_or("network error")
        ),
    }

    if rustc.available && rustc_meets_min {
        println!(
            "  rustc:     OK ({})",
            rustc.version_line.as_deref().unwrap_or("available")
        );
    } else if rustc.available {
        println!(
            "  rustc:     WARN ({}; Rust {MIN_RUST_VERSION}+ required for edition 2024 — run `rustup update stable`)",
            rustc.version_line.as_deref().unwrap_or("unknown")
        );
    } else {
        println!(
            "  rustc:     MISSING (install Rust {MIN_RUST_VERSION}+ via `curl https://sh.rustup.rs -sSf | sh`)"
        );
    }

    if cargo.available {
        println!(
            "  cargo:     OK ({})",
            cargo.version_line.as_deref().unwrap_or("available")
        );
    } else {
        println!(
            "  cargo:     MISSING (install Rust via `curl https://sh.rustup.rs -sSf | sh` or run `rustup default stable`)"
        );
    }

    if curl.available {
        println!(
            "  curl:      OK ({})",
            curl.version_line.as_deref().unwrap_or("available")
        );
    } else {
        println!(
            "  curl:      MISSING (local conversion still works offline; curl is needed for GitHub URL import and update checks)"
        );
    }

    let ttl_hours = check_interval_secs() / 3600;
    println!(
        "  auto-check: {} (TTL: {}h, config: {}, cache: {})",
        if cfg.auto_update_check {
            "enabled"
        } else {
            "disabled"
        },
        ttl_hours,
        cfg_dir
            .as_deref()
            .map(|d| config_file_path(d).display().to_string())
            .unwrap_or_else(|| "(unavailable)".to_owned()),
        cache
            .as_deref()
            .map(|d| state_file_path(d).display().to_string())
            .unwrap_or_else(|| "(unavailable)".to_owned()),
    );
    if toolchain_ready {
        println!(
            "Status: ready (local Rust/Cargo toolchain can build converted projects offline)."
        );
    } else {
        println!(
            "Status: Rust {MIN_RUST_VERSION}+ and Cargo are required to compile converted projects."
        );
    }
    Ok(toolchain_ready)
}

pub fn run_update_command(args: &[OsString]) -> Result<bool, Failure> {
    enum Action {
        Check,
        Status,
        Enable,
        Disable,
        Skip(SemVer),
        ClearSkip,
    }

    let mut action: Option<Action> = None;
    let mut offline = false;
    let mut json = false;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.to_str() {
            Some("--offline") => offline = true,
            Some("--json") => json = true,
            Some("--check") => {
                if action.replace(Action::Check).is_some() {
                    return Err(usage("update accepts only one action flag"));
                }
            }
            Some("--status") => {
                if action.replace(Action::Status).is_some() {
                    return Err(usage("update accepts only one action flag"));
                }
            }
            Some("--enable") => {
                if action.replace(Action::Enable).is_some() {
                    return Err(usage("update accepts only one action flag"));
                }
            }
            Some("--disable") => {
                if action.replace(Action::Disable).is_some() {
                    return Err(usage("update accepts only one action flag"));
                }
            }
            Some("--clear-skip") => {
                if action.replace(Action::ClearSkip).is_some() {
                    return Err(usage("update accepts only one action flag"));
                }
            }
            Some("--skip") => {
                let ver = iter
                    .next()
                    .ok_or_else(|| usage("--skip requires a version (MAJOR.MINOR.PATCH)"))?;
                let text = ver
                    .to_str()
                    .ok_or_else(|| usage("invalid UTF-8 version for --skip"))?;
                let parsed = SemVer::parse_stable(text).ok_or_else(|| {
                    usage(format!(
                        "invalid stable version '{text}' for --skip (expected MAJOR.MINOR.PATCH)"
                    ))
                })?;
                if action.replace(Action::Skip(parsed)).is_some() {
                    return Err(usage("update accepts only one action flag"));
                }
            }
            Some(s) if s.starts_with("--skip=") => {
                let text = &s[7..];
                let parsed = SemVer::parse_stable(text).ok_or_else(|| {
                    usage(format!(
                        "invalid stable version '{text}' for --skip (expected MAJOR.MINOR.PATCH)"
                    ))
                })?;
                if action.replace(Action::Skip(parsed)).is_some() {
                    return Err(usage("update accepts only one action flag"));
                }
            }
            _ => {
                return Err(usage(
                    "update accepts --check, --status, --enable, --disable, --skip <version>, --clear-skip, --offline, or --json",
                ));
            }
        }
    }

    let action = action.unwrap_or(Action::Check);
    let current = current_version();
    let dir = config_dir();
    let cache = cache_dir();

    match action {
        Action::Status => {
            let (cfg, state, cfg_display, cache_display) = match (&dir, &cache) {
                (Some(d), Some(c)) => (
                    load_config_from(d),
                    load_state_with_fallback(c, Some(d)),
                    config_file_path(d).display().to_string(),
                    state_file_path(c).display().to_string(),
                ),
                (Some(d), None) => (
                    load_config_from(d),
                    load_state_from(d),
                    config_file_path(d).display().to_string(),
                    state_file_path(d).display().to_string(),
                ),
                _ => (
                    UserConfig::default(),
                    UpdateState::default(),
                    "(unavailable)".to_owned(),
                    "(unavailable)".to_owned(),
                ),
            };
            if json {
                let skip = cfg
                    .skip_version
                    .map_or_else(|| "null".to_owned(), |v| json_quote(&v.to_string()));
                let latest = state
                    .latest_version
                    .map_or_else(|| "null".to_owned(), |v| json_quote(&v.to_string()));
                println!(
                    "{{\"current\":{},\"config_file\":{},\"cache_file\":{},\"auto_update_check\":{},\"suppressed_by_env\":{},\"check_interval_secs\":{},\"skip_version\":{},\"last_checked_unix\":{},\"cached_latest\":{}}}",
                    json_quote(&current.to_string()),
                    json_quote(&cfg_display),
                    json_quote(&cache_display),
                    cfg.auto_update_check,
                    auto_check_suppressed_by_env(),
                    check_interval_secs(),
                    skip,
                    state.last_checked_unix,
                    latest
                );
                return Ok(true);
            }
            println!("Current version:   unrattle {current}");
            println!("Config file:       {cfg_display}");
            println!("Cache file:        {cache_display}");
            println!(
                "Auto update check: {} (TTL: {}h)",
                if cfg.auto_update_check {
                    "enabled"
                } else {
                    "disabled"
                },
                check_interval_secs() / 3600
            );
            if auto_check_suppressed_by_env() {
                println!(
                    "Environment:       auto-check suppressed by env (CI / offline / opt-out)"
                );
            }
            println!(
                "Skipped version:   {}",
                cfg.skip_version
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "(none)".to_owned())
            );
            if state.last_checked_unix > 0 {
                println!("Last checked unix: {}", state.last_checked_unix);
            }
            if let Some(latest) = state.latest_version {
                println!("Cached latest:     {latest}");
            }
            Ok(true)
        }
        Action::Enable => {
            let dir = dir.ok_or_else(|| Failure("cannot determine config directory".into()))?;
            let mut cfg = load_config_from(&dir);
            cfg.auto_update_check = true;
            save_config_to(&dir, &cfg).map_err(|e| Failure(format!("cannot write config: {e}")))?;
            println!(
                "Automatic update reminders enabled in {}.",
                config_file_path(&dir).display()
            );
            Ok(true)
        }
        Action::Disable => {
            let dir = dir.ok_or_else(|| Failure("cannot determine config directory".into()))?;
            let mut cfg = load_config_from(&dir);
            cfg.auto_update_check = false;
            save_config_to(&dir, &cfg).map_err(|e| Failure(format!("cannot write config: {e}")))?;
            println!(
                "Automatic update reminders disabled in {}.",
                config_file_path(&dir).display()
            );
            Ok(true)
        }
        Action::Skip(ver) => {
            let dir = dir.ok_or_else(|| Failure("cannot determine config directory".into()))?;
            let mut cfg = load_config_from(&dir);
            cfg.skip_version = Some(ver);
            save_config_to(&dir, &cfg).map_err(|e| Failure(format!("cannot write config: {e}")))?;
            println!(
                "Update reminders for v{ver} skipped in {}.",
                config_file_path(&dir).display()
            );
            Ok(true)
        }
        Action::ClearSkip => {
            let dir = dir.ok_or_else(|| Failure("cannot determine config directory".into()))?;
            let mut cfg = load_config_from(&dir);
            cfg.skip_version = None;
            save_config_to(&dir, &cfg).map_err(|e| Failure(format!("cannot write config: {e}")))?;
            println!(
                "Cleared skipped version in {}.",
                config_file_path(&dir).display()
            );
            Ok(true)
        }
        Action::Check => run_check_action(offline, json),
    }
}

fn print_upgrade_instructions(current: SemVer, info: &ReleaseInfo, dir: Option<&Path>) {
    let tag = format!("v{}", info.version);
    println!("Current version: unrattle {current}");
    println!("Latest stable:   unrattle {}", info.version);
    println!("Release notes:   {}", info.url);
    println!();
    println!("Upgrade (SHA-256 verified, manual confirmation — never silently installed):");
    #[cfg(windows)]
    {
        println!("  # Windows x86_64 (PowerShell, after downloading the .zip and .zip.sha256):");
        println!("  $archive = 'unrattle-{tag}-x86_64-pc-windows-msvc.zip'");
        println!(
            "  $digest = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()"
        );
        println!("  $expected = (Get-Content -LiteralPath \"$archive.sha256\" -Raw).TrimEnd()");
        println!(
            "  if ($expected -cne \"$digest  $archive\") {{ throw 'SHA-256 verification failed' }}"
        );
        println!(
            "  Expand-Archive -LiteralPath $archive -DestinationPath (Join-Path $env:LOCALAPPDATA 'Programs\\UnRattle') -Force"
        );
    }
    #[cfg(not(windows))]
    {
        println!("  # macOS (Apple Silicon) / Linux (x86_64):");
        println!(
            "  curl -fsSL https://raw.githubusercontent.com/wnzai/unrattle/{tag}/scripts/install.sh | sh -s -- {tag}"
        );
    }
    println!("  # Or build from source (Rust 1.88+):");
    println!(
        "  git clone --branch {tag} --depth 1 https://github.com/wnzai/unrattle.git && cd unrattle && cargo install --locked --offline --path ."
    );
    if let Some(d) = dir {
        println!();
        println!(
            "User configuration in {} is preserved across upgrades.",
            config_file_path(d).display()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(tag: &str) -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = env::temp_dir().join(format!(
                "unrattle-update-{tag}-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[cfg(unix)]
    #[test]
    fn saving_through_symlinks_updates_the_target_and_keeps_the_link() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let dir = TestDir::new("symlink");
        let store = dir.0.join("dotfiles");
        fs::create_dir(&store).unwrap();

        let real_cfg = store.join("real.toml");
        fs::write(&real_cfg, "# mine\nauto_update_check = false\n").unwrap();
        fs::set_permissions(&real_cfg, fs::Permissions::from_mode(0o600)).unwrap();
        symlink(&real_cfg, config_file_path(&dir.0)).unwrap();
        save_config_to(
            &dir.0,
            &UserConfig {
                auto_update_check: true,
                skip_version: None,
            },
        )
        .unwrap();
        let link_meta = fs::symlink_metadata(config_file_path(&dir.0)).unwrap();
        assert!(link_meta.file_type().is_symlink());
        let text = fs::read_to_string(&real_cfg).unwrap();
        assert!(text.contains("# mine") && text.contains("auto_update_check = true"));
        assert_eq!(
            fs::metadata(&real_cfg).unwrap().permissions().mode() & 0o777,
            0o600
        );

        // Relative link targets resolve against the link's directory.
        fs::write(store.join("real-state.toml"), "last_checked_unix = 1\n").unwrap();
        symlink("dotfiles/real-state.toml", state_file_path(&dir.0)).unwrap();
        let state = UpdateState {
            last_checked_unix: 42,
            latest_version: SemVer::parse_stable("9.8.7"),
            latest_url: None,
        };
        save_state_to(&dir.0, &state).unwrap();
        assert!(
            fs::symlink_metadata(state_file_path(&dir.0))
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(load_state_from(&dir.0), state);
        assert!(
            fs::read_to_string(store.join("real-state.toml"))
                .unwrap()
                .contains("last_checked_unix = 42")
        );
        // No temp files are left beside either the link or the target.
        for d in [&dir.0, &store] {
            assert!(
                fs::read_dir(d)
                    .unwrap()
                    .flatten()
                    .all(|e| !e.file_name().to_string_lossy().contains(".tmp-")),
                "{}",
                d.display()
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn dangling_looping_and_fifo_symlinks_are_refused_without_replacing_them() {
        use std::os::unix::fs::{FileTypeExt, symlink};
        let dir = TestDir::new("badlink");
        let fifo = dir.0.join("pipe");
        assert!(
            Command::new("mkfifo")
                .arg(&fifo)
                .status()
                .unwrap()
                .success()
        );
        let cases: [(&str, PathBuf); 4] = [
            ("dangling", dir.0.join("missing.toml")),
            ("loop", dir.0.join("loop-b")),
            ("fifo", fifo.clone()),
            ("directory", dir.0.clone()),
        ];
        symlink(dir.0.join("loop-a"), dir.0.join("loop-b")).unwrap();
        symlink(dir.0.join("loop-b"), dir.0.join("loop-a")).unwrap();
        for (name, target) in cases {
            let sub = dir.0.join(name);
            fs::create_dir(&sub).unwrap();
            symlink(&target, config_file_path(&sub)).unwrap();
            symlink(&target, state_file_path(&sub)).unwrap();
            assert!(
                save_config_to(&sub, &UserConfig::default()).is_err(),
                "{name}"
            );
            assert!(
                save_state_to(&sub, &UpdateState::default()).is_err(),
                "{name}"
            );
            for path in [config_file_path(&sub), state_file_path(&sub)] {
                let meta = fs::symlink_metadata(&path).unwrap();
                assert!(meta.file_type().is_symlink(), "{name}: link replaced");
                assert_eq!(fs::read_link(&path).unwrap(), target, "{name}");
            }
        }
        // A FIFO in place of the file itself is refused, not opened.
        let direct = dir.0.join("direct");
        fs::create_dir(&direct).unwrap();
        assert!(
            Command::new("mkfifo")
                .arg(config_file_path(&direct))
                .status()
                .unwrap()
                .success()
        );
        assert!(save_config_to(&direct, &UserConfig::default()).is_err());
        assert!(
            fs::symlink_metadata(config_file_path(&direct))
                .unwrap()
                .file_type()
                .is_fifo()
        );
    }

    #[test]
    fn semver_accepts_only_strict_stable_versions() {
        assert_eq!(
            SemVer::parse_stable("v0.6.4"),
            Some(SemVer {
                major: 0,
                minor: 6,
                patch: 4
            })
        );
        assert_eq!(
            SemVer::parse_stable("1.2.3"),
            Some(SemVer {
                major: 1,
                minor: 2,
                patch: 3
            })
        );
        assert!(SemVer::parse_stable("v0.7.0-rc.1").is_none());
        assert!(SemVer::parse_stable("0.7.0-beta.2").is_none());
        assert!(SemVer::parse_stable("0.7.0+build1").is_none());
        assert!(SemVer::parse_stable("v01.2.3").is_none());
        assert!(SemVer::parse_stable("0.6").is_none());
        assert!(SemVer::parse_stable("nightly").is_none());
    }

    #[test]
    fn parse_release_json_filters_prereleases_and_drafts() {
        let stable = br#"{"tag_name":"v0.6.4","prerelease":false,"draft":false,"html_url":"https://github.com/wnzai/unrattle/releases/tag/v0.6.4"}"#;
        let info = parse_stable_release_json(stable).unwrap().unwrap();
        assert_eq!(info.version.to_string(), "0.6.4");
        assert_eq!(
            info.url,
            "https://github.com/wnzai/unrattle/releases/tag/v0.6.4"
        );

        let pre = br#"{"tag_name":"v0.7.0","prerelease":true,"draft":false}"#;
        assert_eq!(parse_stable_release_json(pre).unwrap(), None);

        let draft = br#"{"tag_name":"v0.7.0","prerelease":false,"draft":true}"#;
        assert_eq!(parse_stable_release_json(draft).unwrap(), None);

        let rc_tag = br#"{"tag_name":"v0.7.0-rc.1","prerelease":false,"draft":false}"#;
        assert_eq!(parse_stable_release_json(rc_tag).unwrap(), None);

        // Untrusted html_url falls back to canonical GitHub release URL.
        let bad_url = br#"{"tag_name":"v0.6.5","prerelease":false,"draft":false,"html_url":"https://evil.example/payload"}"#;
        let sanitized = parse_stable_release_json(bad_url).unwrap().unwrap();
        assert_eq!(
            sanitized.url,
            "https://github.com/wnzai/unrattle/releases/tag/v0.6.5"
        );
    }

    #[test]
    fn evaluate_release_handles_older_same_and_newer() {
        let cur = SemVer::parse_stable("0.6.3").unwrap();
        let newer = ReleaseInfo {
            version: SemVer::parse_stable("0.6.4").unwrap(),
            url: "https://github.com/wnzai/unrattle/releases/tag/v0.6.4".into(),
        };
        assert_eq!(
            evaluate_release(cur, Some(newer.clone())),
            CheckOutcome::UpdateAvailable(newer)
        );
        let same = ReleaseInfo {
            version: cur,
            url: "https://github.com/wnzai/unrattle/releases/tag/v0.6.3".into(),
        };
        assert_eq!(
            evaluate_release(cur, Some(same)),
            CheckOutcome::UpToDate {
                current: cur,
                latest: cur
            }
        );
        let older = ReleaseInfo {
            version: SemVer::parse_stable("0.6.2").unwrap(),
            url: "https://github.com/wnzai/unrattle/releases/tag/v0.6.2".into(),
        };
        assert_eq!(
            evaluate_release(cur, Some(older)),
            CheckOutcome::UpToDate {
                current: cur,
                latest: SemVer::parse_stable("0.6.2").unwrap()
            }
        );
        assert_eq!(evaluate_release(cur, None), CheckOutcome::NoStableRelease);
    }

    #[test]
    fn config_preserves_custom_keys_and_comments_across_saves() {
        let existing = "# custom header\ncustom_setting = \"keep-me\"\nauto_update_check = true\n";
        let cfg = UserConfig {
            auto_update_check: false,
            skip_version: SemVer::parse_stable("0.6.4"),
        };
        let rendered = render_config_preserving(existing, &cfg);
        assert!(rendered.contains("# custom header"));
        assert!(rendered.contains("custom_setting = \"keep-me\""));
        assert!(rendered.contains("auto_update_check = false"));
        assert!(rendered.contains("skip_version = \"0.6.4\""));
        let reparsed = parse_config_text(&rendered);
        assert_eq!(reparsed, cfg);
    }

    #[test]
    fn parse_first_semver_extracts_toolchain_versions() {
        assert_eq!(
            parse_first_semver("rustc 1.88.0 (6b00bc388 2025-06-23)"),
            Some(SemVer {
                major: 1,
                minor: 88,
                patch: 0
            })
        );
        assert_eq!(
            parse_first_semver("rustc 1.90.0-nightly (abc1234 2025-08-01)"),
            Some(SemVer {
                major: 1,
                minor: 90,
                patch: 0
            })
        );
        assert_eq!(
            parse_first_semver("cargo 1.100.1 (3acc79c0c 2026-11-05)"),
            Some(SemVer {
                major: 1,
                minor: 100,
                patch: 1
            })
        );
        assert_eq!(parse_first_semver("no version here"), None);
    }

    #[test]
    fn maybe_notify_handles_new_cache_hit_same_404_timeout_and_suppression() {
        use std::io::Read;
        use std::net::TcpListener;
        use std::sync::{
            Arc, Mutex,
            atomic::{AtomicUsize, Ordering},
        };
        use std::time::Duration;

        // Serialize env mutations within this test function.
        static ENV_LOCK: Mutex<()> = Mutex::new(());
        let _guard = ENV_LOCK.lock().unwrap();

        struct EnvReset(Vec<(&'static str, Option<OsString>)>);
        impl EnvReset {
            fn clear(keys: &[&'static str]) -> Self {
                let mut saved = Vec::new();
                for &k in keys {
                    saved.push((k, env::var_os(k)));
                    // SAFETY: guarded by ENV_LOCK in single test.
                    unsafe { env::remove_var(k) };
                }
                Self(saved)
            }
            fn set(&self, k: &str, v: &str) {
                // SAFETY: guarded by ENV_LOCK in single test.
                unsafe { env::set_var(k, v) };
            }
        }
        impl Drop for EnvReset {
            fn drop(&mut self) {
                for (k, v) in &self.0 {
                    // SAFETY: guarded by ENV_LOCK in single test.
                    unsafe {
                        match v {
                            Some(val) => env::set_var(k, val),
                            None => env::remove_var(k),
                        }
                    }
                }
            }
        }

        fn spawn_counting_server(
            status_line: &'static str,
            body: String,
            delay: Duration,
        ) -> (String, Arc<AtomicUsize>) {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let hits = Arc::new(AtomicUsize::new(0));
            let hits_bg = Arc::clone(&hits);
            std::thread::spawn(move || {
                for mut stream in listener.incoming().take(2).flatten() {
                    hits_bg.fetch_add(1, Ordering::SeqCst);
                    let mut buf = [0u8; 1024];
                    let _ = stream.read(&mut buf);
                    if !delay.is_zero() {
                        std::thread::sleep(delay);
                    }
                    let resp = format!(
                        "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(resp.as_bytes());
                    let _ = stream.flush();
                }
            });
            (format!("http://127.0.0.1:{port}/releases/latest"), hits)
        }

        let _env = EnvReset::clear(&[
            "CI",
            "NO_UPDATE_NOTIFIER",
            "UNRATTLE_NO_UPDATE_CHECK",
            "UNRATTLE_OFFLINE",
            "UNRATTLE_UPDATE_API_URL",
            "UNRATTLE_UPDATE_INTERVAL_SECS",
        ]);
        let base = env::temp_dir().join(format!("unrattle-update-unit-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let cfg_dir = base.join("cfg");
        let cache = base.join("cache");
        fs::create_dir_all(&cfg_dir).unwrap();
        fs::create_dir_all(&cache).unwrap();

        // 1. Newer release -> prints single actionable line, caches state, second call hits cache (no HTTP).
        let (url_new, hits_new) = spawn_counting_server(
            "200 OK",
            r#"{"tag_name":"v9.9.9","prerelease":false,"draft":false,"html_url":"https://github.com/wnzai/unrattle/releases/tag/v9.9.9"}"#.into(),
            Duration::ZERO,
        );
        _env.set("UNRATTLE_UPDATE_API_URL", &url_new);
        let mut buf1 = Vec::new();
        maybe_notify_with(true, false, &cfg_dir, &cache, &mut buf1);
        let msg1 = String::from_utf8(buf1).unwrap();
        assert_eq!(msg1.lines().count(), 1, "{msg1}");
        assert!(
            msg1.contains(&format!("{} -> 9.9.9", current_version()))
                && msg1.contains("https://github.com/wnzai/unrattle/releases/tag/v9.9.9"),
            "{msg1}"
        );
        assert_eq!(hits_new.load(Ordering::SeqCst), 1);

        // Cache hit: zero additional HTTP requests, still emits cached notice.
        let mut buf2 = Vec::new();
        maybe_notify_with(true, false, &cfg_dir, &cache, &mut buf2);
        let msg2 = String::from_utf8(buf2).unwrap();
        assert_eq!(msg2, msg1);
        assert_eq!(hits_new.load(Ordering::SeqCst), 1);

        // Suppressed (--json/--offline/--quiet) & non-TTY stay completely silent.
        let mut buf_sup = Vec::new();
        maybe_notify_with(true, true, &cfg_dir, &cache, &mut buf_sup);
        assert!(buf_sup.is_empty());
        let mut buf_pipe = Vec::new();
        maybe_notify_with(false, false, &cfg_dir, &cache, &mut buf_pipe);
        assert!(buf_pipe.is_empty());

        // 2. Same version -> silent.
        let cache_same = base.join("cache_same");
        let (url_same, _) = spawn_counting_server(
            "200 OK",
            format!(
                r#"{{"tag_name":"v{}","prerelease":false,"draft":false}}"#,
                current_version()
            ),
            Duration::ZERO,
        );
        _env.set("UNRATTLE_UPDATE_API_URL", &url_same);
        let mut buf_same = Vec::new();
        maybe_notify_with(true, false, &cfg_dir, &cache_same, &mut buf_same);
        assert!(buf_same.is_empty());

        // 3. 404 -> silent graceful degradation.
        let cache_404 = base.join("cache_404");
        let (url_404, _) = spawn_counting_server(
            "404 Not Found",
            r#"{"message":"Not Found"}"#.into(),
            Duration::ZERO,
        );
        _env.set("UNRATTLE_UPDATE_API_URL", &url_404);
        let mut buf_404 = Vec::new();
        maybe_notify_with(true, false, &cfg_dir, &cache_404, &mut buf_404);
        assert!(buf_404.is_empty());

        // 4. Timeout (> AUTO_MAX_TIME_SECS) -> silent and bounded.
        let cache_slow = base.join("cache_slow");
        let (url_slow, _) = spawn_counting_server(
            "200 OK",
            r#"{"tag_name":"v9.9.9","prerelease":false,"draft":false}"#.into(),
            Duration::from_secs(4),
        );
        _env.set("UNRATTLE_UPDATE_API_URL", &url_slow);
        let started = std::time::Instant::now();
        let mut buf_slow = Vec::new();
        maybe_notify_with(true, false, &cfg_dir, &cache_slow, &mut buf_slow);
        assert!(buf_slow.is_empty());
        assert!(started.elapsed() < Duration::from_secs(4));

        // 5. Env suppression (UNRATTLE_NO_UPDATE_CHECK=1 / CI=true) prevents HTTP & output.
        let cache_env = base.join("cache_env");
        let (url_unused, hits_unused) = spawn_counting_server(
            "200 OK",
            r#"{"tag_name":"v9.9.9","prerelease":false,"draft":false}"#.into(),
            Duration::ZERO,
        );
        _env.set("UNRATTLE_UPDATE_API_URL", &url_unused);
        _env.set("UNRATTLE_NO_UPDATE_CHECK", "1");
        let mut buf_env = Vec::new();
        maybe_notify_with(true, false, &cfg_dir, &cache_env, &mut buf_env);
        assert!(buf_env.is_empty());
        assert_eq!(hits_unused.load(Ordering::SeqCst), 0);

        let _ = fs::remove_dir_all(&base);
    }
}
