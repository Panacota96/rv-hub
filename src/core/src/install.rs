//! Install or update a Rakvor tool (or RV Hub itself) from its signed GitHub release. Hub-only (not a shared
//! file): it uses the shared release check ([`crate::update`]) for the version and the signature check
//! ([`crate::signature`]) for the installer, and records every step in the hub's session log ([`crate::session`]).
//!
//! ```text
//! tool ∈ KNOWN_TOOLS + rv-hub, version X.Y.Z (from the release check), off switch not set
//!   │  GET https://github.com/Panacota96/<tool>/releases/download/v<X.Y.Z>/SHA256SUMS
//!   │      (HTTPS only; redirects followed only to release-assets / objects.githubusercontent.com; size cap; timeout)
//!   ├─ the line for <tool>-<X.Y.Z>-windows-x64-setup.exe ──► expected SHA-256 (none: refused)
//!   │  GET …/<tool>-<X.Y.Z>-windows-x64-setup.exe into a NEW empty folder %TEMP%\rv-hub-install-<tool>-<id>
//!   ├─ SHA-256 of the download == expected? (no: refused, folder deleted)
//!   ├─ file locked (Windows), hashed again, Authenticode chain ends at the pinned Rakvor root? (no: refused)
//!   └─ installer started interactively (no /SILENT: the user accepts the licence; per-user, no elevation)
//!        ──► exit code recorded ──► folder deleted ──► the tool list is refreshed
//! ```
//!
//! Every step is an `install_*` entry of the session log. Nothing here reads or writes a case or evidence folder:
//! the only folder written is the new download folder under the system temporary folder, and only folders named
//! `rv-hub-install-*` directly inside it are ever deleted. The off switch ([`update::disabled`]) turns it off: no
//! button, no network.

use crate::hash::{HashAlgo, hash_bytes};
use crate::signature::{SignatureStatus, SignatureVerifier};
use crate::update::{self, OWNER};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Largest installer accepted (the releases are 10 to 40 MB).
pub const MAX_INSTALLER_BYTES: u64 = 256 * 1024 * 1024;
/// Largest SHA256SUMS accepted (a few hundred bytes in practice).
pub const MAX_SUMS_BYTES: u64 = 64 * 1024;
/// Longest wait for the connection.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// Longest wait for one whole download, redirects included (one deadline for every hop).
pub const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15 * 60);
/// Most redirects followed (GitHub sends one, to its asset store).
pub const MAX_REDIRECTS: usize = 3;
/// The only hosts a GitHub release download may redirect to.
pub const ASSET_HOSTS: [&str; 2] = [
    "release-assets.githubusercontent.com",
    "objects.githubusercontent.com",
];
/// Prefix of every download folder (the only folders this module deletes).
pub const TEMP_PREFIX: &str = "rv-hub-install-";
/// Download folders older than this are left-overs (a hub update ends the hub before the installer exits) and
/// are deleted by the next install.
pub const STALE_AFTER: Duration = Duration::from_secs(24 * 3600);

/// Why an install stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallError {
    /// The release check is turned off ([`update::disabled`]): nothing was contacted.
    Disabled,
    /// Not a Rakvor tool RV Hub knows (KNOWN_TOOLS or rv-hub).
    UnknownTool(String),
    /// Not a strict `X.Y.Z` version.
    BadVersion(String),
    /// The release check, a download or the network failed.
    Network(String),
    /// A release file (SHA256SUMS or the installer) is not there yet (HTTP 404): the release is listed as the
    /// latest while its files are still being built and uploaded. Trying again a few minutes later helps.
    NotPublished { file: String },
    /// The download folder or file could not be written or read.
    Io(String),
    /// SHA256SUMS has no line (or two different lines) for the installer.
    NoChecksum { file: String },
    /// The installer's SHA-256 differs from SHA256SUMS.
    ChecksumMismatch {
        file: String,
        expected: String,
        actual: String,
    },
    /// The installer is not signed under the Rakvor root.
    NotRakvorSigned { status: SignatureStatus },
    /// The installer could not be started.
    Launch(String),
    /// The session log could not be written: the install stopped before the next step.
    Audit(String),
}

impl InstallError {
    /// Stable key for the audit log and JSON output.
    pub fn key(&self) -> &'static str {
        match self {
            InstallError::Disabled => "disabled",
            InstallError::UnknownTool(_) => "unknown_tool",
            InstallError::BadVersion(_) => "bad_version",
            InstallError::Network(_) => "network",
            InstallError::NotPublished { .. } => "not_published",
            InstallError::Io(_) => "io",
            InstallError::NoChecksum { .. } => "no_checksum",
            InstallError::ChecksumMismatch { .. } => "checksum_mismatch",
            InstallError::NotRakvorSigned { .. } => "not_rakvor_signed",
            InstallError::Launch(_) => "launch_failed",
            InstallError::Audit(_) => "audit_failed",
        }
    }

    /// Exit code of `rv-hub install`: 2 usage (unknown tool, bad version), 3 refused (checksum or signature),
    /// 1 anything else (turned off, network, disk, start).
    pub fn exit_code(&self) -> u8 {
        match self {
            InstallError::UnknownTool(_) | InstallError::BadVersion(_) => 2,
            InstallError::NoChecksum { .. }
            | InstallError::ChecksumMismatch { .. }
            | InstallError::NotRakvorSigned { .. } => 3,
            _ => 1,
        }
    }

    /// True when the installer was refused by a check (nothing was started).
    pub fn is_refusal(&self) -> bool {
        self.exit_code() == 3
    }
}

