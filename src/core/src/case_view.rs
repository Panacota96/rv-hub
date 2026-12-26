//! Read-only model of a case folder for the dashboard: evidence rows (with the tools that examined each item),
//! run rows (status, findings by severity, timestamp status), severity totals and the case jurisdiction.
//!
//! Reads `case.json`, `evidence/registry.json`, `case-log.jsonl` and `runs/<tool>/<RUN>/` (`logs/audit.jsonl`,
//! `reports/statistics.json`). Nothing is written. Missing, extra or malformed files never panic: each problem is
//! a line in [`CaseView::problems`] and the rest of the view is still built. This is a summary, not a
//! verification: `run::run` (`rv-hub verify`) checks the chains.

use crate::case::{CASE_FILE, CASE_LOG, REGISTRY_JSON};
use crate::casepath::{list, run_folder, safe_run_dir, without_links};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct SeverityTotals {
    pub high: u64,
    pub medium: u64,
    pub low: u64,
    pub info: u64,
}

impl SeverityTotals {
    fn add(&mut self, o: &SeverityTotals) {
        self.high += o.high;
        self.medium += o.medium;
        self.low += o.low;
        self.info += o.info;
    }
    fn from_json(v: &Value) -> Option<SeverityTotals> {
        let o = v.as_object()?;
        let g = |k: &str| o.get(k).and_then(Value::as_u64).unwrap_or(0);
        Some(SeverityTotals {
            high: g("high"),
            medium: g("medium"),
            low: g("low"),
            info: g("info"),
        })
    }
}

