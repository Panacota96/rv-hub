//! The checks of `rv-hub verify` — the hub's domain logic. Every check reuses the verifier code the tools
//! themselves are built on (one lineage): `audit::verify` (hash chain), `case::verify_log_and_registry`
//! (case log, case.json, registry digest), `trust::verify_timestamps` (RFC 3161 tokens), `review::verify`
//! (rv-imgauth's review log: anchored to `run_finished`, chain intact) and `verify::verify_log` (the exact rules
//! of `<tool> verify-log`, whose verdict is compared with the tool's own in the cross-check).
//!
//! Each check fills one [`Item`]: findings (codes in `findings.rs`), facts for the technical report, and for a
//! run the verify-log [`Verdict`]. Nothing is written.

use crate::audit;
use crate::case::{self, CASE_FILE, CASE_LOG, LogState, REGISTRY_JSON, RegistryItem};
use crate::casepath::{PathClass, classify_followed, without_links};
use crate::findings::{self as f, Finding};
use crate::report::{Item, Verdict};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// A run of the case: announced in the case log, present on disk, or both.
#[derive(Clone, Debug, PartialEq)]
pub struct RunRef {
    pub tool: String,
    pub run_id: String,
    /// "runs/<tool>/<RUN-ID>"
    pub rel: String,
    /// The case-log `run_started` entry (None: not announced).
    pub started: Option<Value>,
    /// The case-log `run_finished` entry.
    pub finished: Option<Value>,
}

impl RunRef {
    /// The run's log folder. Err when the recorded folder is not one of this case and run, or a link is on the way:
    /// nothing is opened then.
    pub fn log_dir(&self, case_dir: &Path) -> Result<PathBuf, String> {
        crate::case_view::listed_folder(case_dir, &self.rel, &self.tool, &self.run_id)?;
        without_links(case_dir, &format!("{}/logs/audit.jsonl", self.rel))?;
        Ok(case_dir.join(&self.rel).join("logs"))
    }
}

/// Every run of the case, in case-log order, then the run folders the case log does not announce.
/// `entries`: the case log as read at the start of the verification.
pub fn runs_of_case(dir: &Path, entries: &[Value]) -> Vec<RunRef> {
    let mut runs: Vec<RunRef> = Vec::new();
    for e in entries {
        let rid = e["run_id"].as_str().unwrap_or_default();
        match e["action"].as_str() {
            Some("run_started") => {
                let rel = e["details"]["run_dir"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                let tool = e["details"]["tool"]
                    .as_str()
                    .map(String::from)
                    .or_else(|| rel.split('/').nth(1).map(String::from))
                    .unwrap_or_else(|| "?".into());
                runs.push(RunRef {
                    tool,
                    run_id: rid.to_string(),
                    rel,
                    started: Some(e.clone()),
                    finished: None,
                });
            }
            Some("run_finished") => {
                if let Some(r) = runs.iter_mut().rev().find(|r| r.run_id == rid) {
                    r.finished = Some(e.clone());
                }
            }
            _ => {}
        }
    }
    for (tool, run_id, rel) in crate::case_view::run_folders(dir) {
        if !runs.iter().any(|r| r.rel == rel) {
            runs.push(RunRef {
                tool,
                run_id,
                rel,
                started: None,
                finished: None,
            });
        }
    }
    runs
}

/// The entries of a log; none when a link is in its place (`check_case_log` names it).
pub(crate) fn read_entries(path: &Path) -> Vec<Value> {
    if std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
        return vec![];
    }
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

/// [`case::verify_log_and_registry`]; when one of the files it reads is a link, nothing is opened and the link is the
/// problem.
pub fn log_and_registry(dir: &Path) -> Result<LogState, Vec<String>> {
    let links: Vec<String> = [CASE_FILE, CASE_LOG, REGISTRY_JSON]
        .iter()
        .filter_map(|rel| without_links(dir, rel).err().map(|e| format!("{rel}: {e}")))
        .collect();
    if links.is_empty() {
        case::verify_log_and_registry(dir)
    } else {
        Err(links)
    }
}

/// The part of a `verify-case` problem that is about `run`, or None when it is not about that run.
fn about_run<'a>(problem: &'a str, run: &RunRef) -> Option<&'a str> {
    let announced = run.started.as_ref().and_then(|_| {
        problem
            .strip_prefix("run ")?
            .strip_prefix(run.run_id.as_str())?
            .strip_prefix(": ")
    });
    announced.or_else(|| problem.strip_prefix(run.rel.as_str())?.strip_prefix(' '))
}