impl std::fmt::Display for InstallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InstallError::Disabled => write!(
                f,
                "release check turned off ({} or {}): nothing is downloaded",
                update::ENV_OFF,
                update::OFF_FILE
            ),
            InstallError::UnknownTool(t) => write!(f, "not a Rakvor tool RV Hub installs: {t:?}"),
            InstallError::BadVersion(v) => write!(f, "not a release version (X.Y.Z): {v:?}"),
            InstallError::Network(e) => write!(f, "download failed: {e}"),
            InstallError::NotPublished { file } => write!(
                f,
                "the release files are not published yet ({file}: HTTP 404); try again in a few minutes"
            ),
            InstallError::Io(e) => write!(f, "{e}"),
            InstallError::NoChecksum { file } => {
                write!(f, "refused: SHA256SUMS has no single line for {file}")
            }
            InstallError::ChecksumMismatch {
                file,
                expected,
                actual,
            } => write!(
                f,
                "refused: {file} has SHA-256 {actual}, SHA256SUMS says {expected}"
            ),
            InstallError::NotRakvorSigned { status } => {
                let detail = match status {
                    SignatureStatus::SignedOtherRoot { root_sha256 } => {
                        format!(" (root SHA-256 {root_sha256})")
                    }
                    SignatureStatus::Invalid { reason }
                    | SignatureStatus::NotChecked { reason } => {
                        format!(" ({reason})")
                    }
                    _ => String::new(),
                };
                write!(
                    f,
                    "refused: the installer is not signed under the Rakvor root: {}{detail}",
                    status.key()
                )
            }
            InstallError::Launch(e) => write!(f, "cannot start the installer: {e}"),
            InstallError::Audit(e) => write!(
                f,
                "the session log cannot be written, so nothing more is done: {e}"
            ),
        }
    }
}

/// The tools RV Hub installs: every known tool, then the hub itself.
pub fn installable_tools() -> Vec<&'static str> {
    crate::releases::checked_tools()
}

/// The version as a strict `X.Y.Z` (digits only, no `v`, no spaces, no leading zeros), else None.
pub fn strict_version(v: &str) -> Option<String> {
    let (a, b, c) = update::version_triple(v)?;
    let s = format!("{a}.{b}.{c}");
    (s == v).then_some(s)
}

/// Checks the tool name and version before anything is built from them.
pub fn validate(tool: &str, version: &str) -> Result<(), InstallError> {
    if !installable_tools().contains(&tool) || !update::is_tool_name(tool) {
        return Err(InstallError::UnknownTool(tool.to_string()));
    }
    strict_version(version)
        .map(|_| ())
        .ok_or_else(|| InstallError::BadVersion(version.to_string()))
}

/// The installer's file name in a release: `<tool>-<X.Y.Z>-windows-x64-setup.exe`.
pub fn installer_name(tool: &str, version: &str) -> String {
    format!("{tool}-{version}-windows-x64-setup.exe")
}

/// The download address of one release asset.
pub fn asset_url(tool: &str, version: &str, file: &str) -> String {
    format!("https://github.com/{OWNER}/{tool}/releases/download/v{version}/{file}")
}

/// The host of an `https://` address (no user info, no port), else None.
pub fn https_host(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    (!host.is_empty() && !host.contains(['@', ':', '\\'])).then_some(host)
}

/// True when a redirect target may be followed: HTTPS to one of [`ASSET_HOSTS`].
pub fn redirect_allowed(url: &str) -> bool {
    https_host(url).is_some_and(|h| ASSET_HOSTS.contains(&h))
}

/// The SHA-256 (lower-case) that SHA256SUMS gives for `file` (`<hex> *./<file>`, `<hex>  <file>`, …). None when
/// no line names it, or when two lines name it with different digests.
pub fn parse_sums(text: &str, file: &str) -> Option<String> {
    let mut found: Option<String> = None;
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        let Some((digest, rest)) = line.split_once(char::is_whitespace) else {
            continue;
        };
        let name = rest.trim_start();
        let name = name.strip_prefix('*').unwrap_or(name);
        let name = name.strip_prefix("./").unwrap_or(name);
        if name != file {
            continue;
        }
        if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let d = digest.to_ascii_lowercase();
        match &found {
            Some(prev) if *prev != d => return None,
            _ => found = Some(d),
        }
    }
    found
}