/// A run's trusted-timestamp state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TimestampStatus {
    /// A token was obtained (at the end of the run or later with `timestamp`).
    Obtained,
    /// The TSA could not be reached; `timestamp` can still add one.
    Pending,
    /// No timestamp requested.
    Off,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Completed,
    Cancelled,
    Failed,
    /// run_started without run_finished (still running, or interrupted).
    Running,
    /// A run folder the case log never announced.
    NotInCaseLog,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RunRow {
    pub tool: String,
    pub run_id: String,
    /// "runs/<tool>/<RUN-ID>"
    pub run_dir: String,
    pub version: Option<String>,
    pub role: Option<String>,
    pub actor: Option<String>,
    pub started_utc: Option<String>,
    pub finished_utc: Option<String>,
    pub status: RunStatus,
    pub folder_present: bool,
    /// Evidence ids the run examined (statistics.json, else run_started, else what it registered).
    pub evidence_ids: Vec<String>,
    pub items: Option<u64>,
    /// From reports/statistics.json; None when it is missing or unreadable.
    pub severity: Option<SeverityTotals>,
    pub timestamp: TimestampStatus,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EvidenceRow {
    pub evidence_id: String,
    pub path: String,
    pub file_name: String,
    pub size: u64,
    pub hashes: BTreeMap<String, String>,
    pub registered_utc: String,
    pub registered_by_tool: String,
    pub registered_by_run: String,
    /// Tools whose completed runs examined this item (the intake tool included), sorted. A failed, cancelled or
    /// unfinished run does not count.
    pub examined_by: Vec<String>,
    /// A later registration of the same path (content changed between intakes).
    pub superseded_by: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct CaseView {
    pub dir: PathBuf,
    pub case_id: Option<String>,
    /// "co" | "fr"
    pub jurisdiction: Option<String>,
    pub created_utc: Option<String>,
    pub evidence: Vec<EvidenceRow>,
    /// In case-log order, then run folders the case log does not announce.
    pub runs: Vec<RunRow>,
    /// Sum of every run's findings by severity.
    pub severity: SeverityTotals,
    /// Runs per timestamp status.
    pub timestamps: BTreeMap<String, u64>,
    /// Quick chain check of case-log.jsonl (None when there is none).
    pub case_log_intact: Option<bool>,
    /// case.json or the evidence registry no longer match what the intact log recorded, or the log is gone (also in
    /// `problems`). As with a broken log, nothing may be added to such a case.
    pub edited: Vec<String>,
    pub problems: Vec<String>,
}

/// `rel` in the case folder. A link on the way is a problem and is not followed.
fn local(dir: &Path, rel: &str, problems: &mut Vec<String>) -> Option<PathBuf> {
    without_links(dir, rel)
        .map_err(|e| problems.push(format!("{rel}: {e}")))
        .ok()
}

fn read_json(dir: &Path, rel: &str, problems: &mut Vec<String>) -> Option<Value> {
    let p = &local(dir, rel, problems)?;
    if !p.is_file() {
        return None;
    }
    match std::fs::read_to_string(p)
        .map_err(|e| e.to_string())
        .and_then(|t| {
            serde_json::from_str::<Value>(&t).map_err(|e| format!("not valid JSON ({e})"))
        }) {
        Ok(v) => Some(v),
        Err(e) => {
            problems.push(format!("{}: {}", p.display(), e));
            None
        }
    }
}

/// JSON Lines, skipping (and reporting) lines that are not JSON objects.
fn read_jsonl(dir: &Path, rel: &str, problems: &mut Vec<String>) -> Vec<Value> {
    let Some(p) = &local(dir, rel, problems) else {
        return vec![];
    };
    let Ok(text) = std::fs::read_to_string(p) else {
        return vec![];
    };
    let mut out = Vec::new();
    for (i, l) in text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
    {
        match serde_json::from_str::<Value>(l) {
            Ok(v) if v.is_object() => out.push(v),
            _ => problems.push(format!(
                "{}: line {} is not a JSON object",
                p.display(),
                i + 1
            )),
        }
    }
    out
}

fn s(v: &Value) -> Option<String> {
    v.as_str().map(String::from)
}

fn ids(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

/// The folder of a listed run, or why it is not opened: see [`run_folder`]. `runs` or a tool folder stands for the
/// runs below it that [`run_folders`] could not list.
pub(crate) fn listed_folder(
    dir: &Path,
    rel: &str,
    tool: &str,
    run_id: &str,
) -> Result<PathBuf, String> {
    if rel == "runs" || safe_run_dir(&format!("{rel}/-")) {
        list(&without_links(dir, rel)?).map_err(|e| format!("cannot be listed ({e})"))?;
    }
    run_folder(dir, rel, if tool == "?" { "" } else { tool }, run_id)
}

/// Run folders on disk: (tool, run id, "runs/<tool>/<RUN>"). A link in the place of a folder, or a folder that cannot
/// be listed, is given with an empty run id and not followed: [`listed_folder`] says why.
pub(crate) fn run_folders(dir: &Path) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let Some(tools) = without_links(dir, "runs").ok().and_then(|p| list(&p).ok()) else {
        return vec![(String::new(), String::new(), "runs".into())];
    };
    let is_link = |e: &std::fs::DirEntry| e.file_type().is_ok_and(|t| t.is_symlink());
    let is_dir = |e: &std::fs::DirEntry| e.file_type().is_ok_and(|t| t.is_dir());
    for t in tools {
        let tool = t.file_name().to_string_lossy().into_owned();
        if is_link(&t) {
            out.push((tool.clone(), String::new(), format!("runs/{tool}")));
            continue;
        }
        if !is_dir(&t) {
            continue;
        }
        let Ok(entries) = list(&t.path()) else {
            out.push((tool.clone(), String::new(), format!("runs/{tool}")));
            continue;
        };
        for r in entries {
            if is_dir(&r) || is_link(&r) {
                let run = r.file_name().to_string_lossy().into_owned();
                out.push((tool.clone(), run.clone(), format!("runs/{tool}/{run}")));
            }
        }
    }
    out.sort();
    out
}

fn timestamp_of(audit: &[Value], recorded: Option<&str>) -> TimestampStatus {
    let mut state = match recorded {
        Some("ok") => TimestampStatus::Obtained,
        Some("pending") => TimestampStatus::Pending,
        Some("off") => TimestampStatus::Off,
        _ => TimestampStatus::Unknown,
    };
    for e in audit {
        match e["action"].as_str() {
            Some("timestamp_obtained") => state = TimestampStatus::Obtained,
            Some("timestamp_pending") if state != TimestampStatus::Obtained => {
                state = TimestampStatus::Pending
            }
            _ => {}
        }
    }
    if state == TimestampStatus::Unknown && !audit.is_empty() {
        state = TimestampStatus::Off;
    }
    state
}

/// Builds the dashboard model of `dir` (never fails; see [`CaseView::problems`]).
pub fn read_case(dir: &Path) -> CaseView {
    let mut v = CaseView {
        dir: dir.to_path_buf(),
        ..Default::default()
    };
    let p = &mut v.problems;
    let has_case_file = std::fs::symlink_metadata(dir.join(CASE_FILE)).is_ok();
    match read_json(dir, CASE_FILE, p) {
        Some(c) => {
            if c["schema"] != crate::case::SCHEMA_CASE {
                p.push(format!(
                    "{CASE_FILE}: schema {} is not {}",
                    c["schema"],
                    crate::case::SCHEMA_CASE
                ));
            }
            v.case_id = s(&c["case_id"]);
            v.jurisdiction = s(&c["jurisdiction"]);
            v.created_utc = s(&c["created_utc"]);
        }
        None if !has_case_file => p.push(format!("{CASE_FILE} is missing: not a case folder yet")),
        None => {}
    }
    let log_path = dir.join(CASE_LOG);
    let log = read_jsonl(dir, CASE_LOG, p);
    if without_links(dir, CASE_LOG).is_err() {
        // A link in its place: already a problem. Nothing vouches for the case.
        v.case_log_intact = Some(false);
    } else if log_path.is_file() {
        let intact = crate::audit::verify(&log_path).is_ok();
        v.case_log_intact = Some(intact);
        // The chain can be intact while case.json or the evidence registry no longer match what it recorded: name
        // that file here, as the verification does.
        if intact && let Err(found) = crate::checks::log_and_registry(dir) {
            p.extend(found.iter().cloned());
            v.edited = found;
        }
    } else if has_case_file {
        // Every case starts with a log entry: without the log nothing vouches for case.json or the registry.
        let missing = format!("{CASE_LOG} is missing: the case cannot be verified");
        p.push(missing.clone());
        v.edited.push(missing);
    }

    // Runs announced in the case log.
    let mut rows: Vec<RunRow> = Vec::new();
    let mut registered: BTreeMap<String, Vec<String>> = BTreeMap::new(); // run id -> ids registered
    for e in &log {
        let rid = e["run_id"].as_str().unwrap_or_default().to_string();
        let d = &e["details"];
        match e["action"].as_str() {
            Some("run_started") => {
                let run_dir = d["run_dir"].as_str().unwrap_or_default().to_string();
                let tool = d["tool"].as_str().unwrap_or("?").to_string();
                rows.push(RunRow {
                    run_id: rid.clone(),
                    folder_present: listed_folder(dir, &run_dir, &tool, &rid)
                        .is_ok_and(|p| p.is_dir()),
                    tool,
                    run_dir,
                    version: s(&d["version"]),
                    role: s(&d["role"]),
                    actor: s(&e["actor"]),
                    started_utc: s(&e["ts_utc"]),
                    finished_utc: None,
                    status: RunStatus::Running,
                    evidence_ids: ids(&d["evidence_ids"]),
                    items: None,
                    severity: None,
                    timestamp: TimestampStatus::Unknown,
                });
            }
            Some("run_finished") => {
                if let Some(r) = rows.iter_mut().rev().find(|r| r.run_id == rid) {
                    r.finished_utc = s(&e["ts_utc"]);
                    // A recorded non-zero exit code is a failure whatever the status says.
                    let exit_failed = d["exit_code"].as_i64().is_some_and(|c| c != 0);
                    r.status = match d["status"].as_str() {
                        _ if exit_failed => RunStatus::Failed,
                        Some("completed") => RunStatus::Completed,
                        Some("cancelled") => RunStatus::Cancelled,
                        _ => RunStatus::Failed,
                    };
                    r.timestamp = timestamp_of(&[], d["timestamp_status"].as_str());
                    r.items = d["totals"]["items"].as_u64();
                } else {
                    p.push(format!(
                        "{CASE_LOG}: run_finished for {rid} without run_started"
                    ));
                }
            }
            Some("evidence_registered") => {
                registered
                    .entry(rid)
                    .or_default()
                    .extend(ids(&d["evidence_ids"]));
            }
            _ => {}
        }
    }
    for (tool, run, rel) in run_folders(dir) {
        if !rows.iter().any(|r| r.run_id == run && r.run_dir == rel) {
            rows.push(RunRow {
                tool,
                run_id: run,
                run_dir: rel,
                version: None,
                role: None,
                actor: None,
                started_utc: None,
                finished_utc: None,
                status: RunStatus::NotInCaseLog,
                folder_present: true,
                evidence_ids: vec![],
                items: None,
                severity: None,
                timestamp: TimestampStatus::Unknown,
            });
        }
    }
    for r in &mut rows {
        if !r.folder_present {
            if r.run_dir.is_empty() {
                p.push(format!(
                    "run {}: the case log names no folder for it",
                    r.run_id
                ));
            } else {
                p.push(match listed_folder(dir, &r.run_dir, &r.tool, &r.run_id) {
                    Ok(_) => format!("{}: run folder is missing", r.run_dir),
                    Err(e) => format!("{}: {e}", r.run_dir),
                });
            }
            continue;
        }
        if let Err(e) = listed_folder(dir, &r.run_dir, &r.tool, &r.run_id) {
            p.push(format!("{}: {e}", r.run_dir));
            continue;
        }
        let audit = read_jsonl(dir, &format!("{}/logs/audit.jsonl", r.run_dir), p);
        let recorded = match r.timestamp {
            TimestampStatus::Obtained => Some("ok"),
            TimestampStatus::Pending => Some("pending"),
            TimestampStatus::Off => Some("off"),
            TimestampStatus::Unknown => None,
        };
        r.timestamp = timestamp_of(&audit, recorded);
        if r.version.is_none() {
            r.version = audit.first().and_then(|e| s(&e["details"]["version"]));
        }
        if let Some(st) = read_json(dir, &format!("{}/reports/statistics.json", r.run_dir), p) {
            r.severity = SeverityTotals::from_json(&st["findings_by_severity"]);
            if r.items.is_none() {
                r.items = st["totals"]["items"].as_u64();
            }
            let from_items: Vec<String> = st["items"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|i| i["evidence_id"].as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            if !from_items.is_empty() {
                r.evidence_ids = from_items;
            }
        }
        if r.evidence_ids.is_empty()
            && let Some(reg) = registered.get(&r.run_id)
        {
            r.evidence_ids = reg.clone();
        }
        let mut seen = BTreeSet::new();
        r.evidence_ids.retain(|i| seen.insert(i.clone()));
    }
    for r in &rows {
        if let Some(sv) = &r.severity {
            v.severity.add(sv);
        }
        let key = serde_json::to_value(r.timestamp)
            .ok()
            .and_then(|k| k.as_str().map(String::from))
            .unwrap_or_default();
        *v.timestamps.entry(key).or_default() += 1;
    }

    // Evidence registry.
    if let Some(reg) = read_json(dir, REGISTRY_JSON, p) {
        let items = reg["items"].as_array().cloned().unwrap_or_default();
        for (i, it) in items.iter().enumerate() {
            let Some(id) = it["evidence_id"].as_str() else {
                p.push(format!(
                    "{REGISTRY_JSON}: item {} has no evidence_id",
                    i + 1
                ));
                continue;
            };
            let path = it["path"].as_str().unwrap_or_default().to_string();
            let superseded_by = items[i + 1..]
                .iter()
                .find(|o| o["path"].as_str() == Some(path.as_str()))
                .and_then(|o| s(&o["evidence_id"]));
            // Only completed runs examined an item: a failed, cancelled, unfinished or unannounced run did not.
            let mut examined: BTreeSet<String> = rows
                .iter()
                .filter(|r| r.status == RunStatus::Completed)
                .filter(|r| r.evidence_ids.iter().any(|e| e == id))
                .map(|r| r.tool.clone())
                .collect();
            if let Some(t) = it["registered_by"]["tool"].as_str() {
                examined.insert(t.to_string());
            }
            v.evidence.push(EvidenceRow {
                evidence_id: id.to_string(),
                file_name: path
                    .rsplit(['/', '\\'])
                    .next()
                    .unwrap_or(path.as_str())
                    .to_string(),
                path,
                size: it["size"].as_u64().unwrap_or(0),
                hashes: it["hashes"]
                    .as_object()
                    .map(|o| {
                        o.iter()
                            .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                            .collect()
                    })
                    .unwrap_or_default(),
                registered_utc: it["registered_utc"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
                registered_by_tool: it["registered_by"]["tool"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
                registered_by_run: it["registered_by"]["run_id"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
                examined_by: examined.into_iter().collect(),
                superseded_by,
            });
        }
    }
    v.runs = rows;
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn sample_case() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sample/case")
    }

    #[test]
    fn sample_case_dashboard() {
        let v = read_case(&sample_case());
        assert!(v.problems.is_empty(), "{:?}", v.problems);
        assert_eq!(v.case_id.as_deref(), Some("SAMPLE-1"));
        assert_eq!(v.jurisdiction.as_deref(), Some("co"));
        assert_eq!(v.case_log_intact, Some(true));
        assert_eq!(v.evidence.len(), 5);
        let tools: Vec<&str> = v.runs.iter().map(|r| r.tool.as_str()).collect();
        assert_eq!(tools, ["rv-hashinv", "rv-pdfauth", "rv-imgauth", "rv-rsmf"]);
        assert!(
            v.runs
                .iter()
                .all(|r| r.status == RunStatus::Completed && r.folder_present)
        );
        assert!(v.runs.iter().all(|r| r.timestamp == TimestampStatus::Off));
        assert_eq!(v.timestamps.get("off"), Some(&4));
        let pdf = v
            .evidence
            .iter()
            .find(|e| e.file_name == "contrato.pdf")
            .unwrap();
        assert_eq!(pdf.examined_by, ["rv-hashinv", "rv-pdfauth"]);
        let notes = v
            .evidence
            .iter()
            .find(|e| e.file_name == "notas.txt")
            .unwrap();
        assert_eq!(notes.examined_by, ["rv-hashinv"]);
        let total: u64 = v
            .runs
            .iter()
            .filter_map(|r| r.severity)
            .map(|s| s.info + s.low)
            .sum();
        assert_eq!(total, v.severity.info + v.severity.low);
    }

    /// The log chain says nothing about later edits of the files whose digest it records.
    #[test]
    fn an_edited_registry_or_case_file_is_named_although_the_log_is_intact() {
        for file in [REGISTRY_JSON, CASE_FILE] {
            let d = tempfile::tempdir().unwrap();
            for f in [CASE_LOG, CASE_FILE, REGISTRY_JSON] {
                let to = d.path().join(f);
                std::fs::create_dir_all(to.parent().unwrap()).unwrap();
                std::fs::copy(sample_case().join(f), to).unwrap();
            }
            let clean = read_case(d.path()).problems;
            assert!(!clean.iter().any(|x| x.starts_with(file)), "{clean:?}");
            let mut text = std::fs::read_to_string(d.path().join(file)).unwrap();
            text.push(' ');
            std::fs::write(d.path().join(file), text).unwrap();
            let v = read_case(d.path());
            assert_eq!(v.case_log_intact, Some(true));
            assert!(v.edited.iter().any(|x| x.starts_with(file)));
            assert!(
                v.problems.iter().any(|x| x.starts_with(file)),
                "{file}: {:?}",
                v.problems
            );
        }
    }

    #[test]
    fn missing_and_malformed_files_become_problems() {
        let d = tempfile::tempdir().unwrap();
        let v = read_case(d.path());
        assert!(
            v.problems[0].contains("not a case folder"),
            "{:?}",
            v.problems
        );
        std::fs::write(d.path().join(CASE_FILE), "{not json").unwrap();
        std::fs::write(d.path().join(CASE_LOG), "garbage\n").unwrap();
        std::fs::create_dir_all(d.path().join("runs/rv-x/R1/reports")).unwrap();
        std::fs::write(d.path().join("runs/rv-x/R1/reports/statistics.json"), "[").unwrap();
        std::fs::create_dir_all(d.path().join("evidence")).unwrap();
        std::fs::write(d.path().join(REGISTRY_JSON), r#"{"items":[{"path":"x"}]}"#).unwrap();
        let v = read_case(d.path());
        assert_eq!(v.case_log_intact, Some(false));
        assert_eq!(v.runs.len(), 1);
        assert_eq!(v.runs[0].status, RunStatus::NotInCaseLog);
        assert!(v.problems.len() >= 4, "{:?}", v.problems);
        assert!(v.evidence.is_empty());
    }
}