/// Adds what the check of the whole case (`verify-case`: the same code in every tool) says and no finding of `item`
/// says yet, so that RV Hub never calls intact what `verify-case` calls broken. `run`: the run of the item, or None
/// for the case-log item, which takes every problem that is not about one of `runs`.
pub fn add_case_problems(
    problems: &[String],
    runs: &[RunRef],
    run: Option<&RunRef>,
    item: &mut Item,
) {
    for p in problems {
        let text = match run {
            Some(r) => match about_run(p, r) {
                Some(t) => t,
                None => continue,
            },
            None if runs.iter().any(|r| about_run(p, r).is_some()) => continue,
            None => p.as_str(),
        };
        let plain = text.replace('\\', "/");
        let short = ["case log: ", "review.jsonl "]
            .iter()
            .find_map(|x| plain.strip_prefix(x))
            .unwrap_or(&plain);
        let stated = item.findings.iter().any(|x| {
            let said = x.params.get("problem").map(|q| q.replace('\\', "/"));
            (x.code == f::RUN_NOT_IN_CASE_LOG && short.starts_with("is not announced"))
                || said.is_some_and(|q| {
                    q.contains(short)
                        || short.contains(q.as_str())
                        || (q.ends_with(" is missing") && short.ends_with(" is missing"))
                })
        });
        if stated {
            continue;
        }
        item.findings.retain(|x| x.code != f::RUN_LOG_INTACT);
        item.findings.push(match run {
            Some(r) => Finding::of(f::RUN_LOG_BROKEN)
                .with("run", r.rel.clone())
                .with("problem", text),
            None => Finding::of(f::CASE_LOG_BROKEN).with("problem", text),
        });
    }
}

/// Case log, case.json and registry digest. Returns true when intact (the case may then be extended).
pub fn check_case_log(dir: &Path, entries: &[Value], item: &mut Item) -> bool {
    item.fact("fact_case_log_entries", entries.len().to_string());
    // The digests are of the case log as found; the file is append-only, so they cover its first `size` bytes.
    item.fact(
        "fact_as_found",
        format!("first {} bytes of {}", item.size, CASE_LOG),
    );
    let mut problems = match log_and_registry(dir) {
        Ok(state) => {
            item.fact(
                "fact_registry_sha256",
                state.registry_sha256.unwrap_or_else(|| "-".into()),
            );
            // registry.csv has no digest in the case log: its SHA-256 as found is recorded, not checked.
            item.fact(
                "fact_registry_csv_sha256",
                case::registry_csv_digest(dir).unwrap_or_else(|| "-".into()),
            );
            vec![]
        }
        Err(p) => p,
    };
    // A run_finished without its run_started (verify-case's rule).
    let mut started = std::collections::BTreeSet::new();
    for e in entries {
        let rid = e["run_id"].as_str().unwrap_or_default();
        match e["action"].as_str() {
            Some("run_started") => {
                started.insert(rid.to_string());
            }
            Some("run_finished") if !started.contains(rid) => problems.push(format!(
                "{CASE_LOG}: run_finished for {rid} without run_started"
            )),
            _ => {}
        }
    }
    let intact = problems.is_empty();
    for p in problems {
        item.findings
            .push(Finding::of(f::CASE_LOG_BROKEN).with("problem", p));
    }
    intact
}

fn verdict_text(v: Verdict) -> &'static str {
    match v {
        Verdict::Intact => "intact",
        Verdict::Broken => "broken",
        Verdict::NotVerifiable => "not verifiable",
    }
}

