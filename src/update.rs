//! Non-intrusive stable release update checker and user config store.
//!
//! Privacy & offline guarantees:
//! - Only contacts `https://api.github.com/repos/wnzai/unrattle/releases/latest` (read-only GET).
//! - Uploads zero user data, source code, filenames, machine IDs, or version telemetry.
//! - Automatic reminders run only on interactive TTY sessions, at most once per 24 hours,
//!   with a short timeout, never in pipes/CI/scripts, never on `--version`/`--help`,
//!   and never fail or block offline usage.
//! - Never performs silent installation; only prints verified upgrade instructions.

use crate::github;
use crate::{Failure, usage};
use std::env;
use std::ffi::OsString;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_RELEASE_API_URL: &str =
    "https://api.github.com/repos/wnzai/unrattle/releases/latest";
pub const RELEASES_PAGE_URL: &str = "https://github.com/wnzai/unrattle/releases";
pub const DEFAULT_CHECK_INTERVAL_SECS: u64 = 24 * 60 * 60;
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
    let Ok(text) = fs::read_to_string(config_file_path(dir)) else {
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
    let existing = fs::read_to_string(&path).unwrap_or_default();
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
    let Ok(text) = fs::read_to_string(state_file_path(dir)) else {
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

fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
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

/// Performs a bounded, rate-limited, non-intrusive update reminder on interactive TTY sessions.
/// Never prints to stdout, never blocks offline work, never fails the command, never silently installs.
pub fn maybe_notify_interactive() {
    if !io::stdout().is_terminal() || !io::stderr().is_terminal() {
        return;
    }
    if auto_check_suppressed_by_env() {
        return;
    }
    let Some(dir) = config_dir() else {
        return;
    };
    let cfg = load_config_from(&dir);
    if !cfg.auto_update_check {
        return;
    }
    let current = current_version();
    let mut state = load_state_from(&dir);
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
        // Best-effort save: never fail or warn on read-only/unwritable config directories.
        let _ = save_state_to(&dir, &state);
    }

    if let Some(latest) = state.latest_version
        && latest > current
        && cfg.skip_version != Some(latest)
    {
        let url = state
            .latest_url
            .unwrap_or_else(|| format!("{RELEASES_PAGE_URL}/tag/v{latest}"));
        let mut err = io::stderr().lock();
        let _ = writeln!(
            err,
            "Update available: unrattle {current} -> {latest} ({url})"
        );
        let _ = writeln!(
            err,
            "Run `unrattle update` for verified upgrade steps, or `unrattle update --skip {latest}` / `--disable`."
        );
    }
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

    let action = match args {
        [] => Action::Check,
        [flag] if flag == "--check" => Action::Check,
        [flag] if flag == "--status" => Action::Status,
        [flag] if flag == "--enable" => Action::Enable,
        [flag] if flag == "--disable" => Action::Disable,
        [flag] if flag == "--clear-skip" => Action::ClearSkip,
        [flag, ver] if flag == "--skip" => {
            let text = ver
                .to_str()
                .ok_or_else(|| usage("invalid UTF-8 version for --skip"))?;
            let parsed = SemVer::parse_stable(text).ok_or_else(|| {
                usage(format!(
                    "invalid stable version '{text}' for --skip (expected MAJOR.MINOR.PATCH)"
                ))
            })?;
            Action::Skip(parsed)
        }
        [arg] if arg.to_str().is_some_and(|s| s.starts_with("--skip=")) => {
            let text = &arg.to_str().unwrap()[7..];
            let parsed = SemVer::parse_stable(text).ok_or_else(|| {
                usage(format!(
                    "invalid stable version '{text}' for --skip (expected MAJOR.MINOR.PATCH)"
                ))
            })?;
            Action::Skip(parsed)
        }
        _ => {
            return Err(usage(
                "update accepts --check, --status, --enable, --disable, --skip <version>, or --clear-skip",
            ));
        }
    };

    let current = current_version();
    let dir = config_dir();

    match action {
        Action::Status => {
            let (cfg, state, cfg_display) = match &dir {
                Some(d) => (
                    load_config_from(d),
                    load_state_from(d),
                    config_file_path(d).display().to_string(),
                ),
                None => (
                    UserConfig::default(),
                    UpdateState::default(),
                    "(unavailable)".to_owned(),
                ),
            };
            println!("Current version:   unrattle {current}");
            println!("Config file:       {cfg_display}");
            println!(
                "Auto update check: {}",
                if cfg.auto_update_check {
                    "enabled"
                } else {
                    "disabled"
                }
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
        Action::Check => {
            if is_offline_env() {
                eprintln!(
                    "Offline mode (UNRATTLE_OFFLINE is set): skipped network update check. Check {RELEASES_PAGE_URL} when online."
                );
                return Ok(false);
            }
            let fetched =
                match fetch_latest_stable(MANUAL_CONNECT_TIMEOUT_SECS, MANUAL_MAX_TIME_SECS) {
                    Ok(info) => info,
                    Err(Failure(msg)) => {
                        eprintln!("Could not check for updates: {msg}");
                        eprintln!("Releases page: {RELEASES_PAGE_URL}");
                        return Ok(false);
                    }
                };
            if let Some(d) = &dir {
                let state = UpdateState {
                    last_checked_unix: now_unix(),
                    latest_version: fetched.as_ref().map(|r| r.version),
                    latest_url: fetched.as_ref().map(|r| r.url.clone()),
                };
                let _ = save_state_to(d, &state);
            }
            match evaluate_release(current, fetched) {
                CheckOutcome::UpdateAvailable(info) => {
                    print_upgrade_instructions(current, &info, dir.as_deref());
                }
                CheckOutcome::UpToDate { current, latest } => {
                    println!("unrattle {current} is up to date (latest stable: {latest}).");
                }
                CheckOutcome::NoStableRelease => {
                    println!(
                        "unrattle {current}: no newer stable release found (prereleases are ignored). Releases: {RELEASES_PAGE_URL}"
                    );
                }
            }
            Ok(true)
        }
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
}