/// How [`Fetcher::get`] starts its error for an address that answered HTTP 404 (the file is not there).
pub const NOT_FOUND: &str = "HTTP 404 ";

/// A download error: HTTP 404 ([`NOT_FOUND`]) means the release file is not published yet, anything else is a
/// network error.
fn download_error(file: &str, e: String) -> InstallError {
    if e.starts_with(NOT_FOUND) {
        InstallError::NotPublished {
            file: file.to_string(),
        }
    } else {
        InstallError::Network(e)
    }
}

/// Gets one release asset. The real one is [`HttpsFetcher`]; tests inject a fake (no network in tests).
pub trait Fetcher: Send + Sync {
    /// The body at `url` (at most `max_bytes`). An address that answers HTTP 404 gives an error starting with
    /// [`NOT_FOUND`].
    fn get(&self, url: &str, max_bytes: u64) -> Result<Vec<u8>, String>;
    /// The latest released version of `tool` (the release check).
    fn latest(&self, tool: &str) -> Result<String, String>;
}

/// GitHub over HTTPS with ureq: the start address must be a `github.com/Panacota96/` release download; each
/// redirect is checked against [`ASSET_HOSTS`] before it is followed.
#[derive(Clone, Debug)]
pub struct HttpsFetcher {
    /// User-Agent (`rv-hub/<version>`).
    pub agent: String,
}

impl Default for HttpsFetcher {
    fn default() -> Self {
        HttpsFetcher {
            agent: update::user_agent(),
        }
    }
}

impl Fetcher for HttpsFetcher {
    fn get(&self, url: &str, max_bytes: u64) -> Result<Vec<u8>, String> {
        if !url.starts_with(&format!("https://github.com/{OWNER}/")) {
            return Err(format!("not a Rakvor release address: {url}"));
        }
        let http: ureq::Agent = ureq::Agent::config_builder()
            .https_only(true)
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .user_agent(&self.agent)
            .build()
            .into();
        let deadline = std::time::Instant::now() + DOWNLOAD_TIMEOUT;
        let mut current = url.to_string();
        for _ in 0..=MAX_REDIRECTS {
            let left = deadline
                .checked_duration_since(std::time::Instant::now())
                .filter(|d| !d.is_zero())
                .ok_or_else(|| format!("no answer within {} s", DOWNLOAD_TIMEOUT.as_secs()))?;
            let call = http
                .get(&current)
                .config()
                .timeout_global(Some(left))
                .build()
                .call();
            let mut resp = call.map_err(|e| {
                format!("cannot reach {}: {e}", https_host(&current).unwrap_or("?"))
            })?;
            let status = resp.status();
            if status.is_redirection() {
                let next = resp
                    .headers()
                    .get("location")
                    .and_then(|v| v.to_str().ok())
                    .ok_or("redirect without a location")?
                    .to_string();
                if !redirect_allowed(&next) {
                    return Err(format!(
                        "redirect to an unexpected host refused: {}",
                        https_host(&next).unwrap_or("not HTTPS")
                    ));
                }
                current = next;
                continue;
            }
            if !status.is_success() {
                // HTTP 404 reads "HTTP 404 for ...", which starts with NOT_FOUND.
                return Err(format!("HTTP {} for {url}", status.as_u16()));
            }
            if let Some(len) = resp
                .headers()
                .get("content-length")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok())
                && len > max_bytes
            {
                return Err(format!("{len} bytes is over the {max_bytes}-byte limit"));
            }
            return resp
                .body_mut()
                .with_config()
                .limit(max_bytes)
                .read_to_vec()
                .map_err(|e| format!("download of {url} failed: {e}"));
        }
        Err(format!("more than {MAX_REDIRECTS} redirects for {url}"))
    }

    fn latest(&self, tool: &str) -> Result<String, String> {
        update::latest_version(tool, &self.agent)
    }
}

/// A downloaded installer that passed both checks, held open (Windows: locked against writes and deletes) until it
/// is started or dropped.
#[derive(Debug)]
pub struct Prepared {
    pub tool: String,
    pub version: String,
    /// The new download folder (deleted by [`cleanup`]).
    pub dir: PathBuf,
    pub installer: PathBuf,
    pub sha256: String,
    pub bytes: u64,
    pub lock: Option<crate::launch::Locked>,
}

/// One audited step: `(action, details)`, for the session log. An `Err` (the log cannot be written) stops the
/// install before the next download or the start: nothing is done that the session log does not record.
pub type Log<'a> = &'a mut dyn FnMut(&str, Value) -> Result<(), String>;