pub fn verdict_word(v: Verdict) -> &'static str {
    verdict_text(v)
}

/// One run folder: its audit chain, links with the case log, timestamps, review log and unknown logs; sets the
/// item's verify-log verdict. `case_id`: the case's id (for the case_linked check).
/// `tsa_anchors`: CA bundle (`--tsa-ca`) for the TSA certificate chain of the run's timestamp tokens; None =
/// the TSA signature is checked, the chain is not.
pub fn check_run(
    dir: &Path,
    case_id: &str,
    run: &RunRef,
    tsa_anchors: Option<&[x509_cert::Certificate]>,
    item: &mut Item,
) {
    let label = run.rel.clone();
    let broken = |p: String| {
        Finding::of(f::RUN_LOG_BROKEN)
            .with("run", label.clone())
            .with("problem", p)
    };
    item.fact("fact_tool", run.tool.clone());
    if let Some(v) = run
        .started
        .as_ref()
        .and_then(|s| s["details"]["version"].as_str())
    {
        item.fact("fact_version", v);
    }
    item.fact("fact_run_id", run.run_id.clone());
    item.fact("fact_run_dir", run.rel.clone());
    let status = run
        .finished
        .as_ref()
        .and_then(|e| e["details"]["status"].as_str().map(String::from))
        .unwrap_or_else(|| {
            if run.started.is_some() {
                "running or interrupted (no run_finished)"
            } else {
                "-"
            }
            .into()
        });
    item.fact("fact_run_status", status);
    item.fact(
        "fact_case_link",
        if run.started.is_some() {
            "run_started"
        } else {
            "none"
        },
    );
    let recorded_entries = run
        .finished
        .as_ref()
        .and_then(|e| e["details"]["audit_entries"].as_u64())
        .unwrap_or(0);

    if run.started.is_none() {
        item.findings
            .push(Finding::of(f::RUN_NOT_IN_CASE_LOG).with("run", label.clone()));
    }
    let log_dir = match run.log_dir(dir) {
        Ok(d) => d,
        Err(e) => {
            item.findings.push(broken(e));
            item.verdict = Some(Verdict::NotVerifiable);
            item.chain_verdict = Some(Verdict::NotVerifiable);
            return;
        }
    };
    let audit_path = log_dir.join("audit.jsonl");
    if !audit_path.is_file() {
        // A run that failed before writing any entry records audit_entries 0 (verify-case accepts that).
        if run.started.is_none() || run.finished.is_none() || recorded_entries > 0 {
            item.findings.push(broken(format!(
                "{} is missing",
                if log_dir.is_dir() {
                    "logs/audit.jsonl"
                } else {
                    "the run folder"
                }
            )));
        }
        item.verdict = Some(Verdict::NotVerifiable);
        item.chain_verdict = Some(Verdict::NotVerifiable);
        return;
    }

    // One streaming pass: entry heads plus the few entries read below, never every parsed entry (QA F2).
    let crate::outputs::AuditScan { heads, kept, .. } = crate::outputs::scan_audit(
        &audit_path,
        &["case_linked", "timestamp_obtained", "timestamp_pending"],
    );
    match audit::verify(&audit_path) {
        Ok(n) => item.fact("fact_entries", n.to_string()),
        Err(p) => {
            for x in p {
                item.findings.push(broken(format!("audit.jsonl {x}")));
            }
        }
    }
    if let Some(started) = &run.started {
        match kept.iter().find(|e| e["action"] == "case_linked") {
            Some(l) => {
                if l["details"]["case_id"].as_str() != Some(case_id) {
                    item.findings
                        .push(broken("case_linked names another case".into()));
                }
                if l["details"]["case_log_head_at_start"].as_str() != started["entry_hash"].as_str()
                {
                    item.findings.push(broken(
                        "case_linked does not point to its run_started entry in the case log"
                            .into(),
                    ));
                }
            }
            None => item
                .findings
                .push(broken("audit.jsonl has no case_linked entry".into())),
        }
        if let Some(fin) = &run.finished
            && recorded_entries > 0
        {
            let at = heads.iter().find(|e| e.seq == recorded_entries);
            if at.map(|e| e.entry_hash.as_str()) != fin["details"]["audit_head"].as_str() {
                item.findings.push(broken(format!(
                        "the audit head recorded in the case log is not entry #{recorded_entries} of the run's audit.jsonl"
                    )));
            }
            for later in heads.iter().filter(|e| e.seq > recorded_entries) {
                if later.action != "timestamp_obtained" {
                    item.findings.push(broken(format!(
                        "audit entry #{} ({}) was appended after run_finished",
                        later.seq, later.action
                    )));
                }
            }
        }
    }
    let tokens = crate::trust::verify_timestamps_with(&audit_path, tsa_anchors);
    for p in tokens.problems {
        item.findings.push(broken(p));
    }
    for t in tokens.tokens {
        item.fact("fact_timestamp_token", t);
    }
    let mut ts = "off";
    for e in &kept {
        match e["action"].as_str() {
            Some("timestamp_obtained") => ts = "obtained",
            Some("timestamp_pending") if ts != "obtained" => ts = "pending",
            _ => {}
        }
    }
    item.fact("fact_timestamp", ts);
    if ts == "pending" {
        item.findings
            .push(Finding::of(f::TIMESTAMP_PENDING).with("run", label.clone()));
    }
    match crate::review::verify(&log_dir) {
        Ok(None) => {}
        Ok(Some(n)) => item.fact("fact_review_entries", n.to_string()),
        Err(p) => item.findings.push(
            Finding::of(f::REVIEW_LOG_BROKEN)
                .with("run", label.clone())
                .with("problem", p.join("; ")),
        ),
    }
    let mut unknown: Vec<String> = std::fs::read_dir(&log_dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| {
                    n.ends_with(".jsonl") && n != "audit.jsonl" && n != crate::review::REVIEW_FILE
                })
                .collect()
        })
        .unwrap_or_default();
    unknown.sort();
    for u in unknown {
        item.findings.push(
            Finding::of(f::UNKNOWN_LOG_FORMAT)
                .with("run", label.clone())
                .with("file", format!("logs/{u}")),
        );
    }

    // The verify-log verdict: the same function `<tool> verify-log` runs (chain, timestamps, truncation against
    // the case log, review log, recorded outputs).
    let mut verifier_problems: Vec<String> = Vec::new();
    let verdict = match crate::verify::verify_log_with(&audit_path, tsa_anchors) {
        Ok(v) => {
            if !v.truncation.is_empty() {
                item.fact("fact_truncation", v.truncation.clone());
            }
            // Recorded outputs (outputs.rs, shared by every tool), whatever tool wrote the run: each file that no
            // longer has its recorded digests is a finding of its own, so an edited report is named even when the
            // run's audit chain is intact.
            if let Some(o) = &v.outputs {
                item.fact("fact_outputs", o.summary());
                for s in o.skipped_lines() {
                    item.fact("fact_outputs", s);
                }
                for p in &o.problems {
                    item.findings.push(
                        Finding::of(f::RUN_OUTPUT_CHANGED)
                            .with("run", label.clone())
                            .with("file", p.file.clone())
                            .with("problem", p.to_string()),
                    );
                }
            }
            for w in &v.warnings {
                item.fact("fact_warning", w.clone());
            }
            if v.problems.is_empty() {
                Verdict::Intact
            } else {
                for p in &v.problems {
                    item.fact("fact_problem", p.clone());
                }
                verifier_problems.extend(v.problems.iter().cloned());
                Verdict::Broken
            }
        }
        Err(e) => {
            item.fact("fact_problem", e.clone());
            verifier_problems.push(e);
            Verdict::Broken
        }
    };
    // Every verify-log problem is a finding (high): the checks above report most of them already (chain,
    // timestamp tokens, review log); the rest — e.g. a `timestamp_obtained` entry whose token and metadata were
    // both deleted — would otherwise be only a fact next to RUN_LOG_INTACT. Exception: "the case log is broken,
    // it cannot vouch for this log's length" is the case log's problem, raised once as CASE_LOG_BROKEN on the
    // case-log item; the run then has no RUN_LOG_INTACT either (its verdict is broken).
    let case_log_broken = !without_links(dir, CASE_LOG).is_ok_and(|p| audit::verify(&p).is_ok());
    for p in verifier_problems {
        if case_log_broken && p.ends_with(crate::verify::CASE_LOG_CANNOT_VOUCH) {
            continue;
        }
        let review = p.strip_prefix("review.jsonl: ").unwrap_or(&p);
        let reported = item.findings.iter().any(|x| {
            x.params
                .get("problem")
                .is_some_and(|q| q.contains(p.as_str()) || q.contains(review))
        });
        if !reported {
            item.findings.push(broken(p));
        }
    }
    item.fact("fact_verify_log", verdict_text(verdict));
    item.verdict = Some(verdict);
    // Chain level: what every tool's verify-log checks (the truncation check against the case log came later).
    let chain_ok = audit::verify(&audit_path).is_ok()
        && crate::trust::verify_timestamps(&audit_path).is_empty()
        && crate::review::verify(&log_dir).is_ok();
    item.chain_verdict = Some(if chain_ok {
        Verdict::Intact
    } else {
        Verdict::Broken
    });
    // Intact only when the verify-log verdict is intact and nothing high was found.
    if verdict == Verdict::Intact && !item.has_high() {
        let n = audit::verify(&audit_path).unwrap_or(0);
        item.findings.push(
            Finding::of(f::RUN_LOG_INTACT)
                .with("run", label)
                .with("entries", n.to_string()),
        );
    }
}

