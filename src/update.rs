//! Built-in update checker and installer.
//!
//! Checks the latest GitHub release against `CARGO_PKG_VERSION`, offers the
//! update in a dialog, downloads the release `rustbench.exe` in a background
//! thread (through the system `curl.exe` shipped with Windows 10/11), verifies
//! its size and SHA-256 digest when GitHub provides one, swaps it beside the
//! running executable and lets the user restart into the new version.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};

/// Version compiled into this binary.
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Human-readable releases page, used when no release metadata is loaded.
pub const RELEASES_PAGE_URL: &str = "https://github.com/Igor590/rustbench/releases/latest";
/// GitHub REST endpoint returning the latest published release.
pub const RELEASES_API_URL: &str = "https://api.github.com/repos/Igor590/rustbench/releases/latest";
/// Largest release JSON response accepted.
const MAX_JSON_BYTES: usize = 2 * 1024 * 1024;
/// Largest installer download accepted.
const MAX_DOWNLOAD_BYTES: u64 = 200 * 1024 * 1024;

// ---------------------------------------------------------------------------
// Versions
// ---------------------------------------------------------------------------

/// Parsed `major.minor.patch` version with an optional pre-release suffix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: Option<String>,
}

/// Parses versions like `0.4.0`, `v0.4.0`, `0.4.0-beta.1` or `0.4.0+build`.
/// Missing minor/patch components default to zero.
pub fn parse_version(input: &str) -> Option<Version> {
    let s = input.trim();
    let s = s.strip_prefix('v').or_else(|| s.strip_prefix('V')).unwrap_or(s);
    let s = s.split('+').next().unwrap_or(s);
    let (core, pre) = match s.split_once('-') {
        Some((core, pre)) => (core, Some(pre.to_string())),
        None => (s, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.trim().parse::<u64>().ok()?;
    let minor = match parts.next() {
        Some(v) => v.trim().parse::<u64>().ok()?,
        None => 0,
    };
    let patch = match parts.next() {
        Some(v) => v.trim().parse::<u64>().ok()?,
        None => 0,
    };
    if parts.next().is_some() {
        return None;
    }
    Some(Version { major, minor, patch, pre: pre.filter(|p| !p.is_empty()) })
}

fn cmp_prerelease(a: &str, b: &str) -> Ordering {
    let mut ai = a.split('.');
    let mut bi = b.split('.');
    loop {
        match (ai.next(), bi.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                let ord = match (x.parse::<u64>(), y.parse::<u64>()) {
                    (Ok(nx), Ok(ny)) => nx.cmp(&ny),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => x.cmp(y),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

/// Semantic-version precedence (a release outranks its pre-releases).
pub fn compare_versions(a: &Version, b: &Version) -> Ordering {
    (a.major, a.minor, a.patch)
        .cmp(&(b.major, b.minor, b.patch))
        .then_with(|| match (&a.pre, &b.pre) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(x), Some(y)) => cmp_prerelease(x, y),
        })
}

/// True when `candidate` is strictly newer than `current`.
pub fn is_newer(current: &str, candidate: &str) -> bool {
    match (parse_version(current), parse_version(candidate)) {
        (Some(c), Some(n)) => compare_versions(&n, &c) == Ordering::Greater,
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Release metadata
// ---------------------------------------------------------------------------

/// One downloadable file attached to a GitHub release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateAsset {
    pub name: String,
    pub url: String,
    pub size: u64,
    pub sha256: Option<String>,
}

/// Parsed GitHub release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    /// Version without the leading `v` (for example `0.4.0`).
    pub version: String,
    pub tag: String,
    pub name: String,
    pub html_url: String,
    pub body: String,
    pub published_at: String,
    pub exe: Option<UpdateAsset>,
    pub zip: Option<UpdateAsset>,
}

fn parse_asset(a: &serde_json::Value) -> Option<UpdateAsset> {
    let name = a.get("name").and_then(|n| n.as_str())?.trim();
    let url = a.get("browser_download_url").and_then(|u| u.as_str())?.trim();
    if name.is_empty() || url.is_empty() {
        return None;
    }
    let size = a.get("size").and_then(|s| s.as_u64()).unwrap_or(0);
    let sha256 = a
        .get("digest")
        .and_then(|d| d.as_str())
        .and_then(|d| d.strip_prefix("sha256:"))
        .map(|h| h.trim().to_ascii_lowercase())
        .filter(|h| h.len() == 64 && h.bytes().all(|c| c.is_ascii_hexdigit()));
    Some(UpdateAsset { name: name.to_string(), url: url.to_string(), size, sha256 })
}

/// Parses the JSON returned by `GET /repos/Igor590/rustbench/releases/latest`.
pub fn parse_release(json: &str) -> Result<ReleaseInfo, String> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("invalid GitHub response: {e}"))?;
    if value.get("tag_name").is_none() {
        if let Some(msg) = value.get("message").and_then(|m| m.as_str()) {
            return Err(format!("GitHub API error: {msg}"));
        }
        return Err("GitHub response has no tag_name".into());
    }
    let tag = value
        .get("tag_name")
        .and_then(|t| t.as_str())
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| "GitHub release has an empty tag_name".to_string())?
        .to_string();
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    if parse_version(&version).is_none() {
        return Err(format!("release tag '{tag}' is not a version"));
    }
    let name = value.get("name").and_then(|n| n.as_str()).unwrap_or(&tag).trim().to_string();
    let html_url = value
        .get("html_url")
        .and_then(|u| u.as_str())
        .filter(|u| !u.is_empty())
        .unwrap_or(RELEASES_PAGE_URL)
        .to_string();
    let body = value.get("body").and_then(|b| b.as_str()).unwrap_or("").to_string();
    let published_at = value.get("published_at").and_then(|p| p.as_str()).unwrap_or("").to_string();
    let mut exe: Option<UpdateAsset> = None;
    let mut zip: Option<UpdateAsset> = None;
    if let Some(assets) = value.get("assets").and_then(|a| a.as_array()) {
        for raw in assets {
            let Some(asset) = parse_asset(raw) else { continue };
            let lower = asset.name.to_ascii_lowercase();
            if lower == "rustbench.exe" {
                exe = Some(asset);
                continue;
            }
            if lower.ends_with(".exe") {
                if exe.is_none() {
                    exe = Some(asset);
                }
                continue;
            }
            if zip.is_none() && lower.ends_with(".zip") {
                zip = Some(asset);
            }
        }
    }
    Ok(ReleaseInfo { version, tag, name, html_url, body, published_at, exe, zip })
}

// ---------------------------------------------------------------------------
// Network transport (system curl.exe, no async runtime needed)
// ---------------------------------------------------------------------------

/// True when a test override is active, allowing local/mock URLs.
fn test_urls_allowed() -> bool {
    std::env::var_os("RUSTBENCH_UPDATE_API_URL").is_some() || std::env::var_os("RUSTBENCH_UPDATE_ALLOW_HTTP").is_some()
}

fn url_allowed(url: &str) -> bool {
    if url.starts_with("https://") {
        return true;
    }
    test_urls_allowed()
        && (url.starts_with("http://127.0.0.1")
            || url.starts_with("http://localhost")
            || url.starts_with("http://[::1]")
            || url.starts_with("file://"))
}

/// Endpoint used for update checks; `RUSTBENCH_UPDATE_API_URL` overrides it for
/// testing against a mock release.
pub fn releases_api_url() -> String {
    std::env::var("RUSTBENCH_UPDATE_API_URL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| RELEASES_API_URL.to_string())
}

fn curl_command() -> Command {
    let program = if cfg!(windows) { "curl.exe" } else { "curl" };
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: never flash a console window when spawning curl.
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

fn curl_error(stderr: &[u8], status: Option<i32>) -> String {
    let text = String::from_utf8_lossy(stderr);
    let msg = text.trim();
    if msg.is_empty() {
        format!("network request failed (curl exit {})", status.unwrap_or(-1))
    } else {
        format!("network request failed: {msg}")
    }
}

/// Fetches a small HTTP(S) resource and returns its body (bounded to
/// `max_bytes`).
pub fn http_get(url: &str, timeout_secs: u64, max_bytes: usize) -> Result<Vec<u8>, String> {
    if !url_allowed(url) {
        return Err("refusing to fetch a non-HTTPS URL".into());
    }
    let mut cmd = curl_command();
    cmd.arg("-fsSL")
        .arg("--connect-timeout")
        .arg("6")
        .arg("--max-time")
        .arg(timeout_secs.to_string())
        .arg("-H")
        .arg("Accept: application/vnd.github+json")
        .arg("-H")
        .arg("X-GitHub-Api-Version: 2022-11-28")
        .arg("-H")
        .arg(format!("User-Agent: rustbench/{CURRENT_VERSION}"))
        .arg(url);
    let out = cmd.output().map_err(|e| format!("could not run curl.exe: {e}"))?;
    if !out.status.success() {
        return Err(curl_error(&out.stderr, out.status.code()));
    }
    if out.stdout.len() > max_bytes {
        return Err("response is too large".into());
    }
    Ok(out.stdout)
}

/// Downloads `url` to `dest`, returning the number of bytes written.
pub fn http_download(url: &str, dest: &Path, timeout_secs: u64, max_bytes: u64) -> Result<u64, String> {
    if !url_allowed(url) {
        return Err("refusing to download from a non-HTTPS URL".into());
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("could not create {}: {e}", parent.display()))?;
    }
    let _ = std::fs::remove_file(dest);
    let mut cmd = curl_command();
    cmd.arg("-fsSL")
        .arg("--connect-timeout")
        .arg("8")
        .arg("--max-time")
        .arg(timeout_secs.to_string())
        .arg("--retry")
        .arg("2")
        .arg("--max-filesize")
        .arg(max_bytes.to_string())
        .arg("-o")
        .arg(dest)
        .arg(url);
    let out = cmd.output().map_err(|e| format!("could not run curl.exe: {e}"))?;
    if !out.status.success() {
        let _ = std::fs::remove_file(dest);
        return Err(curl_error(&out.stderr, out.status.code()));
    }
    match std::fs::metadata(dest) {
        Ok(meta) => Ok(meta.len()),
        Err(e) => Err(format!("download produced no file: {e}")),
    }
}

/// Fetches and parses the latest release from GitHub.
pub fn fetch_latest_release() -> Result<ReleaseInfo, String> {
    let bytes = http_get(&releases_api_url(), 12, MAX_JSON_BYTES)?;
    let text = String::from_utf8(bytes).map_err(|_| "GitHub response is not valid UTF-8".to_string())?;
    parse_release(&text)
}

// ---------------------------------------------------------------------------
// Hashing, verification and installation
// ---------------------------------------------------------------------------

/// Lowercase hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// Lowercase hex SHA-256 of a file.
pub fn sha256_file(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    Ok(sha256_hex(&bytes))
}

/// Validates a downloaded installer against the release asset metadata.
pub fn verify_download(path: &Path, asset: &UpdateAsset) -> Result<u64, String> {
    let len = std::fs::metadata(path).map_err(|e| format!("download is missing: {e}"))?.len();
    if len == 0 {
        return Err("downloaded file is empty".into());
    }
    if asset.size > 0 && len != asset.size {
        return Err(format!("size mismatch: expected {} bytes, got {len}", asset.size));
    }
    if let Some(expected) = &asset.sha256 {
        let actual = sha256_file(path)?;
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(format!("SHA-256 mismatch: expected {expected}, got {actual}"));
        }
    }
    Ok(len)
}

/// Directory where update installers are downloaded.
pub fn update_dir() -> PathBuf {
    std::env::temp_dir().join("rustbench-update")
}

/// Replaces `target` with `replacement`, moving the previous file to
/// `<name>.old`. On Windows a running executable can be renamed but not
/// overwritten, which is exactly what this does. Returns the backup path.
pub fn swap_file(target: &Path, replacement: &Path) -> Result<PathBuf, String> {
    let backup = target.with_extension("exe.old");
    if backup.exists() {
        let _ = std::fs::remove_file(&backup);
    }
    let backup = if backup.exists() || backup == target {
        target.with_extension(format!("exe.old.{}", std::process::id()))
    } else {
        backup
    };
    std::fs::rename(target, &backup).map_err(|e| format!("could not move the current executable aside ({}): {e}", target.display()))?;
    match std::fs::copy(replacement, target) {
        Ok(_) => {
            let _ = std::fs::remove_file(replacement);
            Ok(backup)
        }
        Err(e) => {
            let _ = std::fs::rename(&backup, target);
            Err(format!("could not write the new executable to {}: {e}", target.display()))
        }
    }
}

/// Removes the leftover `rustbench.exe.old` from a previous update. Called once
/// at startup, when the old process is gone.
pub fn cleanup_old_executable() {
    if let Ok(exe) = std::env::current_exe() {
        let backup = exe.with_extension("exe.old");
        if backup.exists() {
            let _ = std::fs::remove_file(backup);
        }
    }
}

/// Installs a previously downloaded executable over the running one.
pub fn install_downloaded(downloaded: &Path) -> Result<PathBuf, String> {
    let target = std::env::current_exe().map_err(|e| format!("could not locate the running executable: {e}"))?;
    swap_file(&target, downloaded)?;
    Ok(target)
}

/// Opens an https URL in the default browser.
pub fn open_url(url: &str) -> Result<(), String> {
    let allowed = url.starts_with("https://")
        || (test_urls_allowed() && (url.starts_with("http://127.0.0.1") || url.starts_with("http://localhost")));
    if !allowed {
        return Err("refusing to open a non-HTTPS URL".into());
    }
    #[cfg(windows)]
    {
        Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("could not open the browser: {e}"))
    }
    #[cfg(not(windows))]
    {
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("could not open the browser: {e}"))
    }
}