/// Downloads and checks the installer of `tool` at `version` (see the module documentation). `off` is the off
/// switch, `temp_root` the folder that receives the new download folder. On refusal or error the download folder
/// is deleted and an `install_refused` / `install_failed` entry is logged.
pub fn prepare(
    tool: &str,
    version: &str,
    off: bool,
    temp_root: &Path,
    fetcher: &dyn Fetcher,
    verifier: &dyn SignatureVerifier,
    log: Log,
) -> Result<Prepared, InstallError> {
    let mut dir: Option<PathBuf> = None;
    let r = prepare_inner(
        tool, version, off, temp_root, fetcher, verifier, log, &mut dir,
    );
    if let Err(e) = &r {
        let removed = dir.as_deref().map(|d| remove_download(temp_root, d));
        let action = if e.is_refusal() {
            "install_refused"
        } else {
            "install_failed"
        };
        let _ = log(
            action,
            json!({"tool": tool, "version": version, "code": e.key(), "reason": e.to_string(),
                   "download_dir": dir.as_ref().map(|d| d.display().to_string()), "download_removed": removed}),
        );
    }
    r
}

#[allow(clippy::too_many_arguments)]
fn prepare_inner(
    tool: &str,
    version: &str,
    off: bool,
    temp_root: &Path,
    fetcher: &dyn Fetcher,
    verifier: &dyn SignatureVerifier,
    log: Log,
    dir_out: &mut Option<PathBuf>,
) -> Result<Prepared, InstallError> {
    if off {
        return Err(InstallError::Disabled);
    }
    validate(tool, version)?;
    let file = installer_name(tool, version);
    log(
        "install_requested",
        json!({"tool": tool, "version": version, "file": file}),
    )
    .map_err(InstallError::Audit)?;
    clean_stale(temp_root);
    let sums_url = asset_url(tool, version, "SHA256SUMS");
    let sums = fetcher
        .get(&sums_url, MAX_SUMS_BYTES)
        .map_err(|e| download_error("SHA256SUMS", e))?;
    log(
        "install_downloaded",
        json!({"tool": tool, "file": "SHA256SUMS", "url": sums_url, "bytes": sums.len(),
               "sha256": hash_bytes(&sums, HashAlgo::Sha256)}),
    )
    .map_err(InstallError::Audit)?;
    let expected = parse_sums(&String::from_utf8_lossy(&sums), &file)
        .ok_or_else(|| InstallError::NoChecksum { file: file.clone() })?;
    let dir = temp_root.join(format!("{TEMP_PREFIX}{tool}-{}", crate::run::new_run_id()));
    std::fs::create_dir(&dir)
        .map_err(|e| InstallError::Io(format!("cannot create {}: {e}", dir.display())))?;
    *dir_out = Some(dir.clone());
    let url = asset_url(tool, version, &file);
    let body = fetcher
        .get(&url, MAX_INSTALLER_BYTES)
        .map_err(|e| download_error(&file, e))?;
    let actual = hash_bytes(&body, HashAlgo::Sha256);
    let installer = dir.join(&file);
    {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&installer)
            .and_then(|mut f| f.write_all(&body).map(|_| f))
            .map_err(|e| InstallError::Io(format!("cannot write {}: {e}", installer.display())))?;
        f.flush()
            .map_err(|e| InstallError::Io(format!("cannot write {}: {e}", installer.display())))?;
    }
    log(
        "install_downloaded",
        json!({"tool": tool, "file": file, "url": url, "bytes": body.len(), "sha256": actual,
               "path": installer.display().to_string()}),
    )
    .map_err(InstallError::Audit)?;
    let matches = actual == expected;
    log(
        "install_checksum_checked",
        json!({"tool": tool, "file": file, "expected": expected, "actual": actual, "matches": matches}),
    )
    .map_err(InstallError::Audit)?;
    if !matches {
        return Err(InstallError::ChecksumMismatch {
            file,
            expected,
            actual,
        });
    }
    // Held from here until the installer has started: the file checked is the file started (Windows).
    let lock = crate::launch::lock_exe(&installer)
        .map_err(|e| InstallError::Io(format!("cannot open {}: {e}", installer.display())))?;
    let again = lock
        .sha256()
        .ok_or_else(|| InstallError::Io(format!("cannot read {}", installer.display())))?;
    if again != expected {
        return Err(InstallError::ChecksumMismatch {
            file,
            expected,
            actual: again,
        });
    }
    let status = verifier.verify(&installer);
    log(
        "install_signature_checked",
        json!({"tool": tool, "file": file, "signature": status, "rakvor": status.is_rakvor(),
               "pinned_root_sha256": crate::signature::rakvor_root_sha256(), "locked": lock.locked}),
    )
    .map_err(InstallError::Audit)?;
    if !status.is_rakvor() {
        return Err(InstallError::NotRakvorSigned { status });
    }
    Ok(Prepared {
        tool: tool.to_string(),
        version: version.to_string(),
        dir,
        installer,
        sha256: actual,
        bytes: body.len() as u64,
        lock: Some(lock),
    })
}

