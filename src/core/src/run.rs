//! The main verb, `rv-hub verify`: whole-case verification. Both front-ends call [`run`].
//!
//! ```text
//! items:   1 the case log ── 2..n every run folder ── (--rehash) every registered evidence file
//! checks:  checks.rs (same verifier code as the tools) ── cross-check: <tool> verify-log <run>/logs
//! outputs: <CASE>/runs/rv-hub/<RUN-ID>/{logs,reports}  (hashes.csv, per-item technical / summary / custody,
//!          statistics, audit chain), linked in the case log by run_started / run_finished.
//! ```
//!
//! The hub never changes another tool's file: it only appends its own run_started / run_finished to the case log
//! (under the case lock, after re-verifying it, like every tool) and writes its own run folder. When the case log
//! fails verification it is not extended: the run is then written to `out_dir/{logs,reports}/<RUN-ID>/` instead.
//! The case role stays [`CaseRole::Analysis`] (recorded in run_started), but no evidence input is needed.

use crate::audit::AuditLog;
use crate::case::{self, CASE_LOG, Case, CaseError, CaseErrorKind, CaseRole, Writer};
use crate::casepath::without_links;
use crate::checks::{self, RunRef};
use crate::events::{Event, eta_ms};
use crate::findings::{self as fnd, Finding, Severity};
use crate::hash::{HashAlgo, hash_bytes, hash_reader, validate_selection};
use crate::report::{
    self, AuditRef, CaseInfo, CrossCheck, Item, ItemKind, RunInfo, RunTotals, Tally, Verdict,
};
use crate::signature::{OsVerifier, SignatureVerifier};
use crate::time::{utc_compact, utc_now};
use crate::tools::{self, ToolInfo};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// `--crosscheck auto|off`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossCheckMode {
    /// Ask each run's own tool when it is discovered and Rakvor-signed, or given in `tool_overrides`.
    Auto,
    Off,
}

/// The signature check used for tool discovery and re-done just before a cross-check executable is run
/// (default: the operating system's, [`OsVerifier`]).
#[derive(Clone)]
pub struct CrossCheckVerifier(pub std::sync::Arc<dyn SignatureVerifier>);

impl CrossCheckVerifier {
    pub fn new(v: impl SignatureVerifier + 'static) -> CrossCheckVerifier {
        CrossCheckVerifier(std::sync::Arc::new(v))
    }
}

impl Default for CrossCheckVerifier {
    fn default() -> Self {
        CrossCheckVerifier::new(OsVerifier)
    }
}

impl std::fmt::Debug for CrossCheckVerifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CrossCheckVerifier")
    }
}

#[derive(Clone, Debug)]
pub struct RunConfig {
    /// The case folder to verify (`--case-dir`, required).
    pub case_dir: PathBuf,
    /// Also re-hash the registered evidence files (`--rehash`).
    pub rehash: bool,
    /// Restrict --rehash to these evidence ids (E0001…). Empty = every registered item.
    pub evidence_ids: Vec<String>,
    /// Where registered evidence is now when it is not at its registered path (looked up by file name).
    pub evidence_dirs: Vec<PathBuf>,
    pub crosscheck: CrossCheckMode,
    /// tool → CLI executable to use for the cross-check, whatever its signature (`--tool-exe NAME=PATH`).
    pub tool_overrides: BTreeMap<String, PathBuf>,
    /// Discovered tools for the cross-check. None = discover them now (only with `CrossCheckMode::Auto`).
    pub tools: Option<Vec<ToolInfo>>,
    /// Signature check for discovery and for the re-check of a discovered executable before its cross-check.
    pub signature_verifier: CrossCheckVerifier,
    /// Folders also searched (with their subfolders) when the tools are discovered now (`--add-folder`).
    pub add_folders: Vec<PathBuf>,
    pub crosscheck_timeout: Duration,
    /// Algorithms for the digests of the hub's own files and of the verified logs (1–2).
    pub algorithms: Vec<HashAlgo>,
    pub langs: Vec<String>,
    pub actor: String,
    /// Expected case id (`--case`): must match case.json when given.
    pub case_id: Option<String>,
    /// "cli" or "gui"
    pub frontend: String,
    /// Front-end actions to audit before the run starts: (action, details).
    pub preamble: Vec<(String, Value)>,
    pub command_line: Vec<String>,
    pub tool_name: String,
    pub tool_version: String,
    /// Custody form when the case has no jurisdiction (the case's jurisdiction always wins).
    pub jurisdiction: String,
    pub tsa_url: Option<String>,
    /// CA bundle (`--tsa-ca`, PEM or DER) to validate the TSA certificate chain of every run's timestamp
    /// tokens. None: the TSA signature is checked, the chain is not.
    pub tsa_ca: Option<PathBuf>,
    pub sign_cert: Option<PathBuf>,
    /// Never logged.
    pub sign_password: Option<String>,
    /// Used only when the case log fails verification (it is then never extended).
    pub out_dir: PathBuf,
    /// Recorded in run_started; [`crate::CASE_ROLE`].
    pub case_role: CaseRole,
}