/// Whether a registered path may be opened: a network or device path was written by whoever made the case, so it is
/// used only when the examiner gave its folder, or one above it, and no link leads out of that folder.
pub fn may_open(registered: &str, evidence_dirs: &[PathBuf]) -> bool {
    let path = Path::new(registered);
    if classify_followed(path) == PathClass::Local {
        return true;
    }
    // Compared without `..`: a path that leaves the folder given is not below it.
    let plain = case::normalize(path);
    evidence_dirs.iter().any(|d| {
        let given = case::normalize(d).to_string_lossy().into_owned();
        plain
            .ancestors()
            .find(|a| case::same_path(&a.to_string_lossy(), &given))
            .and_then(|a| plain.strip_prefix(a).ok())
            .is_some_and(|rest| {
                let parts: Vec<_> = rest.iter().map(|c| c.to_string_lossy()).collect();
                below_given(d, &parts.join("/"))
            })
    })
}

/// Whether `rest`, below a folder the examiner gave, may be opened: it stays on this computer, or the folder given is
/// itself elsewhere (they chose it) and no link leads out of it.
fn below_given(folder: &Path, rest: &str) -> bool {
    classify_followed(&folder.join(rest)) == PathClass::Local
        || (classify_followed(folder) != PathClass::Local && without_links(folder, rest).is_ok())
}