/// Launches the (already replaced) executable again, optionally reopening a
/// saved project.
pub fn restart_with(project: Option<&Path>) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("could not locate the running executable: {e}"))?;
    let mut cmd = Command::new(exe);
    if let Some(path) = project {
        cmd.arg(path);
    }
    cmd.spawn().map(|_| ()).map_err(|e| format!("could not launch the new version: {e}"))
}

// ---------------------------------------------------------------------------
// Background update manager (UI state)
// ---------------------------------------------------------------------------

/// Current state of the update workflow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdatePhase {
    /// No check has run yet.
    Idle,
    /// Checking GitHub Releases in the background.
    Checking,
    /// The latest release is not newer than this build.
    UpToDate { latest: String },
    /// A newer release is available.
    Available(ReleaseInfo),
    /// Downloading, verifying and installing the selected release.
    Downloading { release: ReleaseInfo },
    /// The new executable is in place; a restart activates it.
    Installed { release: ReleaseInfo },
    /// Check or download failed. `release` is kept for retrying a download.
    Error { message: String, release: Option<ReleaseInfo> },
}

impl UpdatePhase {
    pub fn is_busy(&self) -> bool {
        matches!(self, UpdatePhase::Checking | UpdatePhase::Downloading { .. })
    }

    /// Label for the Help menu entry.
    pub fn menu_label(&self) -> String {
        match self {
            UpdatePhase::Available(r) => format!("Update Available: v{}", r.version),
            UpdatePhase::Downloading { release } => format!("Downloading Update v{}...", release.version),
            UpdatePhase::Installed { release } => format!("Update Installed: v{} (restart)", release.version),
            UpdatePhase::Checking => "Checking for Updates...".into(),
            _ => "Check for Updates...".into(),
        }
    }