impl Default for RunConfig {
    fn default() -> Self {
        RunConfig {
            case_dir: PathBuf::new(),
            rehash: false,
            evidence_ids: vec![],
            evidence_dirs: vec![],
            crosscheck: CrossCheckMode::Auto,
            tool_overrides: BTreeMap::new(),
            tools: None,
            signature_verifier: CrossCheckVerifier::default(),
            add_folders: vec![],
            crosscheck_timeout: Duration::from_secs(120),
            algorithms: vec![HashAlgo::Sha256],
            langs: vec!["en".into()],
            actor: "unknown".into(),
            case_id: None,
            frontend: "cli".into(),
            preamble: vec![],
            command_line: vec![],
            tool_name: crate::TOOL_NAME.into(),
            tool_version: crate::TOOL_VERSION.into(),
            jurisdiction: "co".into(),
            tsa_url: None,
            tsa_ca: None,
            sign_cert: None,
            sign_password: None,
            out_dir: PathBuf::from("rakvor-out"),
            case_role: crate::CASE_ROLE,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct RunSummary {
    pub run_id: String,
    pub items: u64,
    pub bytes: u64,
    pub errors: u64,
    pub elapsed_ms: u64,
    pub high: u64,
    pub medium: u64,
    pub low: u64,
    pub info: u64,
    pub cancelled: bool,
    pub report_dir: PathBuf,
    pub log_dir: PathBuf,
    pub audit_head: String,
    /// {"status": "ok"|"pending"|"off", ...}
    pub timestamp: Value,
    pub case: Option<CaseInfo>,
    /// Distinct finding codes, sorted (what `expected_findings.json` lists).
    pub codes: Vec<String>,
}

const PROGRESS_EVERY: Duration = Duration::from_millis(150);

/// "20261029T110057Z-a1b2c3": UTC time + 6 hex of a per-process seed.
pub fn new_run_id() -> String {
    let seed = format!(
        "{:?}-{}-{}",
        std::time::SystemTime::now(),
        std::process::id(),
        crate::env::hostname()
    );
    format!(
        "{}-{}",
        utc_compact(),
        &hash_bytes(seed.as_bytes(), HashAlgo::Sha256)[..6]
    )
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Checks done before anything is written: case.json and its schema, `--case`, evidence ids.
/// Usage errors (exit 2) for a wrong folder, case id or id; Io (exit 1) when case.json cannot be read.
pub fn preflight(cfg: &RunConfig) -> Result<(String, String), CaseError> {
    let dir = &cfg.case_dir;
    let p = without_links(dir, case::CASE_FILE).map_err(|e| {
        CaseError::new(
            CaseErrorKind::Broken,
            format!("{}: {e}", dir.join(case::CASE_FILE).display()),
        )
    })?;
    if !p.is_file() {
        return Err(CaseError::new(
            CaseErrorKind::Usage,
            format!(
                "{} is not a case folder (no {})",
                dir.display(),
                case::CASE_FILE
            ),
        ));
    }
    let v: Value = std::fs::read_to_string(&p)
        .map_err(|e| {
            CaseError::new(
                CaseErrorKind::Io,
                format!("cannot read {}: {e}", p.display()),
            )
        })
        .and_then(|t| {
            serde_json::from_str(&t).map_err(|e| {
                CaseError::new(
                    CaseErrorKind::Usage,
                    format!("{} is not valid JSON: {e}", p.display()),
                )
            })
        })?;
    if v["schema"] != case::SCHEMA_CASE {
        return Err(CaseError::new(
            CaseErrorKind::Usage,
            format!(
                "{} has schema {}; this tool reads {} only",
                p.display(),
                v["schema"],
                case::SCHEMA_CASE
            ),
        ));
    }
    let case_id = v["case_id"].as_str().unwrap_or_default().to_string();
    if let Some(want) = cfg
        .case_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        && want != case_id
    {
        return Err(CaseError::new(
            CaseErrorKind::Usage,
            format!(
                "the case folder {} belongs to case {case_id}, not {want}",
                dir.display()
            ),
        ));
    }
    let ids = case::parse_evidence_ids(&cfg.evidence_ids)?;
    if !ids.is_empty() {
        let reg = registry_items(dir).map_err(|e| CaseError::new(CaseErrorKind::Usage, e))?;
        let unknown: Vec<&String> = ids
            .iter()
            .filter(|i| !reg.iter().any(|r| &r.evidence_id == *i))
            .collect();
        if !unknown.is_empty() {
            return Err(CaseError::new(
                CaseErrorKind::Usage,
                format!(
                    "evidence id(s) not in the case registry: {}",
                    unknown
                        .iter()
                        .map(|s| s.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ));
        }
    }
    let jurisdiction = match v["jurisdiction"].as_str() {
        Some(j @ ("co" | "fr")) => j.to_string(),
        _ => cfg.jurisdiction.clone(),
    };
    Ok((case_id, jurisdiction))
}

fn registry_items(dir: &Path) -> Result<Vec<case::RegistryItem>, String> {
    let p = without_links(dir, case::REGISTRY_JSON)
        .map_err(|e| format!("{}: {e}", case::REGISTRY_JSON))?;
    if !p.is_file() {
        return Ok(vec![]);
    }
    let v: Value = std::fs::read_to_string(&p)
        .map_err(|e| e.to_string())
        .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
        .map_err(|e| format!("{}: {e}", p.display()))?;
    let mut items: Vec<case::RegistryItem> =
        serde_json::from_value(v["items"].clone()).map_err(|e| format!("{}: {e}", p.display()))?;
    items.sort_by_key(|i| {
        i.evidence_id
            .trim_start_matches('E')
            .parse::<u64>()
            .unwrap_or(0)
    });
    Ok(items)
}

/// Where the run writes, and whether it is linked in the case log.
struct Target {
    log_dir: PathBuf,
    report_dir: PathBuf,
    /// Some when the run is linked in the case log.
    link: Option<(Case, Writer, String, u64, String)>,
    not_extended: Option<String>,
}

fn open_target(cfg: &RunConfig, run_id: &str, case_log_intact: bool) -> Result<Target, CaseError> {
    let dir = &cfg.case_dir;
    if !case_log_intact {
        return Ok(Target {
            log_dir: cfg.out_dir.join("logs").join(run_id),
            report_dir: cfg.out_dir.join("reports").join(run_id),
            link: None,
            not_extended: Some(
                "the case log fails verification: a broken case is never extended".into(),
            ),
        });
    }
    let writer = Writer {
        tool: cfg.tool_name.clone(),
        version: cfg.tool_version.clone(),
        run_id: run_id.to_string(),
        actor: cfg.actor.clone(),
    };
    let case = Case::open(dir)?;
    let run_rel = format!("runs/{}/{}", cfg.tool_name, run_id);
    without_links(dir, &run_rel).map_err(|e| {
        CaseError::new(
            CaseErrorKind::Broken,
            format!("{}: {run_rel}: {e}", dir.display()),
        )
    })?;
    let (seq, head) = case.append(
        &writer,
        "run_started",
        json!({"tool": cfg.tool_name, "version": cfg.tool_version, "run_dir": run_rel, "frontend": cfg.frontend,
               "role": cfg.case_role.name(), "purpose": "verification", "evidence_ids": cfg.evidence_ids,
               "rehash": cfg.rehash}),
    )?;
    let run_dir = dir.join(&run_rel);
    Ok(Target {
        log_dir: run_dir.join("logs"),
        report_dir: run_dir.join("reports"),
        link: Some((case, writer, run_rel, seq, head)),
        not_extended: None,
    })
}

/// Runs the whole-case verification. Events go to `sink`; `cancel` stops after the current chunk (partial
/// reports are still written and the cancellation is audited).
pub fn run(
    cfg: &RunConfig,
    sink: &mut dyn FnMut(&Event),
    cancel: &AtomicBool,
) -> Result<RunSummary, CaseError> {
    let usage = |m: String| CaseError::new(CaseErrorKind::Usage, m);
    validate_selection(&cfg.algorithms).map_err(usage)?;
    if cfg.langs.is_empty() {
        return Err(usage("select at least one report language".into()));
    }
    if cfg.jurisdiction != "co" && cfg.jurisdiction != "fr" {
        return Err(usage(format!(
            "unknown jurisdiction '{}': use co or fr",
            cfg.jurisdiction
        )));
    }
    let (case_id, jurisdiction) = preflight(cfg)?;
    // Read before anything is written: an unreadable bundle stops the run (exit 1).
    let tsa_anchors = cfg
        .tsa_ca
        .as_deref()
        .map(crate::trust::load_ca_bundle)
        .transpose()
        .map_err(|e| CaseError::new(CaseErrorKind::Io, format!("--tsa-ca: {e}")))?;
    let mut cfg = cfg.clone();
    cfg.evidence_ids = case::parse_evidence_ids(&cfg.evidence_ids)?;
    cfg.jurisdiction = jurisdiction;
    let dir = cfg.case_dir.clone();
    let run_id = new_run_id();

    // Snapshot of the case as found, before the hub appends anything.
    let case_log_path = dir.join(CASE_LOG);
    let case_entries = checks::read_entries(&case_log_path);
    let case_log_bytes = without_links(&dir, CASE_LOG)
        .ok()
        .and_then(|p| std::fs::read(p).ok());
    let case_log_intact = checks::log_and_registry(&dir).is_ok();
    // What `verify-case` says of the case as found: no verdict of this run may be better.
    let case_problems = case::verify_case_with(&dir, tsa_anchors.as_deref()).problems;
    let runs = checks::runs_of_case(&dir, &case_entries);
    let registry = registry_items(&dir);

    let target = open_target(&cfg, &run_id, case_log_intact)?;
    let result = pipeline(
        &cfg,
        sink,
        cancel,
        &run_id,
        &target,
        &case_id,
        &case_entries,
        case_log_bytes.as_deref(),
        &runs,
        &case_problems,
        registry,
        tsa_anchors.as_deref(),
    );
    if let Some((case, writer, run_rel, _, _)) = &target.link {
        finish_case(case, writer, run_rel, &cfg, &target.log_dir, &result, sink);
    }
    result.map_err(|e| CaseError::new(CaseErrorKind::Io, e))
}

/// run_finished in the case log (also after a cancel or a failure), with the run's final audit head.
fn finish_case(
    case: &Case,
    writer: &Writer,
    run_rel: &str,
    cfg: &RunConfig,
    log_dir: &Path,
    result: &Result<RunSummary, String>,
    sink: &mut dyn FnMut(&Event),
) {
    let heads = crate::audit::heads(&log_dir.join("audit.jsonl"));
    let (entries, head) = heads
        .iter()
        .next_back()
        .map(|(s, h)| (*s, json!(h)))
        .unwrap_or((0, Value::Null));
    let details = match result {
        Ok(s) => json!({
            "tool": cfg.tool_name, "version": cfg.tool_version, "run_dir": run_rel,
            "status": if s.cancelled { "cancelled" } else { "completed" },
            "audit_head": head, "audit_entries": entries,
            "timestamp_status": s.timestamp["status"].as_str().unwrap_or("off"),
            "totals": {"items": s.items, "bytes": s.bytes, "errors": s.errors, "high": s.high, "medium": s.medium,
                       "low": s.low, "info": s.info},
            "verification": s.case.as_ref().map(|c| json!(c.tally)), "codes": s.codes,
        }),
        Err(e) => json!({
            "tool": cfg.tool_name, "version": cfg.tool_version, "run_dir": run_rel, "status": "failed",
            "reason": e, "audit_head": head, "audit_entries": entries, "timestamp_status": "off", "totals": null,
        }),
    };
    if let Err(e) = case.append(writer, "run_finished", details) {
        sink(&Event::Error {
            path: None,
            message: format!("case log: run_finished not recorded: {}", e),
        });
    }
}

/// One planned item: what to check.
enum Plan {
    CaseLog,
    Run(RunRef),
    Evidence(case::RegistryItem),
}

#[allow(clippy::too_many_arguments)]
fn pipeline(
    cfg: &RunConfig,
    sink: &mut dyn FnMut(&Event),
    cancel: &AtomicBool,
    run_id: &str,
    target: &Target,
    case_id: &str,
    case_entries: &[Value],
    case_log_bytes: Option<&[u8]>,
    runs: &[RunRef],
    case_problems: &[String],
    registry: Result<Vec<case::RegistryItem>, String>,
    tsa_anchors: Option<&[x509_cert::Certificate]>,
) -> Result<RunSummary, String> {
    let started = Instant::now();
    let started_utc = utc_now();
    let dir = &cfg.case_dir;
    let (log_dir, report_dir) = (&target.log_dir, &target.report_dir);
    let mut log = AuditLog::create(log_dir, run_id, &cfg.actor)
        .map_err(|e| format!("cannot create audit log in {}: {}", log_dir.display(), e))?;
    let io = |e: std::io::Error| format!("audit log write failed: {}", e);

    log.record(
        "run_started",
        None,
        json!({
            "tool": cfg.tool_name, "version": cfg.tool_version, "frontend": cfg.frontend, "verb": "verify",
            "algorithms": cfg.algorithms, "langs": cfg.langs, "case_id": case_id,
            "case_dir": dir.display().to_string(), "rehash": cfg.rehash, "evidence_ids": cfg.evidence_ids,
            "evidence_dirs": cfg.evidence_dirs.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
            "crosscheck": if cfg.crosscheck == CrossCheckMode::Auto { "auto" } else { "off" },
            "add_folders": cfg.add_folders.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
            "tool_overrides": cfg.tool_overrides.iter().map(|(k, v)| (k.clone(), json!(v.display().to_string()))).collect::<serde_json::Map<_, _>>(),
            "jurisdiction": cfg.jurisdiction, "tsa_url": cfg.tsa_url,
            "tsa_ca": cfg.tsa_ca.as_ref().map(|p| p.display().to_string()),
            "tsa_ca_sha256": cfg.tsa_ca.as_ref().and_then(|p| std::fs::read(p).ok()).map(|b| hash_bytes(&b, HashAlgo::Sha256)),
            "sign_cert": cfg.sign_cert.as_ref().map(|p| p.display().to_string()),
            "out_dir": cfg.out_dir.display().to_string(),
        }),
    )
    .map_err(io)?;
    match (&target.link, &target.not_extended) {
        (Some((case, _, run_rel, seq, head)), _) => {
            log.record(
                "case_linked",
                None,
                json!({"case_id": case.case_id, "case_dir": case.dir.display().to_string(), "role": cfg.case_role.name(),
                       "run_dir": run_rel, "case_created": false, "case_log_seq_at_start": seq,
                       "case_log_head_at_start": head, "registry_sha256": case::registry_digest(&case.dir),
                       "registry_csv_sha256": case::registry_csv_digest(&case.dir),
                       "registry_items": case.items.len(), "jurisdiction": case.jurisdiction}),
            )
            .map_err(io)?;
        }
        (None, reason) => {
            log.record(
                "case_not_extended",
                None,
                json!({"case_id": case_id, "case_dir": dir.display().to_string(), "reason": reason,
                       "registry_sha256": case::registry_digest(dir), "registry_csv_sha256": case::registry_csv_digest(dir)}),
            )
            .map_err(io)?;
        }
    }
    for (action, details) in &cfg.preamble {
        log.record(action, None, details.clone()).map_err(io)?;
    }
    let env_json = report::pretty(&crate::env::describe(
        &cfg.tool_name,
        &cfg.tool_version,
        &cfg.frontend,
        &cfg.command_line,
    ));
    let (_, env_digest) =
        report::write_hashed(log_dir, "environment.json", &env_json, &cfg.algorithms)?;
    log.record("environment_recorded", Some("environment.json"), env_digest)
        .map_err(io)?;
    let signer = match &cfg.sign_cert {
        None => None,
        Some(p) => {
            match crate::trust::PdfSigner::load(p, cfg.sign_password.as_deref().unwrap_or("")) {
                Ok(s) => {
                    log.record(
                        "signing_certificate_loaded",
                        Some(&p.display().to_string()),
                        json!({"subject": s.subject, "certificate_sha256": s.fingerprint_sha256}),
                    )
                    .map_err(io)?;
                    Some(std::sync::Arc::new(s))
                }
                Err(e) => {
                    log.record("run_failed", None, json!({"reason": e}))
                        .map_err(io)?;
                    return Err(e);
                }
            }
        }
    };

    // Tools for the cross-check.
    let tools: Vec<ToolInfo> = match (&cfg.tools, cfg.crosscheck) {
        (_, CrossCheckMode::Off) => vec![],
        (Some(t), _) => t.clone(),
        (None, CrossCheckMode::Auto) => tools::discover(
            &tools::DiscoverOptions::from_env(cfg.add_folders.clone()),
            cfg.signature_verifier.0.as_ref(),
        ),
    };
    if cfg.crosscheck == CrossCheckMode::Auto {
        log.record(
            "tools_inventoried",
            None,
            json!({"tools": tools.iter().map(|t| json!({"tool": t.tool, "version": t.version,
                "cli_exe": t.cli_exe.as_ref().map(|p| p.display().to_string()), "cli_sha256": t.cli_sha256,
                "cli_signature": t.cli_signature, "describe_source": t.describe_source})).collect::<Vec<_>>(),
                   "overrides": cfg.tool_overrides.keys().collect::<Vec<_>>()}),
        )
        .map_err(io)?;
    }

    // Plan the items.
    let mut plan: Vec<Plan> = vec![Plan::CaseLog];
    plan.extend(runs.iter().cloned().map(Plan::Run));
    let mut superseded: Vec<(String, String)> = Vec::new();
    if cfg.rehash {
        match &registry {
            Ok(items) => {
                for (i, it) in items.iter().enumerate() {
                    if !cfg.evidence_ids.is_empty() && !cfg.evidence_ids.contains(&it.evidence_id) {
                        continue;
                    }
                    if let Some(later) = items[i + 1..]
                        .iter()
                        .find(|o| case::same_path(&o.path, &it.path))
                    {
                        superseded.push((it.evidence_id.clone(), later.evidence_id.clone()));
                        continue;
                    }
                    plan.push(Plan::Evidence(it.clone()));
                }
            }
            Err(e) => {
                log.record("error", None, json!({"stage": "registry", "message": e}))
                    .map_err(io)?;
            }
        }
    }
    for (old, new) in &superseded {
        log.record(
            "evidence_superseded",
            None,
            json!({"evidence_id": old, "superseded_by": new}),
        )
        .map_err(io)?;
    }
    // Whether the item's file may be opened: not a run folder that is refused, nor a registered network path the
    // examiner did not name.
    let opens = |p: &Plan, path: &Path| match p {
        Plan::CaseLog => without_links(dir, CASE_LOG).is_ok(),
        Plan::Run(r) => r.log_dir(dir).is_ok(),
        Plan::Evidence(e) => {
            path != Path::new(&e.path) || checks::may_open(&e.path, &cfg.evidence_dirs)
        }
    };
    let size_of = |p: &Path| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    let mut items: Vec<Item> = Vec::with_capacity(plan.len());
    for (n, p) in plan.iter().enumerate() {
        let index = n as u64 + 1;
        let mut it = match p {
            Plan::CaseLog => Item::new(index, ItemKind::CaseLog, CASE_LOG, dir.join(CASE_LOG)),
            Plan::Run(r) => {
                // A folder that is refused is shown as recorded and never opened (check_run says why).
                let path = r
                    .log_dir(dir)
                    .map(|d| d.join("audit.jsonl"))
                    .unwrap_or_else(|_| PathBuf::from(&r.rel));
                let mut it = Item::new(index, ItemKind::Run, r.rel.clone(), path);
                it.tool = Some(r.tool.clone());
                it.run_id = Some(r.run_id.clone());
                it
            }
            Plan::Evidence(e) => {
                let name = e
                    .path
                    .rsplit(['/', '\\'])
                    .next()
                    .unwrap_or(&e.path)
                    .to_string();
                let path =
                    checks::locate(e, &cfg.evidence_dirs).unwrap_or_else(|| PathBuf::from(&e.path));
                let mut it = Item::new(
                    index,
                    ItemKind::Evidence,
                    format!("{} {}", e.evidence_id, name),
                    path,
                );
                it.evidence_id = Some(e.evidence_id.clone());
                it.intake_utc = Some(e.registered_utc.clone());
                it
            }
        };
        it.size = match p {
            Plan::CaseLog => case_log_bytes.map(|b| b.len() as u64).unwrap_or(0),
            _ if !opens(p, &it.path) => 0,
            _ => size_of(&it.path),
        };
        items.push(it);
    }
    let total_items = items.len() as u64;
    let total_bytes: u64 = items.iter().map(|i| i.size).sum();
    log.record(
        "inputs_resolved",
        None,
        json!({"items": total_items, "bytes": total_bytes, "runs": runs.len(),
               "evidence": items.iter().filter(|i| i.kind == ItemKind::Evidence).count()}),
    )
    .map_err(io)?;
    sink(&Event::RunStarted {
        run_id: run_id.to_string(),
        tool: cfg.tool_name.clone(),
        version: cfg.tool_version.clone(),
        frontend: cfg.frontend.clone(),
        algorithms: cfg.algorithms.clone(),
        langs: cfg.langs.clone(),
        total_items,
        total_bytes,
    });

    let mut tally = Tally {
        registered: registry.as_ref().map(|r| r.len() as u64).unwrap_or(0),
        ..Default::default()
    };
    let mut bytes_before = 0u64;
    let mut errors = 0u64;
    let mut cancelled = false;
    let mut last_progress = Instant::now() - PROGRESS_EVERY;
    let mut done: Vec<Item> = Vec::with_capacity(items.len());
    for (mut it, p) in items.into_iter().zip(plan.iter()) {
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }
        let label = it.label.clone();
        sink(&Event::ItemStarted {
            index: it.index,
            path: it.path.display().to_string(),
            size: it.size,
        });
        it.audit_first_seq = log
            .record("item_started", Some(&label), json!({"index": it.index, "kind": it.kind, "path": it.path.display().to_string(), "size": it.size}))
            .map_err(io)?;

        // Digests: the case log as read at the start; other files streamed (progress + cancel per chunk).
        let algos: Vec<HashAlgo> = match p {
            Plan::Evidence(e) => {
                // At most two digests per read (product rule): first an algorithm the registry holds, so the
                // comparison is always possible (one the examiner selected if there is one), then the examiner's
                // other selections, so the hash register (hashes.csv) has the selected columns filled.
                let in_registry = |a: &HashAlgo| e.hashes.contains_key(a.name());
                let mut a: Vec<HashAlgo> = Vec::new();
                if let Some(x) = cfg.algorithms.iter().find(|x| in_registry(x)) {
                    a.push(*x);
                } else if let Some(x) = HashAlgo::ALL.into_iter().find(|x| in_registry(x)) {
                    a.push(x);
                }
                if !a.is_empty() {
                    for x in &cfg.algorithms {
                        if a.len() < HashAlgo::MAX_SELECTED && !a.contains(x) {
                            a.push(*x);
                        }
                    }
                }
                a
            }
            _ => cfg.algorithms.clone(),
        };
        let mut read_error = None;
        if let (Plan::CaseLog, Some(b)) = (p, case_log_bytes) {
            it.hashes = cfg
                .algorithms
                .iter()
                .map(|a| (*a, hash_bytes(b, *a)))
                .collect();
        } else if opens(p, &it.path) && it.path.is_file() && !algos.is_empty() {
            let index = it.index;
            let mut on_chunk = |n: u64| {
                if last_progress.elapsed() >= PROGRESS_EVERY {
                    last_progress = Instant::now();
                    let elapsed = started.elapsed().as_millis() as u64;
                    sink(&Event::Progress {
                        done: index - 1,
                        total: total_items,
                        bytes_done: bytes_before + n,
                        bytes_total: total_bytes,
                        elapsed_ms: elapsed,
                        eta_ms: eta_ms(elapsed, bytes_before + n, total_bytes),
                    });
                }
                !cancel.load(Ordering::Relaxed)
            };
            // File::open is read-only: nothing in the case is ever opened for writing.
            match std::fs::File::open(&it.path).and_then(|f| hash_reader(f, &algos, &mut on_chunk))
            {
                Ok(Some(o)) => {
                    it.size = o.bytes;
                    it.hashes = o.digests;
                }
                Ok(None) => {
                    log.record("item_cancelled", Some(&label), json!({"index": it.index}))
                        .map_err(io)?;
                    cancelled = true;
                    break;
                }
                Err(e) => read_error = Some(e.to_string()),
            }
        }
        if !it.hashes.is_empty() {
            let hashes: BTreeMap<String, String> = it
                .hashes
                .iter()
                .map(|(a, h)| (a.name().to_string(), h.clone()))
                .collect();
            log.record(
                "item_hashed",
                Some(&label),
                json!({"index": it.index, "bytes_read": it.size, "hashes": hashes}),
            )
            .map_err(io)?;
            sink(&Event::ItemHashed {
                index: it.index,
                path: it.path.display().to_string(),
                hashes,
            });
        }

        match p {
            Plan::CaseLog => {
                checks::check_case_log(dir, case_entries, &mut it);
                checks::add_case_problems(case_problems, runs, None, &mut it);
            }
            Plan::Run(r) => {
                checks::check_run(dir, case_id, r, tsa_anchors, &mut it);
                checks::add_case_problems(case_problems, runs, Some(r), &mut it);
                tally.runs += 1;
                if it.findings.iter().any(|f| f.code == fnd::RUN_LOG_BROKEN) {
                    tally.runs_broken += 1;
                }
                if it
                    .findings
                    .iter()
                    .any(|f| f.code == fnd::RUN_OUTPUT_CHANGED)
                {
                    tally.runs_outputs_changed += 1;
                }
                if it
                    .findings
                    .iter()
                    .any(|f| f.code == fnd::RUN_NOT_IN_CASE_LOG)
                {
                    tally.runs_not_in_case_log += 1;
                }
                if it.findings.iter().any(|f| f.code == fnd::REVIEW_LOG_BROKEN) {
                    tally.reviews_broken += 1;
                }
                if cfg.crosscheck == CrossCheckMode::Auto {
                    let x = crosscheck(cfg, &tools, r, &mut it, &mut log)?;
                    match x.outcome.as_str() {
                        "agrees" => tally.crosscheck_agreed += 1,
                        "disagrees" => tally.crosscheck_disagreed += 1,
                        "unavailable" => tally.crosscheck_unavailable += 1,
                        _ => {}
                    }
                    it.crosscheck = Some(x);
                }
                // Counted after the cross-check: a disagreement withdraws RUN_LOG_INTACT.
                if it.findings.iter().any(|f| f.code == fnd::RUN_LOG_INTACT) {
                    tally.runs_intact += 1;
                }
            }
            Plan::Evidence(e) => {
                tally.evidence_checked += 1;
                it.fact("fact_registered_path", e.path.clone());
                if let Some(err) = &read_error {
                    errors += 1;
                    it.error = Some(err.clone());
                    checks::missing_evidence(e, &format!("cannot be read ({err})"), &mut it);
                    tally.evidence_missing += 1;
                } else if it.hashes.is_empty() {
                    let reason = if algos.is_empty() {
                        "the registry holds no supported algorithm for it".to_string()
                    } else if !opens(p, &it.path) {
                        "registered on a network or device path, not opened by itself: give its folder with \
                         --evidence-dir if you trust that location"
                            .to_string()
                    } else if cfg.evidence_dirs.is_empty() {
                        "not found at its registered path".to_string()
                    } else {
                        "not found at its registered path nor in the --evidence-dir folders"
                            .to_string()
                    };
                    checks::missing_evidence(e, &reason, &mut it);
                    tally.evidence_missing += 1;
                } else {
                    it.fact("fact_located_at", it.path.display().to_string());
                    let digests = it.hashes.clone();
                    if checks::compare_evidence(e, &digests, &mut it) {
                        tally.evidence_matched += 1;
                    } else {
                        tally.evidence_mismatched += 1;
                    }
                }
            }
        }
        if let (Some(err), false) = (&read_error, matches!(p, Plan::Evidence(_))) {
            errors += 1;
            it.error = Some(err.clone());
            it.fact("fact_problem", format!("cannot be read: {err}"));
        }
        let codes: Vec<String> = it.findings.iter().map(|f| f.code.clone()).collect();
        it.audit_last_seq = log
            .record(
                "item_verified",
                Some(&label),
                json!({"index": it.index, "kind": it.kind, "findings": it.findings, "verdict": it.verdict,
                       "facts": it.facts.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(), "status": it.status()}),
            )
            .map_err(io)?;
        sink(&Event::ItemFinished {
            index: it.index,
            path: it.path.display().to_string(),
            evidence_id: match p {
                Plan::Evidence(e) => Some(e.evidence_id.clone()),
                _ => None,
            },
            status: it.status().into(),
            findings: codes,
        });
        bytes_before += it.size;
        let elapsed = started.elapsed().as_millis() as u64;
        sink(&Event::Progress {
            done: it.index,
            total: total_items,
            bytes_done: bytes_before,
            bytes_total: total_bytes,
            elapsed_ms: elapsed,
            eta_ms: eta_ms(elapsed, bytes_before, total_bytes),
        });
        done.push(it);
    }
    let results = done;
    if cancelled {
        log.record(
            "run_cancelled",
            None,
            json!({"processed": results.len(), "of": total_items}),
        )
        .map_err(io)?;
        sink(&Event::Cancelled {
            done: results.len() as u64,
            elapsed_ms: started.elapsed().as_millis() as u64,
        });
    }

    // hashes.csv: the hash register of every file the hub read.
    let mut csv = format!(
        "index,path,size,{},status,error\n",
        cfg.algorithms
            .iter()
            .map(|a| a.name())
            .collect::<Vec<_>>()
            .join(",")
    );
    for r in &results {
        let hashes: Vec<String> = cfg
            .algorithms
            .iter()
            .map(|a| {
                r.hashes
                    .iter()
                    .find(|(x, _)| x == a)
                    .map(|(_, h)| h.clone())
                    .unwrap_or_default()
            })
            .collect();
        csv.push_str(&format!(
            "{},{},{},{},{},{}\n",
            r.index,
            csv_field(&r.path.display().to_string()),
            r.size,
            hashes.join(","),
            r.status(),
            csv_field(r.error.as_deref().unwrap_or(""))
        ));
    }
    let (_, csv_digest) =
        report::write_hashed(log_dir, "hashes.csv", csv.as_bytes(), &cfg.algorithms)?;
    log.record("hash_register_written", Some("hashes.csv"), csv_digest)
        .map_err(io)?;

    // Reports.
    let case_info = CaseInfo {
        case_id: case_id.to_string(),
        role: cfg.case_role.name().into(),
        dir: dir.display().to_string(),
        linked: target.link.is_some(),
        tally,
    };
    let mut info = RunInfo {
        tool_name: cfg.tool_name.clone(),
        tool_version: cfg.tool_version.clone(),
        run_id: run_id.to_string(),
        case_id: Some(case_id.to_string()),
        actor: cfg.actor.clone(),
        frontend: cfg.frontend.clone(),
        algorithms: cfg.algorithms.clone(),
        langs: cfg.langs.clone(),
        started_utc,
        finished_utc: utc_now(),
        elapsed_ms: started.elapsed().as_millis() as u64,
        cancelled,
        jurisdiction: cfg.jurisdiction.clone(),
        signer,
        timestamp: json!({"status": "off"}),
        case: Some(case_info),
    };
    let log_dir_s = log_dir.display().to_string();
    for r in &results {
        let audit = AuditRef {
            head: log.head().to_string(),
            entries: log.entries(),
            log_dir: log_dir_s.clone(),
        };
        let d = report_dir.join("items").join(r.folder());
        let files = report::write_item_reports(&d, &info, r, &audit)?;
        log.record(
            "item_reports_written",
            Some(&r.label),
            json!({"folder": format!("items/{}", r.folder()), "files": files}),
        )
        .map_err(io)?;
    }
    if !results.is_empty() {
        sink(&Event::ReportWritten {
            kind: "items".into(),
            path: report_dir.join("items").display().to_string(),
        });
    }
    let totals = RunTotals {
        items: results.len() as u64,
        bytes: results.iter().map(|r| r.size).sum(),
        errors,
    };
    if let Some(url) = &cfg.tsa_url {
        match crate::trust::timestamp_head(log_dir, log.entries(), log.head(), url) {
            Ok(ts) => {
                log.record("timestamp_obtained", Some(&ts.file), ts.to_json())
                    .map_err(io)?;
                let mut v = ts.to_json();
                v["status"] = json!("ok");
                info.timestamp = v;
            }
            Err(e) => {
                log.record("timestamp_pending", None, json!({"tsa": url, "reason": e, "covers_seq": log.entries(), "head": log.head()}))
                    .map_err(io)?;
                info.timestamp = json!({"status": "pending", "tsa": url, "reason": e});
            }
        }
        sink(&Event::Timestamp {
            status: info.timestamp["status"].as_str().unwrap_or_default().into(),
            tsa: url.clone(),
            gen_time: info.timestamp["gen_time"].as_str().map(String::from),
            reason: info.timestamp["reason"].as_str().map(String::from),
        });
    }
    let audit = AuditRef {
        head: log.head().to_string(),
        entries: log.entries(),
        log_dir: log_dir_s,
    };
    let files = report::write_statistics(report_dir, &info, &results, &totals, &audit)?;
    log.record("statistics_report_written", None, json!({"files": files}))
        .map_err(io)?;
    sink(&Event::ReportWritten {
        kind: "statistics".into(),
        path: report_dir
            .join(format!("statistics.{}.html", cfg.langs[0]))
            .display()
            .to_string(),
    });

    let mut sev: BTreeMap<Severity, u64> = BTreeMap::new();
    let mut codes: Vec<String> = Vec::new();
    for f in results.iter().flat_map(|r| &r.findings) {
        *sev.entry(f.severity).or_default() += 1;
        if !codes.contains(&f.code) {
            codes.push(f.code.clone());
        }
    }
    codes.sort();
    let get = |s: Severity| sev.get(&s).copied().unwrap_or(0);
    let summary = RunSummary {
        run_id: run_id.to_string(),
        items: totals.items,
        bytes: totals.bytes,
        errors,
        elapsed_ms: started.elapsed().as_millis() as u64,
        high: get(Severity::High),
        medium: get(Severity::Medium),
        low: get(Severity::Low),
        info: get(Severity::Info),
        cancelled,
        report_dir: report_dir.clone(),
        log_dir: log_dir.clone(),
        audit_head: String::new(),
        timestamp: info.timestamp.clone(),
        case: info.case.clone(),
        codes,
    };
    log.record("run_finished", None, json!({"items": summary.items, "bytes": summary.bytes, "errors": errors,
        "elapsed_ms": summary.elapsed_ms, "high": summary.high, "medium": summary.medium, "low": summary.low,
        "info": summary.info, "cancelled": cancelled, "codes": summary.codes}))
        .map_err(io)?;
    sink(&Event::RunFinished {
        items: summary.items,
        bytes: summary.bytes,
        errors,
        elapsed_ms: summary.elapsed_ms,
        high: summary.high,
        medium: summary.medium,
        low: summary.low,
        info: summary.info,
        report_dir: report_dir.display().to_string(),
        log_dir: log_dir.display().to_string(),
        cancelled,
    });
    Ok(RunSummary {
        audit_head: log.head().to_string(),
        ..summary
    })
}

/// Asks the run's own tool for its verify-log verdict and compares it with the hub's.
fn crosscheck(
    cfg: &RunConfig,
    tools: &[ToolInfo],
    run: &RunRef,
    it: &mut Item,
    log: &mut AuditLog,
) -> Result<CrossCheck, String> {
    let io = |e: std::io::Error| format!("audit log write failed: {}", e);
    let mut x = CrossCheck {
        tool: run.tool.clone(),
        exe: None,
        exe_sha256: None,
        outcome: "unavailable".into(),
        exit_code: None,
        reason: None,
    };
    let unavailable = |it: &mut Item, x: &mut CrossCheck, reason: String| {
        it.findings.push(
            Finding::of(fnd::CROSSCHECK_UNAVAILABLE)
                .with("tool", run.tool.clone())
                .with("run", run.rel.clone())
                .with("reason", reason.clone()),
        );
        x.reason = Some(reason);
    };
    let hub = it.verdict.unwrap_or(Verdict::NotVerifiable);
    if run.tool == cfg.tool_name {
        x.outcome = "skipped".into();
        x.reason = Some("a run of RV Hub itself: the hub's verdict is the tool's".into());
        it.fact("fact_crosscheck", "skipped (RV Hub's own run)");
        return Ok(x);
    }
    // Version of the executable that answers (None for --tool-exe, or when discovery could not tell).
    let mut exe_version: Option<String> = None;
    // The discovered tool whose CLI answers (None for --tool-exe): it is re-checked against discovery below.
    let mut discovered: Option<&ToolInfo> = None;
    let exe = if let Some(p) = cfg.tool_overrides.get(&run.tool) {
        Some(p.clone())
    } else {
        let found: Vec<&ToolInfo> = tools
            .iter()
            .filter(|t| t.tool == run.tool && t.cli_exe.is_some())
            .collect();
        match found.iter().find(|t| t.cli_signature.is_rakvor()) {
            Some(t) => {
                exe_version = t.version.clone();
                discovered = Some(t);
                t.cli_exe.clone()
            }
            None => {
                let why = match found.first() {
                    None => format!("{} is not installed on this workstation", run.tool),
                    Some(t) => format!(
                        "{} is not Rakvor-signed ({})",
                        run.tool,
                        t.cli_signature.key()
                    ),
                };
                unavailable(it, &mut x, why.clone());
                it.fact("fact_crosscheck", format!("not done: {why}"));
                log.record(
                    "crosscheck",
                    Some(&run.rel),
                    json!({"tool": run.tool, "outcome": "unavailable", "reason": why}),
                )
                .map_err(io)?;
                return Ok(x);
            }
        }
    };
    let exe = exe.unwrap_or_default();
    x.exe = Some(exe.display().to_string());
    x.exe_sha256 = tools::sha256_of(&exe);
    if hub == Verdict::NotVerifiable {
        let why = match run.log_dir(&cfg.case_dir) {
            Err(e) => format!("the run's folder was not opened: {e}"),
            Ok(_) => "the run's log folder is missing: nothing to verify".to_string(),
        };
        unavailable(it, &mut x, why.clone());
        it.fact("fact_crosscheck", format!("not done: {why}"));
        log.record(
            "crosscheck",
            Some(&run.rel),
            json!({"tool": run.tool, "exe": x.exe, "outcome": "unavailable", "reason": why}),
        )
        .map_err(io)?;
        return Ok(x);
    }
    // A discovered executable is checked again, as the launcher does: opened (on Windows locked against writes,
    // renames and deletes until it has run), re-hashed and compared with the hash taken at discovery, its
    // signature re-checked, and re-hashed at its path just before the start. The GUI passes tools discovered
    // earlier, so the file may have been replaced since.
    let mut held = None;
    if let Some(t) = discovered {
        let checked = (|| -> Result<crate::launch::Locked, String> {
            let lock = crate::launch::lock_exe(&exe)
                .map_err(|e| format!("cannot open {}: {e}", exe.display()))?;
            let actual = lock
                .sha256()
                .ok_or_else(|| format!("cannot read {}", exe.display()))?;
            x.exe_sha256 = Some(actual.clone());
            match &t.cli_sha256 {
                Some(e) if e.eq_ignore_ascii_case(&actual) => {}
                Some(e) => {
                    return Err(format!(
                        "its SHA-256 is now {actual}, at discovery it was {e}"
                    ));
                }
                None => return Err("no SHA-256 was recorded for it at discovery".into()),
            }
            let sig = cfg.signature_verifier.0.verify(&exe);
            if !sig.is_rakvor() {
                return Err(format!("it is no longer Rakvor-signed ({})", sig.key()));
            }
            let now = tools::sha256_of(&exe).unwrap_or_default();
            if !now.eq_ignore_ascii_case(&actual) {
                return Err(format!(
                    "it changed during the checks (SHA-256 {now} at the start)"
                ));
            }
            Ok(lock)
        })();
        match checked {
            Ok(lock) => held = Some(lock),
            Err(why) => {
                let reason = format!(
                    "{} changed since it was discovered: {why}; it was not run",
                    exe.display()
                );
                it.findings.push(
                    Finding::of(fnd::TOOL_CHANGED_SINCE_DISCOVERY)
                        .with("tool", run.tool.clone())
                        .with("run", run.rel.clone())
                        .with("exe", exe.display().to_string())
                        .with("reason", why.clone()),
                );
                x.reason = Some(reason.clone());
                it.fact("fact_crosscheck", format!("not done: {reason}"));
                log.record(
                    "crosscheck",
                    Some(&run.rel),
                    json!({"tool": run.tool, "exe": x.exe, "exe_sha256": x.exe_sha256,
                           "discovered_sha256": t.cli_sha256, "outcome": "unavailable",
                           "changed_since_discovery": true, "reason": reason}),
                )
                .map_err(io)?;
                return Ok(x);
            }
        }
    }
    let log_dir = match run.log_dir(&cfg.case_dir) {
        Ok(d) => d,
        Err(e) => {
            unavailable(it, &mut x, e.clone());
            it.fact("fact_crosscheck", format!("not done: {e}"));
            log.record(
                "crosscheck",
                Some(&run.rel),
                json!({"tool": run.tool, "exe": x.exe, "outcome": "unavailable", "reason": e}),
            )
            .map_err(io)?;
            return Ok(x);
        }
    };
    let args = [
        std::ffi::OsString::from("verify-log"),
        log_dir.clone().into_os_string(),
    ];
    let out = crate::proc::run(&exe, &args, cfg.crosscheck_timeout);
    // Windows: the lock is held until the tool has answered.
    drop(held);
    let (tool_verdict, reason) = match &out {
        Err(e) => (None, Some(format!("cannot start {}: {e}", exe.display()))),
        Ok(o) if o.timed_out => (
            None,
            Some(format!(
                "no answer within {} s",
                cfg.crosscheck_timeout.as_secs()
            )),
        ),
        Ok(o) => match o.code {
            Some(0) => (Some(Verdict::Intact), None),
            Some(3) => (Some(Verdict::Broken), None),
            c => (
                None,
                Some(format!(
                    "verify-log exited with {}",
                    c.map(|c| c.to_string())
                        .unwrap_or_else(|| "a signal".into())
                )),
            ),
        },
    };
    let output = out
        .as_ref()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .take(20)
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    x.exit_code = out.as_ref().ok().and_then(|o| o.code);
    // Recorded outputs that RV Hub found changed (RUN_OUTPUT_CHANGED), and whether the tool's own verify-log
    // re-hashes outputs at all: releases made before outputs.rs print no "outputs:" line. A tool that answers
    // "intact" while RV Hub found a changed output always disagrees, at any level: it is never hidden.
    let changed_outputs: Vec<String> = it
        .findings
        .iter()
        .filter(|f| f.code == fnd::RUN_OUTPUT_CHANGED)
        .filter_map(|f| f.params.get("file").cloned())
        .collect();
    let tool_rehashes_outputs = output
        .lines()
        .any(|l| l.trim_start().starts_with("outputs: "));
    let outputs_note = (!changed_outputs.is_empty() && tool_verdict == Some(Verdict::Intact))
        .then(|| {
            format!(
                "RV Hub found {} recorded output{} changed ({}){}",
                changed_outputs.len(),
                if changed_outputs.len() == 1 { "" } else { "s" },
                changed_outputs.join(", "),
                if tool_rehashes_outputs {
                    ""
                } else {
                    "; this release of the tool does not re-hash the outputs its audit log records (no \"outputs:\" line in its verify-log), so its \"intact\" covers the log only"
                }
            )
        });
    match tool_verdict {
        None => {
            let why = reason.unwrap_or_default();
            unavailable(it, &mut x, why.clone());
            it.fact("fact_crosscheck", format!("not done: {why}"));
        }
        Some(tv) if tv == hub => {
            x.outcome = "agrees".into();
            it.fact(
                "fact_crosscheck",
                format!(
                    "{} verify-log: {} (exit {}), same as RV Hub",
                    run.tool,
                    checks::verdict_word(tv),
                    x.exit_code.unwrap_or(-1)
                ),
            );
        }
        // The tools known to lack the truncation check against the case log (rv-pdfauth, rv-imgauth:
        // tools::VERIFY_LOG_WITHOUT_TRUNCATION) check the chain, the timestamp tokens and the review log: only
        // their verdict is compared at that level. Every other tool gets the full verdict.
        Some(tv)
            if Some(tv) == it.chain_verdict
                && outputs_note.is_none()
                && tools::verify_log_lacks_truncation_check(&run.tool, exe_version.as_deref()) =>
        {
            x.outcome = "agrees".into();
            x.reason = Some("same verdict at chain level; this tool's verify-log does not check truncation against the case log".into());
            it.fact(
                "fact_crosscheck",
                format!(
                    "{} verify-log: {} (exit {}), same as RV Hub's chain-level verdict (RV Hub, with the truncation check against the case log: {}); this tool's verify-log does not check truncation against the case log",
                    run.tool, checks::verdict_word(tv), x.exit_code.unwrap_or(-1), checks::verdict_word(hub)
                ),
            );
        }
        Some(tv) => {
            x.outcome = "disagrees".into();
            x.reason = outputs_note.clone();
            // Two verifiers disagree on this run: it is not reported as intact.
            it.findings.retain(|f| f.code != fnd::RUN_LOG_INTACT);
            let mut d = Finding::of(fnd::TOOL_VERIFY_DISAGREES)
                .with("tool", run.tool.clone())
                .with("run", run.rel.clone())
                .with("hub", checks::verdict_word(hub))
                .with("tool_verdict", checks::verdict_word(tv))
                .with(
                    "exit_code",
                    x.exit_code.map(|c| c.to_string()).unwrap_or_default(),
                );
            if let Some(n) = &outputs_note {
                d = d.with("reason", n.clone());
            }
            it.findings.push(d);
            it.fact(
                "fact_crosscheck",
                format!(
                    "{} verify-log: {} (exit {}), RV Hub: {}{}",
                    run.tool,
                    checks::verdict_word(tv),
                    x.exit_code.unwrap_or(-1),
                    checks::verdict_word(hub),
                    outputs_note
                        .as_deref()
                        .map(|n| format!(": {n}"))
                        .unwrap_or_default()
                ),
            );
        }
    }
    log.record(
        "crosscheck",
        Some(&run.rel),
        json!({"tool": run.tool, "exe": x.exe, "exe_sha256": x.exe_sha256, "args": ["verify-log", log_dir.display().to_string()],
               "exit_code": x.exit_code, "outcome": x.outcome, "reason": x.reason, "hub_verdict": hub,
               "hub_chain_verdict": it.chain_verdict, "exe_version": exe_version,
               "chain_level_only": tools::verify_log_lacks_truncation_check(&run.tool, exe_version.as_deref()),
               "tool_rehashes_outputs": tool_rehashes_outputs, "changed_outputs": changed_outputs,
               "output": output, "override": cfg.tool_overrides.contains_key(&run.tool)}),
    )
    .map_err(io)?;
    Ok(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_copy(dir: &Path) -> PathBuf {
        fn copy(from: &Path, to: &Path) {
            std::fs::create_dir_all(to).unwrap();
            for e in std::fs::read_dir(from).unwrap() {
                let e = e.unwrap();
                if e.path().is_dir() {
                    copy(&e.path(), &to.join(e.file_name()));
                } else {
                    std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
                }
            }
        }
        let case = dir.join("case");
        copy(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sample/case"),
            &case,
        );
        case
    }

    fn cfg(case: &Path, out: &Path) -> RunConfig {
        RunConfig {
            case_dir: case.to_path_buf(),
            crosscheck: CrossCheckMode::Off,
            actor: "tester".into(),
            frontend: "test".into(),
            out_dir: out.to_path_buf(),
            ..Default::default()
        }
    }

    fn case_log(case: &Path) -> Vec<Value> {
        checks::read_entries(&case.join(CASE_LOG))
    }

    #[test]
    fn verify_links_its_run_and_a_cancel_still_closes_it() {
        let d = tempfile::tempdir().unwrap();
        let case = sample_copy(d.path());
        let mut events = vec![];
        let s = run(
            &cfg(&case, &d.path().join("out")),
            &mut |e| events.push(e.clone()),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!((s.high, s.items), (0, 5));
        assert_eq!(s.codes, ["RUN_LOG_INTACT"]);
        assert!(s.log_dir.starts_with(case.join("runs/rv-hub")));
        assert!(matches!(
            events.first(),
            Some(Event::RunStarted { total_items: 5, .. })
        ));
        assert!(matches!(events.last(), Some(Event::RunFinished { .. })));
        let last = case_log(&case).pop().unwrap();
        assert_eq!(
            (last["action"].as_str(), last["details"]["status"].as_str()),
            (Some("run_finished"), Some("completed"))
        );
        assert!(case::verify_case(&case).problems.is_empty());
        let s = run(
            &cfg(&case, &d.path().join("out")),
            &mut |_| {},
            &AtomicBool::new(true),
        )
        .unwrap();
        assert!(s.cancelled && s.items == 0);
        assert_eq!(
            case_log(&case).pop().unwrap()["details"]["status"],
            "cancelled"
        );
        assert!(case::verify_case(&case).problems.is_empty());
    }

    /// Adds a completed rv-timeline run to `case`, laid out as rv-timeline writes it: linked in the case log
    /// (run_started / run_finished), `reports/timeline.jsonl` recorded by a `timeline_written` entry, and a review
    /// log (`ui_timeline_viewed`). Returns the run folder.
    fn add_timeline_run(case: &Path) -> PathBuf {
        let run_id = "20261114T120000Z-71e11e";
        let rel = format!("runs/rv-timeline/{run_id}");
        let w = Writer {
            tool: "rv-timeline".into(),
            version: "0.1.0".into(),
            run_id: run_id.into(),
            actor: "Sample Examiner".into(),
        };
        let c = Case::open(case).unwrap();
        let (seq, head) = c
            .append(
                &w,
                "run_started",
                json!({"tool": "rv-timeline", "version": "0.1.0", "run_dir": rel, "frontend": "cli",
                       "role": "analysis", "evidence_ids": []}),
            )
            .unwrap();
        let dir = case.join(&rel);
        let logs = dir.join("logs");
        let reports = dir.join("reports");
        let mut log = AuditLog::create(&logs, run_id, "Sample Examiner").unwrap();
        log.record(
            "run_started",
            None,
            json!({"tool": "rv-timeline", "version": "0.1.0"}),
        )
        .unwrap();
        log.record(
            "case_linked",
            None,
            json!({"case_id": "SAMPLE-1", "role": "analysis", "run_dir": rel, "case_log_seq_at_start": seq,
                   "case_log_head_at_start": head}),
        )
        .unwrap();
        std::fs::create_dir_all(&reports).unwrap();
        let timeline = b"{\"ts_utc\":\"2026-10-29T11:00:57.077Z\",\"source\":\"case-log\",\"action\":\"case_created\"}\n";
        std::fs::write(reports.join("timeline.jsonl"), timeline).unwrap();
        log.record(
            "timeline_written",
            None,
            json!({"folder": "reports", "files": {"timeline.jsonl": {
                "sha256": hash_bytes(timeline, HashAlgo::Sha256)}}}),
        )
        .unwrap();
        log.record("run_finished", None, json!({"items": 1}))
            .unwrap();
        c.append(
            &w,
            "run_finished",
            json!({"tool": "rv-timeline", "version": "0.1.0", "run_dir": rel, "status": "completed",
                   "audit_entries": log.entries(), "audit_head": log.head(), "timestamp_status": "off"}),
        )
        .unwrap();
        crate::review::append(
            &logs,
            "Sample Examiner",
            "ui_timeline_viewed",
            json!({"events": 1}),
        )
        .unwrap();
        dir
    }

    /// A case with an rv-timeline run: the run is shown like the others, its review log and recorded output are
    /// verified, and an edited reports/timeline.jsonl is a RUN_OUTPUT_CHANGED finding.
    #[test]
    fn a_timeline_run_is_verified_and_its_edited_timeline_is_flagged() {
        let d = tempfile::tempdir().unwrap();
        let case = sample_copy(d.path());
        let catalog = tools::catalog(&[]);
        let before = crate::case_view::read_case(&case);
        assert_eq!(
            crate::suggest::suggest(&before, &catalog)
                .iter()
                .map(|s| s.reason_key.as_str())
                .collect::<Vec<_>>(),
            [crate::suggest::TIMELINE_NOT_BUILT]
        );
        let dir = add_timeline_run(&case);
        assert!(case::verify_case(&case).problems.is_empty());
        let view = crate::case_view::read_case(&case);
        let row = view.runs.iter().find(|r| r.tool == "rv-timeline").unwrap();
        assert_eq!(
            (row.status, row.role.as_deref(), row.folder_present),
            (
                crate::case_view::RunStatus::Completed,
                Some("analysis"),
                true
            )
        );
        // The timeline is newer than every other run: nothing left to suggest.
        assert_eq!(crate::suggest::suggest(&view, &catalog), vec![]);

        let s = run(
            &cfg(&case, &d.path().join("out")),
            &mut |_| {},
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!((s.high, s.items), (0, 6), "{:?}", s.codes);
        assert_eq!(s.codes, ["RUN_LOG_INTACT"]);
        let check = |case: &Path| {
            let entries = checks::read_entries(&case.join(CASE_LOG));
            let r = checks::runs_of_case(case, &entries)
                .into_iter()
                .find(|r| r.tool == "rv-timeline")
                .unwrap();
            let mut it = crate::report::Item::new(
                2,
                crate::report::ItemKind::Run,
                r.rel.clone(),
                r.log_dir(case).unwrap().join("audit.jsonl"),
            );
            checks::check_run(case, "SAMPLE-1", &r, None, &mut it);
            it
        };
        let it = check(&case);
        assert!(
            it.facts
                .iter()
                .any(|(k, v)| k == "fact_review_entries" && v == "1"),
            "{:?}",
            it.facts
        );
        assert_eq!(it.verdict, Some(crate::report::Verdict::Intact));

        // One byte of the timeline changed: the recorded digest no longer matches.
        let t = dir.join("reports/timeline.jsonl");
        let mut b = std::fs::read(&t).unwrap();
        b[2] ^= 0x01;
        std::fs::write(&t, b).unwrap();
        let s = run(
            &cfg(&case, &d.path().join("out")),
            &mut |_| {},
            &AtomicBool::new(false),
        )
        .unwrap();
        assert!(
            s.codes.iter().any(|c| c == fnd::RUN_OUTPUT_CHANGED),
            "{:?}",
            s.codes
        );
        assert_eq!(s.high, 1, "{:?}", s.codes);
        let it = check(&case);
        let changed: Vec<&Finding> = it
            .findings
            .iter()
            .filter(|f| f.code == fnd::RUN_OUTPUT_CHANGED)
            .collect();
        assert_eq!(changed.len(), 1, "{:?}", it.findings);
        assert!(
            changed[0]
                .params
                .get("file")
                .is_some_and(|f| f.ends_with("timeline.jsonl")),
            "{:?}",
            changed[0]
        );
        assert_eq!(it.verdict, Some(crate::report::Verdict::Broken));
    }

    /// `verify` never calls a case intact that `verify-case` calls broken.
    #[test]
    fn verify_reports_every_problem_that_verify_case_reports() {
        type Edit = fn(&Path);
        let cut_the_end: Edit = |case| {
            let p = case.join(CASE_LOG);
            let text = std::fs::read_to_string(&p).unwrap();
            let mut lines: Vec<&str> = text.lines().collect();
            assert!(lines.pop().unwrap().contains("run_finished"));
            std::fs::write(&p, lines.join("\n") + "\n").unwrap();
        };
        let add_a_folder: Edit = |case| {
            std::fs::create_dir_all(case.join("runs").join("rv-pdfauth").join("R9")).unwrap();
        };
        let link_a_tool: Edit = |case| {
            let far = case.with_file_name("far");
            std::fs::create_dir_all(&far).unwrap();
            crate::casepath::tests::link_dir(&far, &case.join("runs").join("rv-other"));
        };
        let link_the_csv: Edit = |case| {
            let (csv, far) = (
                case.join(case::REGISTRY_CSV),
                case.with_file_name("far.csv"),
            );
            std::fs::rename(&csv, &far).unwrap();
            if !crate::casepath::tests::link_file(&far, &csv) {
                std::fs::remove_file(case.join(case::REGISTRY_JSON)).unwrap();
            }
        };
        for (n, edit) in [cut_the_end, add_a_folder, link_a_tool, link_the_csv]
            .into_iter()
            .enumerate()
        {
            let d = tempfile::tempdir().unwrap();
            let case = sample_copy(d.path());
            edit(&case);
            assert!(!case::verify_case(&case).problems.is_empty(), "{n}");
            let c = cfg(&case, &d.path().join("out"));
            let s = run(&c, &mut |_| {}, &AtomicBool::new(false)).unwrap();
            assert!(s.high > 0, "{n}: {:?}", s.codes);
        }
    }

    /// Each problem goes to the item it is about, once, and withdraws "intact" only there.
    #[test]
    fn a_problem_of_the_case_is_stated_once_on_its_item() {
        let run = |id: &str| RunRef {
            tool: "rv-x".into(),
            run_id: id.into(),
            rel: format!("runs/rv-x/{id}"),
            started: Some(json!({})),
            finished: None,
        };
        let runs = [run("R1"), run("R10")];
        let problems = [
            "run R1: it finished, but the case log has no run_finished for it".to_string(),
            "E0001: registered by run R7, which the case log does not announce".to_string(),
        ];
        let count = |r: Option<&RunRef>| {
            let mut it = Item::new(1, ItemKind::Run, "x", PathBuf::new());
            it.findings.push(Finding::of(fnd::RUN_LOG_INTACT));
            checks::add_case_problems(&problems, &runs, r, &mut it);
            checks::add_case_problems(&problems, &runs, r, &mut it);
            it.findings
                .iter()
                .map(|f| f.code.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(count(Some(&runs[0])), ["RUN_LOG_BROKEN"]);
        assert_eq!(count(Some(&runs[1])), ["RUN_LOG_INTACT"]);
        assert_eq!(count(None), ["CASE_LOG_BROKEN"]);
    }

    #[test]
    fn a_broken_case_log_is_never_extended() {
        let d = tempfile::tempdir().unwrap();
        let case = sample_copy(d.path());
        let lp = case.join(CASE_LOG);
        let text = std::fs::read_to_string(&lp).unwrap();
        let broken = text.replacen("\"actor\":\"Examiner PDF\"", "\"actor\":\"Mallory\"", 1);
        assert_ne!(broken, text);
        std::fs::write(&lp, &broken).unwrap();
        let out = d.path().join("out");
        let s = run(&cfg(&case, &out), &mut |_| {}, &AtomicBool::new(false)).unwrap();
        assert!(s.codes.contains(&"CASE_LOG_BROKEN".to_string()) && s.high > 0);
        assert!(s.log_dir.starts_with(out.join("logs")));
        assert!(
            !case.join("runs/rv-hub").exists(),
            "no run folder in a broken case"
        );
        assert_eq!(std::fs::read_to_string(&lp).unwrap(), broken);
        let audit = std::fs::read_to_string(s.log_dir.join("audit.jsonl")).unwrap();
        assert!(audit.contains("\"case_not_extended\""));
        assert!(!s.case.unwrap().linked);
    }

    /// Review P1: an executable replaced after discovery is not run by the cross-check.
    #[cfg(unix)]
    #[test]
    fn a_tool_replaced_since_discovery_is_not_run() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let case = sample_copy(d.path());
        let bin = d.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let exe = bin.join("rv-rsmf");
        let write = |body: &str| {
            std::fs::write(&exe, body).unwrap();
            std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        write("#!/bin/sh\nexit 0\n");
        let tool = ToolInfo {
            tool: "rv-rsmf".into(),
            title: "RV RSMF".into(),
            dir: bin.clone(),
            cli_exe: Some(exe.clone()),
            gui_exe: None,
            cli_sha256: tools::sha256_of(&exe),
            gui_sha256: None,
            sources: vec![],
            version: Some("0.2.0".into()),
            describe: tools::builtin("rv-rsmf").unwrap(),
            describe_source: tools::DescribeSource::Builtin,
            describe_problem: None,
            cli_signature: crate::signature::SignatureStatus::SignedRakvor,
            gui_signature: crate::signature::SignatureStatus::Unsigned,
            warnings: vec![],
        };
        let mut c = cfg(&case, &d.path().join("out"));
        c.crosscheck = CrossCheckMode::Auto;
        c.tools = Some(vec![tool]);
        c.signature_verifier = CrossCheckVerifier::new(crate::signature::StaticVerifier::always(
            crate::signature::SignatureStatus::SignedRakvor,
        ));

        // Unchanged since discovery: the cross-check runs and agrees.
        let s = run(&c, &mut |_| {}, &AtomicBool::new(false)).unwrap();
        assert!(
            !s.codes
                .contains(&fnd::TOOL_CHANGED_SINCE_DISCOVERY.to_string()),
            "{:?}",
            s.codes
        );

        // Replaced after discovery (the GUI keeps the discovered tools): never run.
        let marker = d.path().join("swapped-ran");
        write(&format!(
            "#!/bin/sh\ntouch '{}'\nexit 0\n",
            marker.display()
        ));
        let s = run(&c, &mut |_| {}, &AtomicBool::new(false)).unwrap();
        assert!(!marker.exists(), "the replaced executable was run");
        assert!(
            s.codes
                .contains(&fnd::TOOL_CHANGED_SINCE_DISCOVERY.to_string()),
            "{:?}",
            s.codes
        );
        let audit = std::fs::read_to_string(s.log_dir.join("audit.jsonl")).unwrap();
        let x: Value = audit
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .find(|e| e["action"] == "crosscheck" && e["details"]["tool"] == "rv-rsmf")
            .unwrap();
        assert_eq!(x["details"]["outcome"], "unavailable");
        assert_eq!(x["details"]["changed_since_discovery"], true);
        assert_eq!(
            x["details"]["exe_sha256"].as_str(),
            tools::sha256_of(&exe).as_deref()
        );
    }

    #[test]
    fn preflight_errors_are_usage_errors() {
        let d = tempfile::tempdir().unwrap();
        let mut c = cfg(d.path(), d.path());
        assert_eq!(preflight(&c).unwrap_err().kind, CaseErrorKind::Usage);
        let case = sample_copy(d.path());
        c.case_dir = case;
        assert_eq!(preflight(&c).unwrap().0, "SAMPLE-1");
        c.evidence_ids = vec!["E0099".into()];
        assert!(preflight(&c).unwrap_err().message.contains("E0099"));
        c.evidence_ids = vec![];
        c.case_id = Some("OTHER".into());
        assert_eq!(preflight(&c).unwrap_err().exit_code(), 2);
    }
}
