//! The Verify tab: options of the main verb (whole-case verification), the run's progress and its per-item
//! results. The options changed here are recorded as `ui_*` actions; they become the verification run's audit
//! preamble (as in every Rakvor tool) and are also copied to the hub session log by [`super::HubState`].

use rv_hub_core::findings as fnd;
use rv_hub_core::report::ItemKind;
use rv_hub_core::{
    CrossCheckMode, Event, HashAlgo, RunConfig, TOOL_NAME, TOOL_VERSION, hash, i18n,
    time::human_duration,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// One row of the results table: the case log, a run folder or a re-hashed evidence file.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemLine {
    pub index: u64,
    pub kind: ItemKind,
    /// "case-log.jsonl + …", "rv-pdfauth / <RUN-ID>", or the evidence file with its folder.
    pub label: String,
    /// "running" until finished, then the item verdict: "ok" | "attention" | "problem".
    pub status: String,
    pub findings: Vec<String>,
}

/// Which kind of item `path` (as the core reports it) is, and its label, for a run on `case_dir`.
pub fn classify_item(case_dir: &Path, path: &str) -> (ItemKind, String) {
    let p = Path::new(path);
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string());
    let case_dir = rv_hub_core::case::normalize(case_dir);
    let norm = rv_hub_core::case::normalize(p);
    if norm == case_dir.join(rv_hub_core::case::CASE_LOG) {
        // One item: the log and the two files whose content it records.
        return (
            ItemKind::CaseLog,
            format!("{name} + case.json + registry.json"),
        );
    }
    // <case>/runs/<tool>/<RUN-ID>/logs/audit.jsonl
    if let Ok(rel) = norm.strip_prefix(case_dir.join("runs")) {
        let parts: Vec<String> = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        if parts.len() == 4 && parts[2] == "logs" {
            return (ItemKind::Run, format!("{} / {}", parts[0], parts[1]));
        }
    }
    // With its folder: two evidence files often have the same name.
    let folder = p.parent().and_then(Path::file_name);
    let label = match folder {
        Some(f) => format!("{}/{name}", f.to_string_lossy()),
        None => name,
    };
    (ItemKind::Evidence, label)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    Idle,
    Running,
    Finished,
    Cancelled,
    Failed(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Progress {
    pub done: u64,
    pub total: u64,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub elapsed_ms: u64,
    pub eta_ms: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    pub items: u64,
    pub errors: u64,
    pub high: u64,
    pub medium: u64,
    pub low: u64,
    pub info: u64,
    pub report: PathBuf,
    pub log_dir: PathBuf,
}

pub const LANG_CHOICES: [(&str, &str); 4] = [
    ("en", "English"),
    ("es", "Español"),
    ("fr", "Français"),
    ("all", "All three (EN + ES + FR)"),
];

#[derive(Clone, Debug)]
pub struct GuiState {
    /// Also re-hash the registered evidence (`--rehash`).
    pub rehash: bool,
    /// Where the evidence copies are now (`--evidence-dir`), when not at their registered paths.
    pub evidence_dir: String,
    /// Ask each run's own tool to verify its logs (`--crosscheck auto`).
    pub crosscheck: bool,
    /// CA bundle (`--tsa-ca`, PEM or DER) to validate the TSA certificate chain of every run's timestamp tokens.
    /// Empty: the TSA signature is checked, the chain is not.
    pub tsa_ca: String,
    pub selected: Vec<HashAlgo>,
    pub lang: String,
    pub out_dir: String,
    pub actor: String,
    pub case_id: String,
    pub phase: Phase,
    pub progress: Progress,
    pub current_item: String,
    pub warnings: Vec<String>,
    pub outcome: Option<Outcome>,
    /// User actions recorded before the run; handed to the core as audit preamble entries.
    pub ui_actions: Vec<(String, Value)>,
    /// Interface language (en/es/fr), independent from the report language.
    pub ui_lang: String,
    pub jurisdiction: String,
    pub timestamp: bool,
    pub tsa_url: String,
    pub sign_cert: String,
    /// Kept in memory only; never logged.
    pub sign_password: String,
    /// The case folder to verify (required); the run is written to `<case>/runs/rv-hub/<RUN-ID>`.
    pub case_dir: String,
    /// Finding codes of the last finished verification.
    pub codes: Vec<String>,
    /// Per-item results of the current or last verification.
    pub items: Vec<ItemLine>,
    /// Trusted timestamp of the last run: off | ok | pending.
    pub run_timestamp: String,
    /// The timestamp choice last written to the audit actions (the address field edits `tsa_url` directly).
    pub(super) noted_timestamp: (bool, String),
    /// Until the examiner picks a report language, it follows the interface language.
    pub(super) lang_chosen: bool,
    /// Report language of the last run: `lang` can change while it runs.
    pub(super) run_lang: String,
    /// The last run re-hashed the evidence / asked each run's own tool: the options can change afterwards.
    pub(super) run_rehash: bool,
    pub(super) run_crosscheck: bool,
    /// Items found with a problem in this session. One stays until that same item is verified again without one:
    /// a later run that is cancelled, fails or does not reach it says nothing about it.
    pub(super) known_problems: Vec<KnownProblem>,
    /// Number of the current run, for `known_problems`, and whether it was given a TSA CA bundle.
    pub(super) run_number: u64,
    pub(super) run_tsa_ca: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KnownProblem {
    pub(super) case_dir: String,
    pub(super) path: String,
    pub(super) kind: ItemKind,
    pub(super) label: String,
    /// Registered evidence is recognised by its ID: its copy can move, and two copies can share a name.
    pub(super) evidence_id: Option<String>,
    /// The run that found it: nothing in that same run clears it (an edited registry can repeat an ID).
    run: u64,
    /// What found it. A later run that did not make the same check says nothing about it.
    by_crosscheck: bool,
    with_tsa_ca: bool,
}

/// Case data on one line of the window: a line break in it must not look like a line of the app.
fn one_line(text: &str) -> String {
    text.replace(char::is_control, "?")
}

impl KnownProblem {
    fn is_item(&self, path: &str, evidence_id: Option<&String>) -> bool {
        match (&self.evidence_id, evidence_id) {
            (None, None) => case_key(Path::new(&self.path)) == case_key(Path::new(path)),
            (a, b) => a.as_ref() == b,
        }
    }
}

/// A case folder to compare: Windows folder names ignore letter case.
fn case_key(p: &Path) -> String {
    let p = rv_hub_core::case::normalize(p).display().to_string();
    if cfg!(windows) { p.to_lowercase() } else { p }
}

/// What the whole verification says, from the worst item verdict.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Ok,
    /// Nothing found, but not every item was checked: never shown as a clean result.
    Incomplete,
    /// Nothing found, but some of the checks could not be made: never shown as a clean result.
    Limited,
    Attention,
    Problem,
}

impl Default for GuiState {
    fn default() -> Self {
        GuiState {
            rehash: false,
            evidence_dir: String::new(),
            crosscheck: true,
            tsa_ca: String::new(),
            selected: vec![HashAlgo::Sha256],
            lang: "en".into(),
            out_dir: "rakvor-out".into(),
            actor: rv_hub_core::env::os_user(),
            case_id: String::new(),
            phase: Phase::Idle,
            progress: Progress::default(),
            current_item: String::new(),
            warnings: vec![],
            outcome: None,
            ui_actions: vec![],
            ui_lang: "en".into(),
            jurisdiction: "co".into(),
            timestamp: true,
            tsa_url: rv_hub_core::trust::DEFAULT_TSA.into(),
            sign_cert: String::new(),
            sign_password: String::new(),
            case_dir: String::new(),
            codes: vec![],
            items: vec![],
            run_timestamp: "off".into(),
            noted_timestamp: (true, rv_hub_core::trust::DEFAULT_TSA.into()),
            lang_chosen: false,
            run_lang: "en".into(),
            run_rehash: false,
            run_crosscheck: true,
            known_problems: vec![],
            run_number: 0,
            run_tsa_ca: false,
        }
    }
}

impl GuiState {
    /// Records a user action with the time it happened (written to the audit log when the run starts).
    fn note(&mut self, action: &str, mut details: Value) {
        if let Some(o) = details.as_object_mut() {
            o.insert("at_utc".into(), json!(rv_hub_core::time::utc_now()));
        }
        self.ui_actions.push((action.to_string(), details));
    }

    pub fn is_running(&self) -> bool {
        self.phase == Phase::Running
    }

    /// A checkbox is clickable if it can be unticked (more than one ticked) or ticked (fewer than two ticked).
    pub fn can_toggle(&self, a: HashAlgo) -> bool {
        if self.selected.contains(&a) {
            self.selected.len() > 1
        } else {
            self.selected.len() < HashAlgo::MAX_SELECTED
        }
    }

    pub fn toggle_algo(&mut self, a: HashAlgo) -> Result<(), String> {
        if !self.can_toggle(a) {
            return Err(if self.selected.contains(&a) {
                "At least one hash algorithm is required.".into()
            } else {
                format!(
                    "At most {} hash algorithms can be selected.",
                    HashAlgo::MAX_SELECTED
                )
            });
        }
        if let Some(i) = self.selected.iter().position(|x| *x == a) {
            self.selected.remove(i);
        } else {
            self.selected.push(a);
        }
        self.note(
            "ui_hash_selection_changed",
            json!({"algorithms": self.selected}),
        );
        Ok(())
    }

    pub fn set_lang(&mut self, l: &str) {
        self.lang_chosen = true;
        if self.lang != l {
            self.lang = l.to_string();
            self.note("ui_language_changed", json!({"lang": l}));
        }
    }

    pub fn set_rehash(&mut self, on: bool) {
        if self.rehash != on {
            self.rehash = on;
            self.note("ui_rehash_changed", json!({"rehash": on}));
        }
    }

    pub fn set_crosscheck(&mut self, on: bool) {
        if self.crosscheck != on {
            self.crosscheck = on;
            self.note(
                "ui_crosscheck_changed",
                json!({"crosscheck": if on { "auto" } else { "off" }}),
            );
        }
    }

    pub fn set_evidence_dir(&mut self, path: &str) -> Result<(), String> {
        let path = path.trim().trim_matches('"');
        if !path.is_empty() && !Path::new(path).is_dir() {
            return Err(self.tr("case_not_folder").replace("%{path}", path));
        }
        if self.evidence_dir != path {
            self.evidence_dir = path.to_string();
            self.note(
                "ui_evidence_dir_changed",
                json!({"path": if path.is_empty() { Value::Null } else { json!(path) }}),
            );
        }
        Ok(())
    }

    pub fn set_tsa_ca(&mut self, path: &str) {
        let path = path.trim().trim_matches('"').to_string();
        if self.tsa_ca != path {
            self.tsa_ca = path.clone();
            self.note(
                "ui_tsa_ca_changed",
                json!({"path": if path.is_empty() { Value::Null } else { json!(path) }}),
            );
        }
    }

    /// GUI text in the interface language.
    pub fn tr(&self, key: &str) -> String {
        i18n::catalog(&self.ui_lang).ui(key)
    }

    pub fn set_ui_lang(&mut self, l: &str) {
        if self.ui_lang != l && ["en", "es", "fr"].contains(&l) {
            self.ui_lang = l.to_string();
            self.note("ui_interface_language_changed", json!({"ui_lang": l}));
        }
        self.follow_interface_language();
    }

    /// The reports are in the language of the window until the examiner picks one.
    pub fn follow_interface_language(&mut self) {
        if !self.lang_chosen && self.lang != self.ui_lang {
            self.lang.clone_from(&self.ui_lang);
            self.note(
                "ui_language_changed",
                json!({"lang": self.lang, "follows_interface": true}),
            );
        }
    }

    /// The worst verdict of the finished items and the items that have it; None while there is no result.
    pub fn verdict(&self) -> Option<(Verdict, Vec<&ItemLine>)> {
        let errors = self.outcome.as_ref()?.errors;
        let with = |s: &str| {
            self.items
                .iter()
                .filter(|i| i.status == s)
                .collect::<Vec<_>>()
        };
        let (problems, attention) = (with("problem"), with("attention"));
        Some(if !problems.is_empty() {
            (Verdict::Problem, problems)
        } else if !attention.is_empty() {
            (Verdict::Attention, attention)
        } else if self.phase == Phase::Finished
            && !self.items.is_empty()
            && self.items.iter().all(|i| i.status == "ok")
        {
            if errors > 0 || self.crosscheck_gaps() > 0 || self.rehashed_nothing() {
                (Verdict::Limited, vec![])
            } else {
                (Verdict::Ok, vec![])
            }
        } else {
            (Verdict::Incomplete, with("ok"))
        })
    }

    /// "Problem found in 1 of 5 items: case-log.jsonl"
    pub fn verdict_text(&self) -> Option<(Verdict, String)> {
        let (verdict, items) = self.verdict()?;
        let key = match verdict {
            Verdict::Ok => "result_ok",
            Verdict::Incomplete => "result_incomplete",
            Verdict::Limited => "result_limited",
            Verdict::Attention => "result_attention",
            Verdict::Problem => "result_problem",
        };
        // A cancelled run may not even have started some items.
        let total = if self.phase == Phase::Finished {
            self.items.len() as u64
        } else {
            self.progress.total.max(self.items.len() as u64)
        };
        const NAMED: usize = 5;
        let mut names: Vec<&str> = items.iter().take(NAMED).map(|i| i.label.as_str()).collect();
        if items.len() > NAMED {
            names.push("\u{2026}");
        }
        Some((
            verdict,
            self.tr(key)
                .replace("%{count}", &items.len().to_string())
                .replace("%{total}", &total.to_string())
                .replace("%{items}", &names.join(", ")),
        ))
    }

    /// Runs whose own tool could not be asked.
    fn crosscheck_gaps(&self) -> usize {
        self.items
            .iter()
            .filter(|i| {
                i.findings
                    .iter()
                    .any(|f| f == rv_hub_core::findings::CROSSCHECK_UNAVAILABLE)
            })
            .count()
    }

    /// What the last run did not check, to be read with its verdict.
    pub fn not_checked(&self) -> Vec<String> {
        if self.outcome.is_none() {
            return vec![];
        }
        let mut out = vec![];
        if !self.run_rehash {
            out.push(self.tr("result_no_rehash"));
        } else if self.rehashed_nothing() {
            out.push(self.tr("result_rehash_empty"));
        }
        let gaps = self.crosscheck_gaps();
        if !self.run_crosscheck {
            out.push(self.tr("result_no_crosscheck"));
        } else if gaps > 0 {
            out.push(
                self.tr("result_crosscheck_gaps")
                    .replace("%{count}", &gaps.to_string()),
            );
        }
        out
    }

    /// The run was asked to re-hash, but no evidence file was reached (nothing registered, or no usable registry).
    fn rehashed_nothing(&self) -> bool {
        self.run_rehash && !self.items.iter().any(|i| i.kind == ItemKind::Evidence)
    }

    /// "High 1 \u{00B7} Medium 3 \u{00B7} Low 0 \u{00B7} Informational 1"
    pub fn severity_text(&self, o: &Outcome) -> String {
        let c = i18n::catalog(&self.ui_lang);
        [
            ("high", o.high),
            ("medium", o.medium),
            ("low", o.low),
            ("info", o.info),
        ]
        .map(|(k, n)| format!("{} {}", c.severity(k), n))
        .join(" \u{00B7} ")
    }

    /// The folder of the last run, and whether it is inside the verified case. A case whose log is broken is
    /// not written to: its run goes to the output folder.
    pub fn run_folder(&self) -> Option<(PathBuf, bool)> {
        let logs = &self.outcome.as_ref()?.log_dir;
        let logs = std::path::absolute(logs).unwrap_or_else(|_| logs.clone());
        let case = Path::new(self.case_dir.trim());
        let case = std::path::absolute(case).unwrap_or_else(|_| case.to_path_buf());
        let case = rv_hub_core::case::normalize(&case);
        let inside = rv_hub_core::case::normalize(&logs).starts_with(&case);
        // <case>/runs/rv-hub/<RUN-ID>/logs, or <out>/logs/<RUN-ID> beside <out>/reports/<RUN-ID>.
        let folder = if logs.file_name().is_some_and(|n| n == "logs") {
            logs.parent().map(Path::to_path_buf).unwrap_or(logs)
        } else {
            logs
        };
        Some((folder, inside))
    }

    fn known_in<'a>(&'a self, case_dir: &Path) -> impl Iterator<Item = &'a KnownProblem> {
        let case_dir = case_key(case_dir);
        self.known_problems
            .iter()
            .filter(move |k| k.case_dir == case_dir)
    }

    /// The items of the case in `case_dir` whose last verification found a problem.
    pub fn problems_in(&self, case_dir: &Path) -> Vec<String> {
        self.known_in(case_dir).map(|k| k.label.clone()).collect()
    }

    /// The last verification of this run, in the case in `case_dir`, found a problem.
    pub fn run_has_problem(&self, case_dir: &Path, tool: &str, run_id: &str) -> bool {
        let label = format!("{tool} / {run_id}");
        self.known_in(case_dir)
            .any(|k| k.kind == ItemKind::Run && k.label == label)
    }

    pub fn set_jurisdiction(&mut self, j: &str) {
        if self.jurisdiction != j && (j == "co" || j == "fr") {
            self.jurisdiction = j.to_string();
            self.note("ui_jurisdiction_changed", json!({"jurisdiction": j}));
        }
    }

    pub fn set_timestamp(&mut self, on: bool, url: &str) {
        let url = url.trim().to_string();
        self.timestamp = on;
        self.tsa_url = url.clone();
        if self.noted_timestamp != (on, url.clone()) {
            self.noted_timestamp = (on, url.clone());
            self.note(
                "ui_timestamp_changed",
                json!({"enabled": on, "tsa_url": url}),
            );
        }
    }

    pub fn set_sign_cert(&mut self, path: &str) {
        let path = path.trim().trim_matches('"').to_string();
        if self.sign_cert != path {
            self.sign_cert = path.clone();
            self.note(
                "ui_signing_certificate_changed",
                json!({"path": if path.is_empty() { Value::Null } else { json!(path) }}),
            );
        }
    }

    /// Rule: the run is always written to `<case>/runs/rv-hub/<RUN-ID>` (or to the output folder when the case log
    /// is broken and must not be extended).
    pub fn set_case_dir(&mut self, path: &str) {
        let path = path.trim().trim_matches('"').to_string();
        if self.case_dir != path {
            self.case_dir = path.clone();
            self.clear_run();
            self.note(
                "ui_case_dir_changed",
                json!({"path": if path.is_empty() { Value::Null } else { json!(path) }}),
            );
        }
    }

    /// Where the run will be written.
    pub fn out_dir_display(&self) -> String {
        if self.case_dir.trim().is_empty() {
            "\u{2014}".into()
        } else {
            PathBuf::from(self.case_dir.trim())
                .join("runs")
                .join(TOOL_NAME)
                .join("<RUN-ID>")
                .display()
                .to_string()
        }
    }

    pub fn can_start(&self) -> bool {
        !self.is_running() && !self.case_dir.trim().is_empty()
    }

    /// Builds the run configuration; the recorded UI actions become audit preamble entries.
    pub fn to_config(&self) -> Result<RunConfig, String> {
        if self.case_dir.trim().is_empty() {
            return Err("Choose the case folder to verify.".into());
        }
        hash::validate_selection(&self.selected)?;
        let langs = i18n::parse_langs(&self.lang)?;
        if !self.sign_cert.is_empty() && !std::path::Path::new(&self.sign_cert).is_file() {
            return Err(format!("Signing certificate not found: {}", self.sign_cert));
        }
        if !self.tsa_ca.is_empty() {
            if !std::path::Path::new(&self.tsa_ca).is_file() {
                return Err(format!("TSA CA bundle not found: {}", self.tsa_ca));
            }
            // Read now, so an unreadable bundle is reported before the run starts (the CLI exits 1 for it).
            rv_hub_core::trust::load_ca_bundle(std::path::Path::new(&self.tsa_ca))
                .map_err(|e| format!("TSA CA bundle: {e}"))?;
        }
        let case_id = Some(self.case_id.trim().to_string()).filter(|s| !s.is_empty());
        let mut preamble = self.ui_actions.clone();
        preamble.push(("ui_start_clicked".into(), json!({"algorithms": self.selected, "lang": self.lang, "rehash": self.rehash,
            "crosscheck": self.crosscheck, "evidence_dir": self.evidence_dir, "tsa_ca": self.tsa_ca, "jurisdiction": self.jurisdiction,
            "timestamp": self.timestamp, "pdf_signing": !self.sign_cert.is_empty(), "case_dir": self.case_dir.trim(),
            "at_utc": rv_hub_core::time::utc_now()})));
        let settings = vec![
            format!("{} (gui) verify", TOOL_NAME),
            format!("case_dir={}", self.case_dir.trim()),
            format!("rehash={}", self.rehash),
            format!(
                "evidence_dir={}",
                if self.evidence_dir.is_empty() {
                    "none"
                } else {
                    self.evidence_dir.as_str()
                }
            ),
            format!(
                "crosscheck={}",
                if self.crosscheck { "auto" } else { "off" }
            ),
            format!(
                "tsa_ca={}",
                if self.tsa_ca.is_empty() {
                    "none"
                } else {
                    self.tsa_ca.as_str()
                }
            ),
            format!(
                "hash={}",
                self.selected
                    .iter()
                    .map(|a| a.name())
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            format!("lang={}", self.lang),
            format!("out={}", self.out_dir.trim()),
            format!("jurisdiction={}", self.jurisdiction),
            format!(
                "tsa={}",
                if self.timestamp {
                    self.tsa_url.as_str()
                } else {
                    "off"
                }
            ),
            format!(
                "sign_cert={}",
                if self.sign_cert.is_empty() {
                    "none"
                } else {
                    self.sign_cert.as_str()
                }
            ),
        ];
        let cfg = RunConfig {
            case_dir: PathBuf::from(self.case_dir.trim()),
            rehash: self.rehash,
            // The stored value is the one set_evidence_dir normalised and checked: use it unchanged.
            evidence_dirs: if self.evidence_dir.is_empty() {
                vec![]
            } else {
                vec![PathBuf::from(&self.evidence_dir)]
            },
            crosscheck: if self.crosscheck {
                CrossCheckMode::Auto
            } else {
                CrossCheckMode::Off
            },
            algorithms: self.selected.clone(),
            out_dir: PathBuf::from(self.out_dir.trim()),
            langs,
            actor: if self.actor.trim().is_empty() {
                rv_hub_core::env::os_user()
            } else {
                self.actor.trim().to_string()
            },
            case_id,
            frontend: "gui".into(),
            preamble,
            command_line: settings,
            tool_name: TOOL_NAME.into(),
            tool_version: TOOL_VERSION.into(),
            jurisdiction: self.jurisdiction.clone(),
            tsa_url: if self.timestamp {
                Some(self.tsa_url.clone())
            } else {
                None
            },
            tsa_ca: if self.tsa_ca.is_empty() {
                None
            } else {
                Some(PathBuf::from(&self.tsa_ca))
            },
            sign_cert: if self.sign_cert.is_empty() {
                None
            } else {
                Some(PathBuf::from(&self.sign_cert))
            },
            sign_password: if self.sign_password.is_empty() {
                None
            } else {
                Some(self.sign_password.clone())
            },
            ..Default::default()
        };
        rv_hub_core::run::preflight(&cfg).map_err(|e| e.message)?;
        Ok(cfg)
    }

    /// Forgets the last run: its verdicts must never be shown under another case.
    pub fn clear_run(&mut self) {
        self.phase = Phase::Idle;
        self.progress = Progress::default();
        self.current_item.clear();
        self.warnings.clear();
        self.outcome = None;
        self.codes.clear();
        self.items.clear();
    }

    pub fn start(&mut self) {
        self.run_lang.clone_from(&self.lang);
        self.run_rehash = self.rehash;
        self.run_crosscheck = self.crosscheck;
        self.run_number += 1;
        self.run_tsa_ca = !self.tsa_ca.is_empty();
        self.phase = Phase::Running;
        self.progress = Progress::default();
        self.current_item.clear();
        self.warnings.clear();
        self.outcome = None;
        self.codes.clear();
        self.items.clear();
        self.run_timestamp = "off".into();
        // Recorded actions now belong to this run's audit log.
        self.ui_actions.clear();
    }

    pub fn apply(&mut self, e: &Event) {
        match e {
            Event::RunStarted {
                total_items,
                total_bytes,
                ..
            } => {
                self.progress.total = *total_items;
                self.progress.bytes_total = *total_bytes;
            }
            Event::ItemStarted { index, path, .. } => {
                self.current_item = path.clone();
                let (kind, label) = classify_item(Path::new(self.case_dir.trim()), path);
                self.items.retain(|i| i.index != *index);
                self.items.push(ItemLine {
                    index: *index,
                    kind,
                    label,
                    status: "running".into(),
                    findings: vec![],
                });
            }
            Event::ItemFinished {
                index,
                path,
                evidence_id,
                status,
                findings,
            } => {
                let (kind, mut label) = classify_item(Path::new(self.case_dir.trim()), path);
                if let Some(id) = evidence_id {
                    label = format!("{id}  {label}");
                }
                let label = one_line(&label);
                let case_dir = case_key(Path::new(self.case_dir.trim()));
                let found = |code: &str| findings.iter().any(|f| f == code);
                let crosschecked = self.run_crosscheck
                    && !found(fnd::CROSSCHECK_UNAVAILABLE)
                    && !found(fnd::TOOL_CHANGED_SINCE_DISCOVERY);
                let mut known = KnownProblem {
                    run: self.run_number,
                    by_crosscheck: found(fnd::TOOL_VERIFY_DISAGREES),
                    with_tsa_ca: self.run_tsa_ca,
                    case_dir,
                    path: path.clone(),
                    kind,
                    label: label.clone(),
                    evidence_id: evidence_id.clone(),
                };
                let (run, with_tsa_ca) = (self.run_number, self.run_tsa_ca);
                self.known_problems.retain(|k| {
                    if k.case_dir != known.case_dir || !k.is_item(path, evidence_id.as_ref()) {
                        return true;
                    }
                    if status == "problem" {
                        // Replaced by the new mark, which keeps what the old one asks for.
                        known.by_crosscheck |= k.by_crosscheck && !crosschecked;
                        known.with_tsa_ca |= k.with_tsa_ca;
                        return false;
                    }
                    k.run == run
                        || (k.by_crosscheck && !crosschecked)
                        || (k.with_tsa_ca && !with_tsa_ca)
                });
                if status == "problem" {
                    self.known_problems.push(known);
                }
                match self.items.iter_mut().find(|i| i.index == *index) {
                    Some(i) => {
                        i.label = label;
                        i.status = status.clone();
                        i.findings = findings.clone();
                    }
                    None => {
                        self.items.push(ItemLine {
                            index: *index,
                            kind,
                            label,
                            status: status.clone(),
                            findings: findings.clone(),
                        });
                    }
                }
                for f in findings {
                    if !self.codes.contains(f) {
                        self.codes.push(f.clone());
                    }
                }
                self.codes.sort();
            }
            Event::Progress {
                done,
                total,
                bytes_done,
                bytes_total,
                elapsed_ms,
                eta_ms,
            } => {
                self.progress = Progress {
                    done: *done,
                    total: *total,
                    bytes_done: *bytes_done,
                    bytes_total: *bytes_total,
                    elapsed_ms: *elapsed_ms,
                    eta_ms: *eta_ms,
                };
            }
            Event::Error { path, message } => {
                self.warnings
                    .push(format!("{}: {}", path.as_deref().unwrap_or("-"), message))
            }
            Event::Timestamp { status, .. } => self.run_timestamp = status.clone(),
            Event::RunFinished {
                items,
                errors,
                high,
                medium,
                low,
                info,
                report_dir,
                log_dir,
                cancelled,
                elapsed_ms,
                ..
            } => {
                self.progress.elapsed_ms = *elapsed_ms;
                self.progress.eta_ms = None;
                let lang = if self.run_lang == "all" {
                    "en".to_string()
                } else {
                    self.run_lang.clone()
                };
                self.outcome = Some(Outcome {
                    items: *items,
                    errors: *errors,
                    high: *high,
                    medium: *medium,
                    low: *low,
                    info: *info,
                    report: PathBuf::from(report_dir).join(format!("statistics.{}.html", lang)),
                    log_dir: PathBuf::from(log_dir),
                });
                self.phase = if *cancelled {
                    Phase::Cancelled
                } else {
                    Phase::Finished
                };
                self.current_item.clear();
            }
            _ => {}
        }
    }

    pub fn fail(&mut self, msg: String) {
        self.phase = Phase::Failed(msg);
    }

    /// 0.0..=1.0, by bytes (or by files when every file is empty).
    pub fn fraction(&self) -> f32 {
        let p = &self.progress;
        if p.bytes_total > 0 {
            (p.bytes_done as f64 / p.bytes_total as f64).clamp(0.0, 1.0) as f32
        } else if p.total > 0 {
            (p.done as f64 / p.total as f64) as f32
        } else if matches!(self.phase, Phase::Finished) {
            1.0
        } else {
            0.0
        }
    }

    /// `live_elapsed_ms` is measured by the window clock so the timer keeps moving between events.
    pub fn timing_text(&self, live_elapsed_ms: Option<u64>) -> String {
        let elapsed = live_elapsed_ms
            .unwrap_or(self.progress.elapsed_ms)
            .max(self.progress.elapsed_ms);
        let eta = match self.progress.eta_ms {
            Some(ms) if self.is_running() => human_duration(ms),
            _ => "\u{2014}".into(),
        };
        format!(
            "{}: {}   \u{00B7}   {}: {}",
            self.tr("elapsed"),
            human_duration(elapsed),
            self.tr("remaining"),
            eta
        )
    }

    pub fn progress_text(&self) -> String {
        format!(
            "{} / {} {}  \u{00B7}  {:.0}%",
            self.progress.done,
            self.progress.total,
            self.tr("files"),
            self.fraction() * 100.0
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_most_two_and_at_least_one_algorithm() {
        let mut s = GuiState::default();
        assert_eq!(s.selected, vec![HashAlgo::Sha256]);
        assert!(
            !s.can_toggle(HashAlgo::Sha256),
            "cannot untick the last one"
        );
        assert!(s.toggle_algo(HashAlgo::Sha256).is_err());
        s.toggle_algo(HashAlgo::Md5).unwrap();
        assert!(
            !s.can_toggle(HashAlgo::Blake3),
            "third checkbox is disabled"
        );
        assert!(s.toggle_algo(HashAlgo::Blake3).is_err());
        assert!(s.can_toggle(HashAlgo::Sha256));
        s.toggle_algo(HashAlgo::Sha256).unwrap();
        assert_eq!(s.selected, vec![HashAlgo::Md5]);
    }

    fn sample_copy(tag: &str) -> PathBuf {
        fn copy(from: &std::path::Path, to: &std::path::Path) {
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
        let tmp = std::env::temp_dir().join(format!("rv-hub-gui-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        copy(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sample/case"),
            &tmp.join("case"),
        );
        tmp
    }

    #[test]
    fn tsa_ca_reaches_the_run_and_a_missing_bundle_is_refused() {
        let tmp = sample_copy("tsaca");
        let mut s = GuiState::default();
        s.set_case_dir(&tmp.join("case").display().to_string());
        assert!(
            s.to_config().unwrap().tsa_ca.is_none(),
            "chain not checked by default"
        );
        s.set_tsa_ca(&format!("\"{}\"", tmp.join("missing.pem").display()));
        assert!(
            s.to_config()
                .unwrap_err()
                .contains("TSA CA bundle not found")
        );
        let bundle = tmp.join("tsa-roots.pem");
        std::fs::write(&bundle, b"not a certificate").unwrap();
        s.set_tsa_ca(&bundle.display().to_string());
        assert!(s.to_config().unwrap_err().starts_with("TSA CA bundle: "));
        std::fs::copy(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../tests/fixtures/tsa-chains/cases/ok_root_issues_tsa/anchors.pem"),
            &bundle,
        )
        .unwrap();
        let cfg = s.to_config().unwrap();
        assert_eq!(cfg.tsa_ca, Some(bundle.clone()));
        assert!(
            cfg.command_line
                .iter()
                .any(|l| l == &format!("tsa_ca={}", bundle.display()))
        );
        let changes: Vec<_> = cfg
            .preamble
            .iter()
            .filter(|(a, _)| a == "ui_tsa_ca_changed")
            .collect();
        assert_eq!(changes.len(), 2, "missing.pem, then tsa-roots.pem");
        assert_eq!(changes[1].1["path"], json!(bundle.display().to_string()));
        let start = &cfg.preamble.last().unwrap().1;
        assert_eq!(start["tsa_ca"], json!(bundle.display().to_string()));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    fn finished(items: &[(ItemKind, &str, &str)], log_dir: &str) -> GuiState {
        GuiState {
            case_dir: "C:/cases/A".into(),
            phase: Phase::Finished,
            items: items
                .iter()
                .enumerate()
                .map(|(i, (kind, label, status))| ItemLine {
                    index: i as u64 + 1,
                    kind: *kind,
                    label: label.to_string(),
                    status: status.to_string(),
                    findings: vec![],
                })
                .collect(),
            outcome: Some(Outcome {
                items: items.len() as u64,
                high: 1,
                medium: 3,
                log_dir: PathBuf::from(log_dir),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn the_result_says_the_worst_verdict_and_names_the_items() {
        let mut s = finished(
            &[
                (ItemKind::CaseLog, "case-log.jsonl", "problem"),
                (ItemKind::Run, "rv-pdfauth / R1", "attention"),
                (ItemKind::Run, "rv-pdfauth / R2", "ok"),
            ],
            "C:/cases/A/runs/rv-hub/R/logs",
        );
        let (v, text) = s.verdict_text().unwrap();
        assert_eq!(v, Verdict::Problem);
        assert!(text.contains("1 of 3") && text.contains("case-log.jsonl"));
        assert!(!text.contains("%{"), "{text}");
        s.items[0].status = "ok".into();
        let (v, text) = s.verdict_text().unwrap();
        assert_eq!(v, Verdict::Attention);
        assert!(text.contains("rv-pdfauth / R1"));
        s.items[1].status = "ok".into();
        assert_eq!(s.verdict_text().unwrap().0, Verdict::Ok);
        // Cancelled while the last item was being checked, with two more to go.
        s.phase = Phase::Cancelled;
        s.progress.total = 5;
        s.items[2].status = "running".into();
        let (v, text) = s.verdict_text().unwrap();
        assert_eq!(v, Verdict::Incomplete, "a partial check is never clean");
        assert!(text.contains("2 of 5"), "{text}");
        s.phase = Phase::Finished;
        assert_eq!(s.verdict_text().unwrap().0, Verdict::Incomplete);
        let o = s.outcome.clone().unwrap();
        assert_eq!(
            s.severity_text(&o),
            "High 1 \u{b7} Medium 3 \u{b7} Low 0 \u{b7} Informational 0"
        );
        s.outcome = None;
        assert!(s.verdict_text().is_none(), "no result, no verdict");
    }

    fn verified(s: &mut GuiState, path: &str, status: &str, findings: &[&str]) {
        // Test evidence is registered as "E<folder>": D:/copies/1/photo.jpg is E1.
        let p = Path::new(path);
        let evidence_id = path.ends_with(".jpg").then(|| {
            let folder = p.parent().and_then(Path::file_name).unwrap();
            format!("E{}", folder.to_string_lossy())
        });
        evidence_verified(s, path, evidence_id, status, findings);
    }

    fn evidence_verified(
        s: &mut GuiState,
        path: &str,
        evidence_id: Option<String>,
        status: &str,
        findings: &[&str],
    ) {
        s.apply(&Event::ItemFinished {
            index: s.items.len() as u64 + 1,
            path: path.into(),
            evidence_id,
            status: status.into(),
            findings: findings.iter().map(|f| f.to_string()).collect(),
        });
    }

    #[test]
    fn a_problem_stays_marked_until_the_same_item_verifies_without_one() {
        let run = |id: &str| format!("C:/cases/A/runs/rv-pdfauth/{id}/logs/audit.jsonl");
        let mut s = GuiState {
            case_dir: "C:/cases/A".into(),
            ..Default::default()
        };
        s.start();
        verified(&mut s, "C:/cases/A/case-log.jsonl", "problem", &[]);
        verified(&mut s, &run("R1"), "problem", &[]);
        verified(&mut s, &run("R2"), "attention", &[]);
        verified(&mut s, "D:/copies/1/photo.jpg", "problem", &[]);
        verified(&mut s, "D:/copies/2/photo.jpg", "ok", &[]);
        let (a, b) = (Path::new("C:/cases/A"), Path::new("C:/cases/B"));
        assert!(s.run_has_problem(a, "rv-pdfauth", "R1"));
        assert!(!s.run_has_problem(a, "rv-pdfauth", "R2"));
        assert!(!s.run_has_problem(a, "rv-imgauth", "R1"));
        assert!(
            !s.run_has_problem(b, "rv-pdfauth", "R1"),
            "a copy of the case that was not verified"
        );
        let log = "case-log.jsonl + case.json + registry.json";
        let all = [log, "rv-pdfauth / R1", "E1  1/photo.jpg"];
        assert_eq!(
            s.problems_in(a),
            all,
            "a file with the same name is another file"
        );
        assert!(s.problems_in(b).is_empty());
        // The same folder in another letter case, on Windows only.
        let other = Path::new("C:/CASES/a");
        assert_eq!(s.run_has_problem(other, "rv-pdfauth", "R1"), cfg!(windows));

        // A second run that is stopped before these items says nothing about them.
        s.start();
        s.fail("stopped".into());
        assert_eq!(s.problems_in(a), all);
        s.start();
        verified(&mut s, &run("R1"), "ok", &[]);
        assert_eq!(s.problems_in(a), [log, "E1  1/photo.jpg"]);
        // The same folder typed another way is the same case, and its items are the same.
        s.start();
        s.case_dir = "C:/cases/B/../A".into();
        verified(&mut s, "C:/cases/B/../A/case-log.jsonl", "ok", &[]);
        assert_eq!(s.problems_in(a), ["E1  1/photo.jpg"]);

        // A run that reaches no evidence says nothing about it; a clean copy anywhere else clears the mark.
        s.rehash = true;
        s.start();
        assert_eq!(s.problems_in(a), ["E1  1/photo.jpg"]);
        verified(&mut s, "E:/moved/1/photo.jpg", "ok", &[]);
        assert!(s.problems_in(a).is_empty());
        // Two registered files found at one path: the good one does not clear the bad one.
        s.start();
        for (id, status) in [("E1", "problem"), ("E2", "ok")] {
            evidence_verified(&mut s, "E:/one/photo.jpg", Some(id.into()), status, &[]);
        }
        assert_eq!(s.problems_in(a), ["E1  one/photo.jpg"]);
        assert_eq!(s.items[1].label, "E2  one/photo.jpg");
        // An edited registry can repeat an ID, or put a line break in it.
        s.start();
        for status in ["problem", "ok"] {
            evidence_verified(
                &mut s,
                "E:/one/photo.jpg",
                Some("E1\nok".into()),
                status,
                &[],
            );
        }
        assert_eq!(
            s.problems_in(a),
            ["E1  one/photo.jpg", "E1?ok  one/photo.jpg"]
        );
    }

    #[test]
    fn a_run_that_checks_less_does_not_clear_a_mark() {
        let a = Path::new("C:/cases/A");
        let run = "C:/cases/A/runs/rv-pdfauth/R1/logs/audit.jsonl";
        let mut s = GuiState {
            case_dir: "C:/cases/A".into(),
            ..Default::default()
        };
        let marked = |s: &GuiState| s.run_has_problem(a, "rv-pdfauth", "R1");
        // Only the tool's own check found it: a run without that check says nothing about it.
        s.crosscheck = true;
        s.start();
        verified(&mut s, run, "problem", &["TOOL_VERIFY_DISAGREES"]);
        s.crosscheck = false;
        s.start();
        verified(&mut s, run, "ok", &[]);
        assert!(marked(&s), "cross-check off");
        s.start();
        verified(&mut s, run, "problem", &["RUN_OUTPUT_CHANGED"]);
        s.start();
        verified(&mut s, run, "ok", &[]);
        assert!(marked(&s), "another problem in between");
        s.crosscheck = true;
        for (status, code) in [
            ("ok", "CROSSCHECK_UNAVAILABLE"),
            ("attention", "TOOL_CHANGED_SINCE_DISCOVERY"),
        ] {
            s.start();
            verified(&mut s, run, status, &[code]);
            assert!(marked(&s), "{code}");
        }
        s.start();
        verified(&mut s, run, "ok", &[]);
        assert!(!marked(&s));
        // Found with a TSA CA bundle: a run without one does not check the chain.
        s.tsa_ca = "ca.pem".into();
        s.start();
        verified(&mut s, run, "problem", &[]);
        s.tsa_ca.clear();
        s.start();
        verified(&mut s, run, "ok", &[]);
        assert!(marked(&s), "no CA bundle");
        s.tsa_ca = "ca.pem".into();
        s.start();
        verified(&mut s, run, "ok", &[]);
        assert!(!marked(&s));
    }

    #[test]
    fn a_clean_result_says_what_was_not_checked() {
        let mut s = finished(
            &[(ItemKind::Run, "rv-pdfauth / R1", "ok")],
            "C:/cases/A/runs/rv-hub/R/logs",
        );
        s.run_rehash = true;
        assert_eq!(s.not_checked(), [s.tr("result_rehash_empty")]);
        assert_eq!(s.verdict_text().unwrap().0, Verdict::Limited);
        s.items.push(ItemLine {
            index: 9,
            kind: ItemKind::Evidence,
            label: "E1  1/photo.jpg".into(),
            status: "ok".into(),
            findings: vec![],
        });
        assert_eq!(s.verdict().unwrap().0, Verdict::Ok);
        assert!(s.not_checked().is_empty());
        s.run_rehash = false;
        s.rehash = true; // ticked after the run: the result is still of a run without it
        assert_eq!(s.not_checked(), [s.tr("result_no_rehash")]);
        s.run_rehash = true;
        s.run_crosscheck = false;
        assert_eq!(s.not_checked(), [s.tr("result_no_crosscheck")]);
        s.run_crosscheck = true;
        s.items[0].findings = vec!["CROSSCHECK_UNAVAILABLE".into()];
        assert_eq!(s.verdict_text().unwrap().0, Verdict::Limited);
        assert!(s.not_checked()[0].contains('1'), "{:?}", s.not_checked());
        s.items[0].findings.clear();
        s.outcome.as_mut().unwrap().errors = 1;
        assert_eq!(s.verdict_text().unwrap().0, Verdict::Limited);
        s.outcome = None;
        assert!(s.not_checked().is_empty());
    }

    #[test]
    fn the_run_folder_is_the_one_really_written() {
        let inside = finished(&[], "C:/cases/A/runs/rv-hub/R/logs");
        let (folder, in_case) = inside.run_folder().unwrap();
        assert!(folder.ends_with("runs/rv-hub/R") && in_case);
        // A broken case is not written to: the run goes to the output folder.
        let outside = finished(&[], "C:/work/rakvor-out/logs/R");
        let (folder, in_case) = outside.run_folder().unwrap();
        assert!(folder.ends_with("logs/R") && !in_case);
    }

    #[test]
    fn report_language_follows_the_window_until_chosen() {
        let mut s = GuiState::default();
        s.set_ui_lang("fr");
        assert_eq!(s.lang, "fr");
        assert!(s.ui_actions.iter().any(|(a, d)| a == "ui_language_changed"
            && d["lang"] == "fr"
            && d["follows_interface"] == true));
        // The report opened is the one the run wrote, also when the window changes language meanwhile.
        s.start();
        s.set_ui_lang("es");
        s.apply(&Event::RunFinished {
            items: 1,
            bytes: 1,
            errors: 0,
            elapsed_ms: 1,
            high: 0,
            medium: 0,
            low: 0,
            info: 0,
            report_dir: "out/reports/R".into(),
            log_dir: "out/logs/R".into(),
            cancelled: false,
        });
        let report = &s.outcome.as_ref().unwrap().report;
        assert!(report.ends_with("statistics.fr.html"), "{report:?}");
        s.set_lang("en");
        s.set_ui_lang("fr");
        assert_eq!(s.lang, "en", "the examiner's choice stays");
    }

    #[test]
    fn a_tsa_address_edited_in_place_is_audited_once() {
        // The field writes tsa_url on every key press and calls set_timestamp when it loses the focus.
        let mut s = GuiState {
            tsa_url: "http://tsa.example".into(),
            ..Default::default()
        };
        s.set_timestamp(true, "http://tsa.example");
        s.set_timestamp(true, "http://tsa.example");
        let n: Vec<_> = s
            .ui_actions
            .iter()
            .filter(|(a, _)| a == "ui_timestamp_changed")
            .collect();
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].1["tsa_url"], "http://tsa.example");
    }

    #[test]
    fn settings_changes_become_audit_preamble() {
        let tmp = sample_copy("pre");
        let mut s = GuiState::default();
        assert!(
            !s.can_start() && s.to_config().is_err(),
            "no case folder yet"
        );
        s.set_case_dir(&format!("\"{}\"", tmp.join("case").display()));
        s.toggle_algo(HashAlgo::Blake3).unwrap();
        s.set_lang("es");
        s.set_rehash(true);
        s.set_crosscheck(false);
        let copies = tempfile::tempdir().unwrap();
        s.set_evidence_dir(copies.path().to_str().unwrap()).unwrap();
        let cfg = s.to_config().unwrap();
        assert_eq!(cfg.case_dir, tmp.join("case"));
        assert!(cfg.rehash && cfg.crosscheck == CrossCheckMode::Off);
        assert_eq!(cfg.evidence_dirs, vec![copies.path().to_path_buf()]);
        assert_eq!(cfg.frontend, "gui");
        let actions: Vec<&str> = cfg.preamble.iter().map(|(a, _)| a.as_str()).collect();
        assert_eq!(
            actions,
            vec![
                "ui_case_dir_changed",
                "ui_hash_selection_changed",
                "ui_language_changed",
                "ui_rehash_changed",
                "ui_crosscheck_changed",
                "ui_evidence_dir_changed",
                "ui_start_clicked"
            ]
        );
        s.start();
        assert!(s.ui_actions.is_empty());
        s.case_id = "OTHER".into();
        assert!(
            s.to_config()
                .unwrap_err()
                .contains("belongs to case SAMPLE-1")
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn events_drive_progress_and_outcome() {
        let mut s = GuiState::default();
        s.start();
        s.apply(&Event::RunStarted {
            run_id: "R".into(),
            tool: "t".into(),
            version: "v".into(),
            frontend: "gui".into(),
            algorithms: vec![HashAlgo::Sha256],
            langs: vec!["en".into()],
            total_items: 4,
            total_bytes: 400,
        });
        s.apply(&Event::Progress {
            done: 1,
            total: 4,
            bytes_done: 100,
            bytes_total: 400,
            elapsed_ms: 2000,
            eta_ms: Some(6000),
        });
        assert!((s.fraction() - 0.25).abs() < 1e-6);
        assert!(s.timing_text(Some(2500)).contains("6.0 s"));
        assert!(s.progress_text().starts_with("1 / 4"));
        s.apply(&Event::ItemFinished {
            index: 2,
            path: "x".into(),
            evidence_id: None,
            status: "problem".into(),
            findings: vec!["RUN_LOG_BROKEN".into()],
        });
        s.apply(&Event::RunFinished {
            items: 4,
            bytes: 400,
            errors: 0,
            elapsed_ms: 8000,
            high: 1,
            medium: 0,
            low: 0,
            info: 0,
            report_dir: "out/reports/R".into(),
            log_dir: "out/logs/R".into(),
            cancelled: false,
        });
        assert_eq!(s.phase, Phase::Finished);
        assert_eq!(s.codes, ["RUN_LOG_BROKEN"]);
        assert_eq!(
            s.outcome.as_ref().unwrap().report,
            PathBuf::from("out/reports/R/statistics.en.html")
        );
    }

    #[test]
    fn interface_language_and_trust_settings_are_audited() {
        let tmp = sample_copy("trust");
        let mut s = GuiState::default();
        s.set_ui_lang("fr");
        assert_eq!(s.tr("start"), "Lancer la vérification");
        s.set_ui_lang("es");
        assert_eq!(s.tr("start"), "Iniciar verificación");
        s.set_jurisdiction("fr");
        s.set_timestamp(false, "http://tsa.example");
        s.set_sign_cert("missing.p12");
        s.set_case_dir(&tmp.join("case").display().to_string());
        assert!(s.to_config().is_err(), "missing certificate refused");
        s.set_sign_cert("");
        let cfg = s.to_config().unwrap();
        assert_eq!(cfg.jurisdiction, "fr");
        assert!(cfg.tsa_url.is_none());
        let actions: Vec<&str> = cfg.preamble.iter().map(|(a, _)| a.as_str()).collect();
        assert!(
            actions.contains(&"ui_interface_language_changed")
                && actions.contains(&"ui_timestamp_changed")
        );
        assert!(
            cfg.preamble
                .iter()
                .all(|(_, d)| !d.to_string().contains("password"))
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn a_real_verification_from_gui_settings_is_audited() {
        let tmp = sample_copy("run");
        let mut s = GuiState {
            timestamp: false, // tests stay offline
            crosscheck: false,
            ..Default::default()
        };
        s.set_case_dir(&tmp.join("case").display().to_string());
        assert!(
            s.out_dir_display().contains("rv-hub") && s.out_dir_display().ends_with("<RUN-ID>")
        );
        let cfg = s.to_config().unwrap();
        s.start();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let summary = rv_hub_core::run(&cfg, &mut |e| s.apply(e), &cancel).unwrap();
        assert_eq!(s.phase, Phase::Finished);
        assert_eq!(s.codes, ["RUN_LOG_INTACT"]);
        assert!(summary.log_dir.starts_with(tmp.join("case/runs/rv-hub")));
        let log = std::fs::read_to_string(summary.log_dir.join("audit.jsonl")).unwrap();
        assert!(
            log.contains("\"ui_case_dir_changed\"")
                && log.contains("\"ui_start_clicked\"")
                && log.contains("\"frontend\":\"gui\"")
                && log.contains("\"case_linked\"")
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn the_worker_gets_the_checked_evidence_folder_unchanged() {
        // set_evidence_dir checks a quoted path with its inner spaces kept; the run must use that same
        // value, not a trimmed one that could name another folder (Codex review on #73).
        let tmp = sample_copy("evidence-path");
        let mut s = GuiState::default();
        s.set_case_dir(&tmp.join("case").display().to_string());
        s.set_rehash(true);
        s.evidence_dir = " copies".into();
        let cfg = s.to_config().unwrap();
        assert_eq!(cfg.evidence_dirs, vec![PathBuf::from(" copies")]);
    }
}