    /// Release currently shown/active, if any.
    pub fn release(&self) -> Option<&ReleaseInfo> {
        match self {
            UpdatePhase::Available(r)
            | UpdatePhase::Downloading { release: r }
            | UpdatePhase::Installed { release: r }
            | UpdatePhase::Error { release: Some(r), .. } => Some(r),
            _ => None,
        }
    }
}

enum UpdateEvent {
    Checked(Result<ReleaseInfo, String>),
    Finished(Result<(ReleaseInfo, PathBuf), (String, ReleaseInfo)>),
}

/// Update state owned by the app; polls a channel fed by background workers so
/// checking and downloading never block the UI thread.
pub struct UpdateManager {
    pub phase: UpdatePhase,
    pub show_dialog: bool,
    /// Automatic check on startup (toggle in Settings).
    pub auto_check: bool,
    pub last_checked: Option<Instant>,
    pub current_version: String,
    tx: Sender<UpdateEvent>,
    rx: Receiver<UpdateEvent>,
}

impl Default for UpdateManager {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdateManager {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Self {
            phase: UpdatePhase::Idle,
            show_dialog: false,
            auto_check: load_auto_check(),
            last_checked: None,
            current_version: CURRENT_VERSION.to_string(),
            tx,
            rx,
        }
    }