/// Where a registered evidence file is now: its registered path (see [`may_open`]), else `<dir>/<file name>` for each
/// folder given.
pub fn locate(item: &RegistryItem, evidence_dirs: &[PathBuf]) -> Option<PathBuf> {
    locate_file(&item.path, evidence_dirs)
}

/// [`locate`] for a registered path.
pub fn locate_file(registered: &str, evidence_dirs: &[PathBuf]) -> Option<PathBuf> {
    let p = PathBuf::from(registered);
    if may_open(registered, evidence_dirs) && p.is_file() {
        return Some(p);
    }
    let name = registered
        .rsplit(['/', '\\'])
        .next()
        .filter(|n| !n.is_empty())?;
    evidence_dirs
        .iter()
        .filter(|d| below_given(d, name))
        .map(|d| d.join(name))
        .find(|c| c.is_file())
}

/// Compares fresh digests with the registry entry (EVIDENCE_REHASH_MISMATCH on a difference).
pub fn compare_evidence(
    reg: &RegistryItem,
    digests: &[(crate::HashAlgo, String)],
    item: &mut Item,
) -> bool {
    item.fact(
        "fact_algorithms",
        digests
            .iter()
            .map(|(a, _)| a.name())
            .collect::<Vec<_>>()
            .join("+"),
    );
    match case::compare(&reg.hashes, digests) {
        case::Comparison::Match(_) => true,
        case::Comparison::Mismatch {
            algorithm,
            expected,
            actual,
        } => {
            item.findings.push(
                Finding::of(f::EVIDENCE_REHASH_MISMATCH)
                    .with("evidence_id", reg.evidence_id.clone())
                    .with("path", item.path.display().to_string())
                    .with("algorithm", algorithm)
                    .with("expected", expected)
                    .with("actual", actual),
            );
            false
        }
        case::Comparison::NoCommonAlgorithm => {
            item.fact("fact_problem", "no algorithm in common with the registry");
            false
        }
    }
}