/// Starts the installer interactively (no arguments: the user reads and accepts the licence; the installers are
/// per-user and need no elevation), then releases the lock. Logs `install_launched`.
pub fn start(p: &mut Prepared, log: Log) -> Result<std::process::Child, InstallError> {
    let mut c = std::process::Command::new(&p.installer);
    c.current_dir(&p.dir);
    let r = c.spawn();
    p.lock = None;
    match r {
        Ok(child) => {
            // Recorded after the start (the pid exists only then); the steps before it were recorded.
            let _ = log(
                "install_launched",
                json!({"tool": p.tool, "version": p.version, "installer": p.installer.display().to_string(),
                       "sha256": p.sha256, "bytes": p.bytes, "pid": child.id()}),
            );
            Ok(child)
        }
        Err(e) => {
            let err = InstallError::Launch(e.to_string());
            let _ = log(
                "install_failed",
                json!({"tool": p.tool, "version": p.version, "code": err.key(), "reason": err.to_string()}),
            );
            Err(err)
        }
    }
}

/// Waits for the installer, logs its exit code (`install_finished`), then deletes the download folder
/// (`install_cleaned`). Returns the exit code (None: ended without one).
pub fn wait_and_clean(
    p: Prepared,
    mut child: std::process::Child,
    temp_root: &Path,
    log: Log,
) -> Option<i32> {
    let code = child.wait().ok().and_then(|s| s.code());
    let _ = log(
        "install_finished",
        json!({"tool": p.tool, "version": p.version, "exit_code": code, "success": code == Some(0)}),
    );
    finish(p, temp_root, log);
    code
}

/// Releases the installer and deletes its download folder (logs `install_cleaned`).
pub fn finish(mut p: Prepared, temp_root: &Path, log: Log) {
    p.lock = None;
    let removed = remove_download(temp_root, &p.dir);
    let _ = log(
        "install_cleaned",
        json!({"tool": p.tool, "download_dir": p.dir.display().to_string(), "removed": removed}),
    );
}

/// The `install_handed_over` entry: the hub ends while its own installer runs, so the installer's exit code is not
/// recorded and the download folder is deleted by a later install (after 24 h). `hub_exits`: false when the hub
/// stays open (a verification is running).
pub fn handed_over(p: &Prepared, hub_exits: bool) -> Value {
    json!({"tool": p.tool, "version": p.version, "installer": p.installer.display().to_string(),
           "download_dir": p.dir.display().to_string(), "hub_exits": hub_exits,
           "exit_code_recorded": false,
           "download_dir_cleanup": format!("deleted by a later install once older than {} h",
                                           STALE_AFTER.as_secs() / 3600)})
}

/// True for a folder this module created: named `rv-hub-install-*`, directly inside `temp_root`.
fn is_download_dir(temp_root: &Path, dir: &Path) -> bool {
    dir.parent() == Some(temp_root)
        && dir
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with(TEMP_PREFIX) && !n.contains(".."))
}

/// Deletes a download folder (only one of [`is_download_dir`]). True when it is gone.
pub fn remove_download(temp_root: &Path, dir: &Path) -> bool {
    if !is_download_dir(temp_root, dir) {
        return false;
    }
    let _ = std::fs::remove_dir_all(dir);
    !dir.exists()
}

/// Deletes download folders older than [`STALE_AFTER`] (left by a hub update, which ends the hub first).
pub fn clean_stale(temp_root: &Path) {
    let Ok(rd) = std::fs::read_dir(temp_root) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > STALE_AFTER);
        if old && p.is_dir() && is_download_dir(temp_root, &p) {
            remove_download(temp_root, &p);
        }
    }
}

/// The folder that receives the download folders: the system temporary folder.
pub fn temp_root() -> PathBuf {
    std::env::temp_dir()
}

/// True when `latest` should be installed over `installed`: not installed, an installed version the hub cannot
/// read, or a newer release. False for the same or an older release (a reinstall or a downgrade, which
/// `rv-hub install` does only with `--reinstall`).
pub fn needed(installed: Option<&str>, latest: &str) -> bool {
    match installed {
        None => true,
        Some(v) => !matches!(
            update::compare(v, latest, "rv-hub"),
            update::Check::UpToDate { .. }
        ),
    }
}