    /// Starts a background check. Returns false when a check or download is
    /// already running.
    pub fn start_check(&mut self) -> bool {
        if self.phase.is_busy() {
            return false;
        }
        self.phase = UpdatePhase::Checking;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = fetch_latest_release();
            let _ = tx.send(UpdateEvent::Checked(result));
        });
        true
    }

    /// Downloads, verifies and installs the release offered by the current
    /// phase. Returns false when there is nothing to download or a task is busy.
    pub fn start_download(&mut self) -> bool {
        if self.phase.is_busy() {
            return false;
        }
        let release = match &self.phase {
            UpdatePhase::Available(r) => r.clone(),
            UpdatePhase::Error { release: Some(r), .. } => r.clone(),
            _ => return false,
        };
        let Some(asset) = release.exe.clone() else {
            self.phase = UpdatePhase::Error {
                message: "This release has no rustbench.exe asset to download.".into(),
                release: Some(release),
            };
            self.show_dialog = true;
            return false;
        };
        self.phase = UpdatePhase::Downloading { release: release.clone() };
        self.show_dialog = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let dest = update_dir().join(format!("rustbench-{}.exe", release.version));
            let result = (|| -> Result<PathBuf, String> {
                let max_bytes = if asset.size > 0 {
                    asset.size.saturating_add(1024 * 1024).min(MAX_DOWNLOAD_BYTES)
                } else {
                    MAX_DOWNLOAD_BYTES
                };
                http_download(&asset.url, &dest, 180, max_bytes)?;
                if let Err(e) = verify_download(&dest, &asset) {
                    let _ = std::fs::remove_file(&dest);
                    return Err(e);
                }
                install_downloaded(&dest)
            })();
            let event = match result {
                Ok(target) => Ok((release.clone(), target)),
                Err(message) => Err((message, release.clone())),
            };
            let _ = tx.send(UpdateEvent::Finished(event));
        });
        true
    }

    fn handle_event(&mut self, event: UpdateEvent) {
        match event {
            UpdateEvent::Checked(Ok(release)) => {
                self.last_checked = Some(Instant::now());
                if is_newer(&self.current_version, &release.version) {
                    self.phase = UpdatePhase::Available(release);
                    self.show_dialog = true;
                } else {
                    self.phase = UpdatePhase::UpToDate { latest: release.version };
                }
            }
            UpdateEvent::Checked(Err(message)) => {
                self.last_checked = Some(Instant::now());
                self.phase = UpdatePhase::Error { message, release: None };
            }
            UpdateEvent::Finished(Ok((release, _target))) => {
                self.phase = UpdatePhase::Installed { release };
                self.show_dialog = true;
            }
            UpdateEvent::Finished(Err((message, release))) => {
                self.phase = UpdatePhase::Error { message, release: Some(release) };
                self.show_dialog = true;
            }
        }
    }

    /// Drains completed background work. Cheap to call every frame.
    pub fn poll(&mut self) {
        loop {
            match self.rx.try_recv() {
                Ok(event) => self.handle_event(event),
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
            }
        }
    }
}