pub fn missing_evidence(reg: &RegistryItem, reason: &str, item: &mut Item) {
    item.findings.push(
        Finding::of(f::EVIDENCE_MISSING)
            .with("evidence_id", reg.evidence_id.clone())
            .with("path", reg.path.clone())
            .with("reason", reason),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::ItemKind;
    use serde_json::json;

    fn sample() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sample/case")
    }

    /// A registered network path is opened only when the examiner gave its folder.
    #[test]
    fn a_registered_network_path_is_not_opened_by_itself() {
        let share = r"\\rakvor.invalid\share\a.jpg";
        assert!(!may_open(share, &[]));
        assert!(!may_open(share, &[PathBuf::from("copies")]));
        assert!(may_open("evidence/a.jpg", &[]));
        if cfg!(windows) {
            assert!(may_open(share, &[PathBuf::from(r"\\rakvor.invalid\share")]));
            let out = r"\\rakvor.invalid\share\..\..\other\b\a.jpg";
            assert!(!may_open(out, &[PathBuf::from(r"\\rakvor.invalid\copies")]));
        }
    }

    /// A link in a folder the examiner gave is not a way to a place they did not give.
    #[test]
    fn a_link_in_an_evidence_folder_is_not_followed_to_the_network() {
        let d = tempfile::tempdir().unwrap();
        let (given, far) = (d.path().join("copies"), d.path().join("far"));
        std::fs::create_dir_all(&given).unwrap();
        std::fs::create_dir_all(&far).unwrap();
        std::fs::write(far.join("a.jpg"), "x").unwrap();
        let dirs = [given.clone()];
        crate::casepath::tests::link_dir(&far, &given.join("sub"));
        // A link that stays on this computer is used.
        let local = given.join("sub").join("a.jpg").display().to_string();
        assert!(locate_file(&local, &dirs).is_some());
        let share = Path::new(r"\\rakvor.invalid\share\b.jpg");
        if cfg!(windows) && crate::casepath::tests::link_file(share, &given.join("b.jpg")) {
            let text = given.join("b.jpg").display().to_string();
            assert!(!may_open(&text, &dirs));
            assert_eq!(locate_file(&text, &dirs), None);
            assert_eq!(locate_file("E:/lost/b.jpg", &dirs), None);
        }
    }

    /// Run folders that are links, or lie elsewhere by their recorded text, are named and never opened.
    #[test]
    fn a_run_folder_that_is_not_in_the_case_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("case");
        let far = d.path().join("elsewhere");
        std::fs::create_dir_all(far.join("R1").join("logs")).unwrap();
        std::fs::write(far.join("R1").join("logs").join("audit.jsonl"), "x").unwrap();
        std::fs::create_dir_all(dir.join("runs").join("rv-pdfauth")).unwrap();
        let link = crate::casepath::tests::link_dir;
        link(&far, &dir.join("runs").join("rv-imgauth"));
        link(
            &far.join("R1"),
            &dir.join("runs").join("rv-pdfauth").join("R1"),
        );
        let far_text = far.join("R1").display().to_string();
        let started = |rel: &str| json!({"action": "run_started", "run_id": "R1", "details": {"tool": "rv-rsmf", "run_dir": rel}});
        let entries = [started(&far_text), started("../elsewhere/R1")];
        let runs = runs_of_case(&dir, &entries);
        assert_eq!(runs.len(), 4, "{runs:?}");
        for r in &runs {
            assert!(r.log_dir(&dir).is_err(), "{r:?}");
            let mut it = Item::new(1, ItemKind::Run, r.rel.clone(), PathBuf::new());
            check_run(&dir, "C-1", r, None, &mut it);
            assert_eq!(it.verdict, Some(Verdict::NotVerifiable), "{r:?}");
            assert!(
                it.findings.iter().any(|x| x.code == f::RUN_LOG_BROKEN),
                "{r:?}"
            );
        }
        let view = crate::case_view::read_case(&dir);
        for rel in ["runs/rv-imgauth", "runs/rv-pdfauth/R1"] {
            assert!(
                view.problems.iter().any(|p| p.starts_with(rel)),
                "{:?}",
                view.problems
            );
        }
        assert!(
            !view
                .problems
                .iter()
                .any(|p| p.contains("not a JSON object"))
        );
    }

    #[test]
    fn sample_case_runs_are_intact() {
        let dir = sample();
        let entries = read_entries(&dir.join(CASE_LOG));
        let mut cl = Item::new(1, ItemKind::CaseLog, CASE_LOG, dir.join(CASE_LOG));
        assert!(check_case_log(&dir, &entries, &mut cl), "{:?}", cl.findings);
        let runs = runs_of_case(&dir, &entries);
        assert_eq!(runs.len(), 4);
        for r in &runs {
            let mut it = Item::new(
                2,
                ItemKind::Run,
                r.rel.clone(),
                r.log_dir(&dir).unwrap().join("audit.jsonl"),
            );
            check_run(&dir, "SAMPLE-1", r, None, &mut it);
            let codes: Vec<&str> = it.findings.iter().map(|f| f.code.as_str()).collect();
            assert_eq!(codes, ["RUN_LOG_INTACT"], "{} {:?}", r.rel, it.facts);
            assert_eq!(it.verdict, Some(Verdict::Intact));
        }
    }

    #[test]
    fn review_log_unknown_log_and_pending_timestamp() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path();
        let w = case::Writer {
            tool: "rv-imgauth".into(),
            version: "1".into(),
            run_id: "R1".into(),
            actor: "t".into(),
        };
        case::Case::open_or_create(dir, Some("C-1"), "co", &w).unwrap();
        let c = case::Case::open(dir).unwrap();
        let (_, head) = c
            .append(
                &w,
                "run_started",
                json!({"tool": "rv-imgauth", "run_dir": "runs/rv-imgauth/R1"}),
            )
            .unwrap();
        let logs = dir.join("runs/rv-imgauth/R1/logs");
        let mut log = audit::AuditLog::create(&logs, "R1", "t").unwrap();
        log.record("run_started", None, json!({})).unwrap();
        log.record(
            "case_linked",
            None,
            json!({"case_id": "C-1", "case_log_head_at_start": head}),
        )
        .unwrap();
        log.record("timestamp_pending", None, json!({})).unwrap();
        log.record("run_finished", None, json!({})).unwrap();
        c.append(
            &w,
            "run_finished",
            json!({"status": "completed", "audit_entries": 4, "audit_head": log.head()}),
        )
        .unwrap();
        crate::review::append(&logs, "Ana", "ui_map_viewed", json!({"map": "ela.png"})).unwrap();
        std::fs::write(logs.join("notes.jsonl"), "{}\n").unwrap();

        let entries = read_entries(&dir.join(CASE_LOG));
        let run = &runs_of_case(dir, &entries)[0];
        let mut it = Item::new(2, ItemKind::Run, run.rel.clone(), logs.join("audit.jsonl"));
        check_run(dir, "C-1", run, None, &mut it);
        let codes: Vec<&str> = it.findings.iter().map(|f| f.code.as_str()).collect();
        assert_eq!(
            codes,
            ["TIMESTAMP_PENDING", "UNKNOWN_LOG_FORMAT", "RUN_LOG_INTACT"]
        );
        assert!(
            it.facts
                .iter()
                .any(|(k, v)| k == "fact_review_entries" && v == "1")
        );

        // Re-anchored review log: broken; verify-log verdict broken too.
        let rp = logs.join("review.jsonl");
        let mut first: serde_json::Map<String, Value> =
            serde_json::from_str(std::fs::read_to_string(&rp).unwrap().trim()).unwrap();
        first.insert("anchor_hash".into(), json!("00".repeat(32)));
        first.insert("prev_entry_hash".into(), json!("00".repeat(32)));
        let h = audit::entry_hash(&first);
        first.insert("entry_hash".into(), json!(h));
        std::fs::write(&rp, format!("{}\n", Value::Object(first))).unwrap();
        let mut it = Item::new(2, ItemKind::Run, run.rel.clone(), logs.join("audit.jsonl"));
        check_run(dir, "C-1", run, None, &mut it);
        assert!(it.findings.iter().any(|f| f.code == "REVIEW_LOG_BROKEN"));
        assert!(!it.findings.iter().any(|f| f.code == "RUN_LOG_INTACT"));
        assert_eq!(it.verdict, Some(Verdict::Broken));
    }

    /// Review P1: the timestamp metadata JSON and its token file are both deleted from an otherwise intact run.
    /// Only the retained `timestamp_obtained` entry shows it; that must be a high finding, never RUN_LOG_INTACT.
    #[test]
    fn deleted_timestamp_token_and_metadata_is_broken() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path();
        let w = case::Writer {
            tool: "rv-rsmf".into(),
            version: "1".into(),
            run_id: "R1".into(),
            actor: "t".into(),
        };
        case::Case::open_or_create(dir, Some("C-1"), "co", &w).unwrap();
        let c = case::Case::open(dir).unwrap();
        let (_, head) = c
            .append(
                &w,
                "run_started",
                json!({"tool": "rv-rsmf", "run_dir": "runs/rv-rsmf/R1"}),
            )
            .unwrap();
        let logs = dir.join("runs/rv-rsmf/R1/logs");
        let mut log = audit::AuditLog::create(&logs, "R1", "t").unwrap();
        log.record("run_started", None, json!({})).unwrap();
        log.record(
            "case_linked",
            None,
            json!({"case_id": "C-1", "case_log_head_at_start": head}),
        )
        .unwrap();
        log.record("run_finished", None, json!({})).unwrap();
        c.append(
            &w,
            "run_finished",
            json!({"status": "completed", "audit_entries": 3, "audit_head": log.head()}),
        )
        .unwrap();
        // The token was obtained (entry kept) and then timestamp-0003.tsr + timestamp-0003.json were deleted.
        log.record(
            "timestamp_obtained",
            Some("timestamp-0003.tsr"),
            json!({"file": "timestamp-0003.tsr", "token_sha256": "ab".repeat(32), "covers_seq": 3}),
        )
        .unwrap();

        let entries = read_entries(&dir.join(CASE_LOG));
        let run = &runs_of_case(dir, &entries)[0];
        let mut it = Item::new(2, ItemKind::Run, run.rel.clone(), logs.join("audit.jsonl"));
        check_run(dir, "C-1", run, None, &mut it);
        assert_eq!(it.verdict, Some(Verdict::Broken));
        assert!(it.has_high(), "{:?}", it.findings);
        assert!(
            it.findings.iter().any(|f| f.code == "RUN_LOG_BROKEN"
                && f.params["problem"].contains("timestamp-0003.tsr")),
            "{:?}",
            it.findings
        );
        assert!(!it.findings.iter().any(|f| f.code == "RUN_LOG_INTACT"));
    }
}