/// The latest version of `tool` from the release check, honouring the off switch and the tool list.
pub fn latest_for(tool: &str, off: bool, fetcher: &dyn Fetcher) -> Result<String, InstallError> {
    if off {
        return Err(InstallError::Disabled);
    }
    if !installable_tools().contains(&tool) {
        return Err(InstallError::UnknownTool(tool.to_string()));
    }
    let v = fetcher.latest(tool).map_err(InstallError::Network)?;
    strict_version(&v).ok_or(InstallError::BadVersion(v))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signature::StaticVerifier;
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    const BODY: &[u8] = b"MZ fake installer";

    struct Fake {
        files: BTreeMap<String, Vec<u8>>,
        latest: Result<String, String>,
        calls: Mutex<Vec<String>>,
    }

    impl Fake {
        fn new(sums: &str) -> Fake {
            let mut files = BTreeMap::new();
            files.insert(
                asset_url("rv-timeline", "0.4.4", "SHA256SUMS"),
                sums.as_bytes().to_vec(),
            );
            files.insert(
                asset_url(
                    "rv-timeline",
                    "0.4.4",
                    &installer_name("rv-timeline", "0.4.4"),
                ),
                BODY.to_vec(),
            );
            Fake {
                files,
                latest: Ok("0.4.4".into()),
                calls: Mutex::new(vec![]),
            }
        }
        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl Fetcher for Fake {
        fn get(&self, url: &str, max: u64) -> Result<Vec<u8>, String> {
            self.calls.lock().unwrap().push(url.to_string());
            let b = self
                .files
                .get(url)
                .cloned()
                .ok_or_else(|| format!("{NOT_FOUND}for {url}"))?;
            if b.len() as u64 > max {
                return Err("too big".into());
            }
            Ok(b)
        }
        fn latest(&self, _tool: &str) -> Result<String, String> {
            self.calls.lock().unwrap().push("latest".into());
            self.latest.clone()
        }
    }

    fn good_sums() -> String {
        format!(
            "{}  *./rv-timeline-0.4.4-windows-x64.zip\n{} *./rv-timeline-0.4.4-windows-x64-setup.exe\n",
            "a".repeat(64),
            hash_bytes(BODY, HashAlgo::Sha256)
        )
    }

    fn run(
        fake: &Fake,
        status: SignatureStatus,
        off: bool,
        root: &Path,
    ) -> (Result<Prepared, InstallError>, Vec<(String, Value)>) {
        let mut entries = vec![];
        let r = prepare(
            "rv-timeline",
            "0.4.4",
            off,
            root,
            fake,
            &StaticVerifier::always(status),
            &mut |a, d| {
                entries.push((a.to_string(), d));
                Ok(())
            },
        );
        (r, entries)
    }

    fn actions(e: &[(String, Value)]) -> Vec<&str> {
        e.iter().map(|(a, _)| a.as_str()).collect()
    }

    fn downloads(root: &Path) -> usize {
        std::fs::read_dir(root).unwrap().count()
    }

    #[test]
    fn urls_and_names() {
        assert_eq!(
            installer_name("rv-hub", "0.7.3"),
            "rv-hub-0.7.3-windows-x64-setup.exe"
        );
        assert_eq!(
            asset_url("rv-hub", "0.7.3", "SHA256SUMS"),
            "https://github.com/Panacota96/rv-hub/releases/download/v0.7.3/SHA256SUMS"
        );
        assert!(redirect_allowed(
            "https://release-assets.githubusercontent.com/github-production-release-asset/1/2?sig=x"
        ));
        assert!(redirect_allowed("https://objects.githubusercontent.com/x"));
        for bad in [
            "http://release-assets.githubusercontent.com/x",
            "https://evil.example/x",
            "https://release-assets.githubusercontent.com.evil.example/x",
            "https://user@release-assets.githubusercontent.com/x",
            "https://release-assets.githubusercontent.com:8443/x",
            "/relative/path",
        ] {
            assert!(!redirect_allowed(bad), "{bad}");
        }
    }

    #[test]
    fn sums_parsing() {
        let h = "AB".repeat(32);
        let text = format!(
            "{} *./rv-hub-0.7.3-windows-x64.zip\r\n{h} *./rv-hub-0.7.3-windows-x64-setup.exe\r\n",
            "0".repeat(64)
        );
        assert_eq!(
            parse_sums(&text, "rv-hub-0.7.3-windows-x64-setup.exe"),
            Some(h.to_ascii_lowercase())
        );
        // Two-space (text mode) lines without ./ work too.
        let plain = format!("{h}  rv-hub-0.7.3-windows-x64-setup.exe\n");
        assert!(parse_sums(&plain, "rv-hub-0.7.3-windows-x64-setup.exe").is_some());
        // Only the exact name counts.
        assert_eq!(parse_sums(&text, "rv-hub-0.7.3-windows-x64-setup"), None);
        assert_eq!(parse_sums(&text, "setup.exe"), None);
        // A short or non-hex digest, or two different digests, is no checksum.
        assert_eq!(parse_sums("abc *./x.exe\n", "x.exe"), None);
        let two = format!("{h} *./x.exe\n{} *./x.exe\n", "c".repeat(64));
        assert_eq!(parse_sums(&two, "x.exe"), None);
        assert_eq!(parse_sums("", "x.exe"), None);
    }

    #[test]
    fn unknown_tools_and_bad_versions_are_refused() {
        assert!(validate("rv-hub", "0.7.3").is_ok());
        assert!(validate("rv-timeline", "10.0.12").is_ok());
        for t in [
            "rv-evil",
            "notepad",
            "../rv-hub",
            "rv-hub/../x",
            "",
            "RV-HUB",
        ] {
            assert_eq!(
                validate(t, "1.0.0"),
                Err(InstallError::UnknownTool(t.into()))
            );
        }
        for v in [
            "v1.0.0",
            "1.0",
            "1.0.0-rc1",
            " 1.0.0",
            "1.0.0/",
            "01.0.0",
            "1.0.0.0",
            "../1",
        ] {
            assert_eq!(
                validate("rv-hub", v),
                Err(InstallError::BadVersion(v.into()))
            );
        }
        assert_eq!(InstallError::UnknownTool("x".into()).exit_code(), 2);
        let fake = Fake::new("");
        assert_eq!(
            latest_for("rv-evil", false, &fake),
            Err(InstallError::UnknownTool("rv-evil".into()))
        );
        let mut bad = Fake::new("");
        bad.latest = Ok("1.0.0-beta".into());
        assert_eq!(
            latest_for("rv-hub", false, &bad),
            Err(InstallError::BadVersion("1.0.0-beta".into()))
        );
    }

    #[test]
    fn the_off_switch_stops_before_any_network() {
        let root = tempfile::tempdir().unwrap();
        let fake = Fake::new(&good_sums());
        let (r, e) = run(&fake, SignatureStatus::SignedRakvor, true, root.path());
        assert_eq!(r.unwrap_err(), InstallError::Disabled);
        assert_eq!(
            latest_for("rv-hub", true, &fake),
            Err(InstallError::Disabled)
        );
        assert!(fake.calls().is_empty(), "{:?}", fake.calls());
        assert_eq!(downloads(root.path()), 0);
        assert_eq!(actions(&e), ["install_failed"]);
    }

    #[test]
    fn a_good_installer_is_prepared_and_cleaned() {
        let root = tempfile::tempdir().unwrap();
        let fake = Fake::new(&good_sums());
        let (r, e) = run(&fake, SignatureStatus::SignedRakvor, false, root.path());
        let p = r.unwrap();
        assert_eq!(
            actions(&e),
            [
                "install_requested",
                "install_downloaded",
                "install_downloaded",
                "install_checksum_checked",
                "install_signature_checked"
            ]
        );
        assert_eq!(e[3].1["matches"], true);
        assert_eq!(e[4].1["rakvor"], true);
        assert_eq!(std::fs::read(&p.installer).unwrap(), BODY);
        assert!(p.dir.starts_with(root.path()));
        assert_eq!(p.sha256, hash_bytes(BODY, HashAlgo::Sha256));
        let dir = p.dir.clone();
        let mut after = vec![];
        finish(p, root.path(), &mut |a, d| {
            after.push((a.to_string(), d));
            Ok(())
        });
        assert!(!dir.exists());
        assert_eq!(after[0].1["removed"], true);
        // Only the two release addresses were asked for.
        assert!(fake.calls().iter().all(|u| {
            u.starts_with("https://github.com/Panacota96/rv-timeline/releases/download/v0.4.4/")
        }));
    }

    #[test]
    fn a_hash_mismatch_is_refused_and_the_download_deleted() {
        let root = tempfile::tempdir().unwrap();
        let sums = format!(
            "{} *./rv-timeline-0.4.4-windows-x64-setup.exe\n",
            "f".repeat(64)
        );
        let fake = Fake::new(&sums);
        let (r, e) = run(&fake, SignatureStatus::SignedRakvor, false, root.path());
        let err = r.unwrap_err();
        assert!(matches!(err, InstallError::ChecksumMismatch { .. }));
        assert_eq!(err.exit_code(), 3);
        assert_eq!(downloads(root.path()), 0, "download folder deleted");
        let last = e.last().unwrap();
        assert_eq!(last.0, "install_refused");
        assert_eq!(last.1["code"], "checksum_mismatch");
        assert_eq!(last.1["download_removed"], true);
        assert!(!actions(&e).contains(&"install_signature_checked"));
    }

    #[test]
    fn a_missing_checksum_line_is_refused_before_the_download() {
        let root = tempfile::tempdir().unwrap();
        let fake = Fake::new(&format!("{} *./other.exe\n", "a".repeat(64)));
        let (r, e) = run(&fake, SignatureStatus::SignedRakvor, false, root.path());
        assert_eq!(
            r.unwrap_err(),
            InstallError::NoChecksum {
                file: "rv-timeline-0.4.4-windows-x64-setup.exe".into()
            }
        );
        assert_eq!(fake.calls().len(), 1, "only SHA256SUMS was fetched");
        assert_eq!(downloads(root.path()), 0);
        assert_eq!(e.last().unwrap().0, "install_refused");
    }

    #[test]
    fn an_installer_not_signed_by_rakvor_is_refused() {
        for status in [
            SignatureStatus::Unsigned,
            SignatureStatus::SignedOtherRoot {
                root_sha256: "ab".repeat(32),
            },
            SignatureStatus::Invalid {
                reason: "modified".into(),
            },
            SignatureStatus::NotChecked {
                reason: "not Windows".into(),
            },
        ] {
            let root = tempfile::tempdir().unwrap();
            let fake = Fake::new(&good_sums());
            let (r, e) = run(&fake, status.clone(), false, root.path());
            assert_eq!(r.unwrap_err(), InstallError::NotRakvorSigned { status });
            assert_eq!(downloads(root.path()), 0);
            assert_eq!(e.last().unwrap().0, "install_refused");
        }
    }

    #[test]
    fn a_failed_download_is_reported_and_cleaned() {
        let root = tempfile::tempdir().unwrap();
        let mut fake = Fake::new(&good_sums());
        fake.files.retain(|k, _| k.ends_with("SHA256SUMS"));
        let (r, e) = run(&fake, SignatureStatus::SignedRakvor, false, root.path());
        let err = r.unwrap_err();
        assert!(matches!(err, InstallError::NotPublished { .. }));
        assert_eq!(err.exit_code(), 1);
        assert_eq!(downloads(root.path()), 0);
        assert_eq!(e.last().unwrap().0, "install_failed");
        assert_eq!(e.last().unwrap().1["code"], "not_published");
    }

    /// HUB-QA-08: a release listed as the latest before its files are uploaded answers HTTP 404. That is said
    /// plainly (not published yet, try again later), for SHA256SUMS and for the installer; other errors stay
    /// network errors.
    #[test]
    fn release_files_not_published_yet_are_named_as_such() {
        let root = tempfile::tempdir().unwrap();
        let mut fake = Fake::new(&good_sums());
        fake.files.clear();
        let (r, e) = run(&fake, SignatureStatus::SignedRakvor, false, root.path());
        assert_eq!(
            r.unwrap_err(),
            InstallError::NotPublished {
                file: "SHA256SUMS".into()
            }
        );
        let reason = e.last().unwrap().1["reason"].as_str().unwrap().to_string();
        assert!(reason.contains("not published yet"), "{reason}");
        assert!(reason.contains("try again"), "{reason}");
        let err = download_error("x", "HTTP 500 for https://github.com/x".into());
        assert!(matches!(err, InstallError::Network(_)));
        let err = download_error("x", "cannot reach github.com: timeout".into());
        assert!(matches!(err, InstallError::Network(_)));
    }

    #[test]
    fn a_session_log_that_cannot_be_written_stops_the_install() {
        // Failing from the first step: nothing is fetched.
        let root = tempfile::tempdir().unwrap();
        let fake = Fake::new(&good_sums());
        let r = prepare(
            "rv-timeline",
            "0.4.4",
            false,
            root.path(),
            &fake,
            &StaticVerifier::always(SignatureStatus::SignedRakvor),
            &mut |_, _| Err("disk full".to_string()),
        );
        let e = r.unwrap_err();
        assert_eq!(e, InstallError::Audit("disk full".into()));
        assert_eq!(e.exit_code(), 1);
        assert!(fake.calls().is_empty(), "{:?}", fake.calls());
        // Failing after SHA256SUMS: the installer is not downloaded, and nothing is left behind.
        let mut n = 0;
        let r = prepare(
            "rv-timeline",
            "0.4.4",
            false,
            root.path(),
            &fake,
            &StaticVerifier::always(SignatureStatus::SignedRakvor),
            &mut |a, _| {
                n += 1;
                if a == "install_downloaded" {
                    Err("disk full".into())
                } else {
                    Ok(())
                }
            },
        );
        assert!(matches!(r.unwrap_err(), InstallError::Audit(_)));
        assert_eq!(fake.calls().len(), 1, "only SHA256SUMS: {:?}", fake.calls());
        assert_eq!(downloads(root.path()), 0);
        assert!(n >= 2);
    }

    #[test]
    fn only_newer_releases_are_needed() {
        assert!(needed(None, "0.4.4"));
        assert!(needed(Some("0.4.3"), "0.4.4"));
        assert!(!needed(Some("0.4.4"), "0.4.4"), "same version: a reinstall");
        assert!(
            !needed(Some("0.5.0"), "0.4.4"),
            "older release: a downgrade"
        );
        assert!(needed(Some("dev-build"), "0.4.4"), "unreadable version");
    }

    #[test]
    fn only_download_folders_are_ever_deleted() {
        let root = tempfile::tempdir().unwrap();
        let case = root.path().join("CASE-014");
        std::fs::create_dir(&case).unwrap();
        assert!(!remove_download(root.path(), &case));
        assert!(case.exists());
        let nested = case.join("rv-hub-install-x");
        std::fs::create_dir(&nested).unwrap();
        assert!(
            !remove_download(root.path(), &nested),
            "not directly in the temp root"
        );
        assert!(nested.exists());
        let ours = root.path().join("rv-hub-install-rv-hub-1");
        std::fs::create_dir(&ours).unwrap();
        clean_stale(root.path());
        assert!(ours.exists(), "a recent download folder is kept");
        assert!(remove_download(root.path(), &ours));
    }

    #[test]
    fn https_fetcher_refuses_other_start_addresses() {
        let f = HttpsFetcher::default();
        assert!(f.get("https://evil.example/x", 10).is_err());
        assert!(f.get("http://github.com/Panacota96/rv-hub", 10).is_err());
    }
}