/// Short human summary of how long ago a check ran (used in the dialog).
pub fn ago_label(elapsed: Duration) -> String {
    let secs = elapsed.as_secs();
    if secs < 10 {
        "just now".into()
    } else if secs < 60 {
        format!("{secs}s ago")
    } else if secs < 3600 {
        format!("{} min ago", secs / 60)
    } else {
        format!("{} h ago", secs / 3600)
    }
}

// ---------------------------------------------------------------------------
// Settings persistence
// ---------------------------------------------------------------------------

/// Path of the small user settings file (`%APPDATA%\Rustbench\settings.json`
/// on Windows, `~/.config/Rustbench/settings.json` elsewhere).
pub fn settings_path() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("Rustbench").join("settings.json"))
}

/// Loads the automatic update check preference. Defaults to enabled when the
/// file is missing or unreadable.
pub fn load_auto_check() -> bool {
    let Some(path) = settings_path() else { return true };
    let Ok(text) = std::fs::read_to_string(path) else { return true };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else { return true };
    value.get("auto_check_updates").and_then(|v| v.as_bool()).unwrap_or(true)
}

/// Persists the automatic update check preference, ignoring write failures
/// (the preference simply falls back to its default on the next run).
pub fn save_auto_check(enabled: bool) {
    let Some(path) = settings_path() else { return };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let body = serde_json::json!({ "auto_check_updates": enabled });
    let _ = std::fs::write(path, format!("{body}\n"));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_release(version: &str) -> ReleaseInfo {
        ReleaseInfo {
            version: version.into(),
            tag: format!("v{version}"),
            name: format!("Rustbench v{version}"),
            html_url: "https://github.com/Igor590/rustbench/releases/tag/v9.9.9".into(),
            body: "notes".into(),
            published_at: String::new(),
            exe: None,
            zip: None,
        }
    }

    #[test]
    fn manager_auto_available_opens_dialog_and_up_to_date_stays_quiet() {
        let mut mgr = UpdateManager::new();
        mgr.current_version = "0.4.0".into();
        mgr.handle_event(UpdateEvent::Checked(Ok(sample_release("0.4.0"))));
        assert!(matches!(mgr.phase, UpdatePhase::UpToDate { .. }));
        assert!(!mgr.show_dialog, "auto check stays silent when already up to date");

        mgr.show_dialog = true; // manual check
        mgr.handle_event(UpdateEvent::Checked(Ok(sample_release("0.3.9"))));
        assert!(matches!(mgr.phase, UpdatePhase::UpToDate { .. }));
        assert!(mgr.show_dialog, "manual check keeps its dialog open");

        mgr.show_dialog = false;
        mgr.handle_event(UpdateEvent::Checked(Ok(sample_release("0.5.0"))));
        assert!(matches!(mgr.phase, UpdatePhase::Available(_)));
        assert!(mgr.show_dialog, "available update offers itself automatically");
    }

    #[test]
    fn manager_manual_error_and_retry_release_are_preserved() {
        let mut mgr = UpdateManager::new();
        mgr.show_dialog = true;
        mgr.handle_event(UpdateEvent::Checked(Err("offline".into())));
        assert!(matches!(
            &mgr.phase,
            UpdatePhase::Error { message, release } if message.contains("offline") && release.is_none()
        ));
        assert!(mgr.show_dialog);

        let release = sample_release("0.5.0");
        mgr.handle_event(UpdateEvent::Finished(Err(("disk full".into(), release.clone()))));
        assert!(matches!(mgr.phase, UpdatePhase::Error { release: Some(_), .. }));
        assert!(mgr.show_dialog);
        // The preserved release has no exe asset in this sample, so a retry is
        // rejected without starting any network work.
        assert!(!mgr.start_download());
        assert!(matches!(mgr.phase, UpdatePhase::Error { .. }));
    }

    #[test]
    fn version_parsing_and_ordering_follow_semver() {
        let Some(v) = parse_version("v0.4.0") else {
            assert!(false, "v0.4.0 should parse");
            return;
        };
        assert_eq!((v.major, v.minor, v.patch, v.pre), (0, 4, 0, None));
        let Some(v) = parse_version(" 1.2 ") else {
            assert!(false, "1.2 should parse");
            return;
        };
        assert_eq!((v.major, v.minor, v.patch), (1, 2, 0));
        let Some(v) = parse_version("0.5.0-beta.2+build9") else {
            assert!(false, "prerelease should parse");
            return;
        };
        assert_eq!(v.pre.as_deref(), Some("beta.2"));
        assert!(parse_version("not-a-version").is_none());
        assert!(parse_version("1.2.3.4").is_none());
        assert!(parse_version("").is_none());

        assert!(!is_newer("0.4.0", "0.4.0"));
        assert!(!is_newer("0.4.0", "0.3.9"));
        assert!(is_newer("0.3.0", "0.4.0"));
        assert!(is_newer("0.3.0", "v0.3.1"));
        assert!(is_newer("0.3.0", "1.0.0"));
        assert!(!is_newer("0.4.0", "0.4.0-rc.1"));
        assert!(is_newer("0.4.0-rc.1", "0.4.0"));
        assert!(is_newer("0.4.0-beta.1", "0.4.0-beta.2"));
        assert!(is_newer("0.4.0-1", "0.4.0-alpha"));
        assert!(!is_newer("invalid", "9.9.9"));
    }

    #[test]
    fn github_release_json_is_parsed_with_exe_and_zip() {
        let json = r#"{
            "tag_name": "v0.4.0",
            "name": "Rustbench v0.4.0",
            "html_url": "https://github.com/Igor590/rustbench/releases/tag/v0.4.0",
            "body": "- Update checker",
            "published_at": "2027-01-02T03:04:05Z",
            "assets": [
                {"name": "rustbench-v0.4.0-windows-x64.zip", "browser_download_url": "https://example.invalid/rb.zip", "size": 7000000, "digest": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},
                {"name": "rustbench.exe", "browser_download_url": "https://example.invalid/rb.exe", "size": 19000000, "digest": "sha256:BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB"}
            ]
        }"#;
        let Ok(info) = parse_release(json) else {
            assert!(false, "sample release should parse");
            return;
        };
        assert_eq!(info.version, "0.4.0");
        assert_eq!(info.tag, "v0.4.0");
        assert_eq!(info.name, "Rustbench v0.4.0");
        assert_eq!(info.published_at, "2027-01-02T03:04:05Z");
        let Some(exe) = info.exe else {
            assert!(false, "exe asset should be found");
            return;
        };
        assert_eq!(exe.name, "rustbench.exe");
        assert_eq!(exe.size, 19000000);
        assert_eq!(exe.sha256.as_deref(), Some("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"));
        let Some(zip) = info.zip else {
            assert!(false, "zip asset should be found");
            return;
        };
        assert_eq!(zip.name, "rustbench-v0.4.0-windows-x64.zip");

        assert!(is_newer("0.3.0", &info.version));
    }

    #[test]
    fn release_parser_reports_api_and_format_errors() {
        let err = parse_release(r#"{"message":"Not Found"}"#);
        assert!(matches!(err, Err(ref m) if m.contains("Not Found")));
        let err = parse_release("not json");
        assert!(matches!(err, Err(ref m) if m.contains("invalid GitHub response")));
        let err = parse_release(r#"{"tag_name":"nightly"}"#);
        assert!(matches!(err, Err(ref m) if m.contains("not a version")));
        let err = parse_release(r#"{"tag_name":""}"#);
        assert!(matches!(err, Err(ref m) if m.contains("empty tag_name")));
    }

    #[test]
    fn digest_check_and_asset_verification_catch_corruption() {
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let dir = std::env::temp_dir().join(format!("rustbench-update-verify-{}", uuid::Uuid::new_v4()));
        assert!(std::fs::create_dir_all(&dir).is_ok());
        let file = dir.join("download.exe");
        assert!(std::fs::write(&file, b"abc").is_ok());
        let good = UpdateAsset {
            name: "rustbench.exe".into(),
            url: "https://example.invalid/rustbench.exe".into(),
            size: 3,
            sha256: Some(sha256_hex(b"abc")),
        };
        assert_eq!(verify_download(&file, &good), Ok(3));

        let bad_size = UpdateAsset { size: 4, ..good.clone() };
        assert!(matches!(verify_download(&file, &bad_size), Err(ref m) if m.contains("size mismatch")));
        let bad_hash = UpdateAsset { sha256: Some("0".repeat(64)), ..good.clone() };
        assert!(matches!(verify_download(&file, &bad_hash), Err(ref m) if m.contains("SHA-256 mismatch")));
        let missing = dir.join("missing.exe");
        assert!(verify_download(&missing, &good).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn swap_file_replaces_target_and_keeps_backup() {
        let dir = std::env::temp_dir().join(format!("rustbench-update-swap-{}", uuid::Uuid::new_v4()));
        assert!(std::fs::create_dir_all(&dir).is_ok());
        let target = dir.join("rustbench.exe");
        let replacement = dir.join("new.exe");
        assert!(std::fs::write(&target, b"old-binary").is_ok());
        assert!(std::fs::write(&replacement, b"new-binary").is_ok());
        let Ok(backup) = swap_file(&target, &replacement) else {
            assert!(false, "swap should succeed");
            let _ = std::fs::remove_dir_all(&dir);
            return;
        };
        assert_eq!(backup, dir.join("rustbench.exe.old"));
        assert_eq!(std::fs::read(&backup).ok().as_deref(), Some(&b"old-binary"[..]));
        assert_eq!(std::fs::read(&target).ok().as_deref(), Some(&b"new-binary"[..]));
        assert!(!replacement.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn phases_expose_menu_labels_and_release() {
        let mut mgr = UpdateManager::new();
        assert_eq!(mgr.phase.menu_label(), "Check for Updates...");
        assert!(!mgr.phase.is_busy());
        assert!(mgr.phase.release().is_none());
        assert!(!mgr.start_download(), "nothing to download while idle");

        let release = sample_release("0.4.0");
        mgr.phase = UpdatePhase::Available(release.clone());
        assert_eq!(mgr.phase.menu_label(), "Update Available: v0.4.0");
        assert_eq!(mgr.phase.release(), Some(&release));
        mgr.phase = UpdatePhase::Downloading { release: release.clone() };
        assert!(mgr.phase.is_busy());
        assert_eq!(mgr.phase.menu_label(), "Downloading Update v0.4.0...");
        mgr.phase = UpdatePhase::Installed { release: release.clone() };
        assert_eq!(mgr.phase.menu_label(), "Update Installed: v0.4.0 (restart)");
        mgr.phase = UpdatePhase::Checking;
        assert!(mgr.phase.is_busy());
        assert_eq!(mgr.phase.menu_label(), "Checking for Updates...");
        assert_eq!(ago_label(Duration::from_secs(3)), "just now");
        assert_eq!(ago_label(Duration::from_secs(42)), "42s ago");
        assert_eq!(ago_label(Duration::from_secs(600)), "10 min ago");
        assert_eq!(ago_label(Duration::from_secs(7200)), "2 h ago");
    }
}
