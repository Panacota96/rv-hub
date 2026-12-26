//! `rv-hub tools`, `rv-hub case`, `rv-hub launch` and `rv-hub describe`: thin renderers over the frozen core
//! (`tools::discover`, `signature`, `case_view::read_case`, `suggest::suggest`, `launch::launch_with`, `session`).
//! Wording comes from the `cli` section of `i18n/{en,es,fr}.json`; JSON output is language-neutral apart from
//! the `reason` text of each suggestion (the `reason_key` is stable).

use rv_hub_core::case_view::{CaseView, RunStatus, TimestampStatus};
use rv_hub_core::launch::{LaunchError, Spawner, launch_with};
use rv_hub_core::session::Session;
use rv_hub_core::signature::{SignatureStatus, SignatureVerifier, rakvor_root_sha256};
use rv_hub_core::suggest::{Action, Suggestion};
use rv_hub_core::tools::{DescribeSource, Source, ToolInfo};
use rv_hub_core::{TOOL_NAME, TOOL_VERSION, i18n, install, tools};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const EXIT_OK: u8 = 0;
pub const EXIT_ERROR: u8 = 1;
pub const EXIT_USAGE: u8 = 2;
pub const EXIT_FINDINGS: u8 = 3;

/// `rv-hub tools --json` (schemas/hub-tools.schema.json).
pub const SCHEMA_HUB_TOOLS: &str = "rakvor.hub-tools/1";
/// `rv-hub case --json` (schemas/hub-case.schema.json).
pub const SCHEMA_HUB_CASE: &str = "rakvor.hub-case/1";

/// Where a command prints: standard output and standard error (buffers in tests).
pub struct Out<'a> {
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
}

impl Out<'_> {
    fn line(&mut self, s: &str) {
        let _ = writeln!(self.out, "{s}");
    }
    /// A line with text taken from a case folder.
    fn text(&mut self, s: &str) {
        self.line(&rv_hub_core::casepath::printable(s));
    }
    fn eline(&mut self, s: &str) {
        let _ = writeln!(self.err, "{s}");
    }
}

/// CLI wording (`cli` section) in `lang`, with `%{name}` placeholders filled.
pub fn tr(lang: &str, key: &str, params: &[(&str, String)]) -> String {
    let p: BTreeMap<String, String> = params
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect();
    i18n::fill(&i18n::catalog(lang).text("cli", key), &p)
}

fn t(lang: &str, key: &str) -> String {
    tr(lang, key, &[])
}

/// True when the signature can be checked on this system (Authenticode: Windows only).
pub fn signature_check_available() -> bool {
    cfg!(windows)
}

/// A signature that makes `tools` exit 3: signed under another root, or a signature that does not verify.
pub fn is_bad_signature(s: &SignatureStatus) -> bool {
    matches!(
        s,
        SignatureStatus::SignedOtherRoot { .. } | SignatureStatus::Invalid { .. }
    )
}

fn source_key(s: &Source) -> &'static str {
    match s {
        Source::Registry { .. } => "registry",
        Source::LocalPrograms => "local_programs",
        Source::Path => "path",
        Source::UserFolder => "user_folder",
    }
}

fn sig_label(lang: &str, s: &SignatureStatus) -> String {
    t(lang, &format!("sig_{}", s.key()))
}

/// The executables of a tool that exist, with their signature: ("cli"|"gui", path, status).
fn exes(t: &ToolInfo) -> Vec<(&'static str, &PathBuf, &SignatureStatus)> {
    let mut v = Vec::new();
    if let Some(p) = &t.cli_exe {
        v.push(("cli", p, &t.cli_signature));
    }
    if let Some(p) = &t.gui_exe {
        v.push(("gui", p, &t.gui_signature));
    }
    v
}

/// One signature label for a tool: the common status, or "cli: …, gui: …" when they differ.
fn tool_sig_label(lang: &str, tool: &ToolInfo) -> String {
    let e = exes(tool);
    match e.as_slice() {
        [] => t(lang, "sig_not_checked"),
        [(_, _, s)] => sig_label(lang, s),
        [(_, _, a), (_, _, b)] if a.key() == b.key() => sig_label(lang, a),
        _ => e
            .iter()
            .map(|(k, _, s)| i18n::label_value(lang, k, &sig_label(lang, s)))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

fn table(rows: &[Vec<String>]) -> Vec<String> {
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..cols)
        .map(|c| {
            rows.iter()
                .filter_map(|r| r.get(c))
                .map(|s| s.chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    rows.iter()
        .map(|r| {
            let mut line = String::new();
            for (i, cell) in r.iter().enumerate() {
                if i + 1 == r.len() {
                    line.push_str(cell);
                } else {
                    let pad = widths[i].saturating_sub(cell.chars().count());
                    line.push_str(cell);
                    line.push_str(&" ".repeat(pad + 2));
                }
            }
            line.trim_end().to_string()
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------------------------
// tools

pub struct ToolsArgs {
    pub json: bool,
    pub check_signatures: bool,
    /// `--check-updates`: the latest release of every tool (rv_hub_core::releases).
    pub check_updates: bool,
    pub lang: String,
}

fn signature_json(s: &SignatureStatus) -> Value {
    serde_json::to_value(s).unwrap_or(Value::Null)
}

fn exe_json(
    tool: &ToolInfo,
    exe: &Option<PathBuf>,
    sha: &Option<String>,
    s: &SignatureStatus,
) -> Value {
    match exe {
        None => Value::Null,
        Some(p) => json!({
            "path": p.display().to_string(),
            "sha256": sha,
            "signature": signature_json(s),
            "finding": s.finding(&tool.tool, p),
        }),
    }
}

/// The `rakvor.hub-tools/1` document.
pub fn tools_json(found: &[ToolInfo], session: Option<&Session>, exit_code: u8) -> Value {
    let mut counts: BTreeMap<&str, u64> = [
        "signed_rakvor",
        "signed_other_root",
        "invalid",
        "unsigned",
        "not_checked",
    ]
    .iter()
    .map(|k| (*k, 0))
    .collect();
    let mut list = Vec::new();
    for t in found {
        for (_, _, s) in exes(t) {
            *counts.entry(s.key()).or_default() += 1;
        }
        list.push(json!({
            "tool": t.tool,
            "title": t.title,
            "version": t.version,
            "role": t.describe.role,
            "main_verb": t.describe.main_verb,
            "dir": t.dir.display().to_string(),
            "sources": t.sources.iter().map(source_key).collect::<Vec<_>>(),
            "describe_source": t.describe_source,
            "describe_problem": t.describe_problem.as_ref().map(|p| p.to_string()),
            "cli": exe_json(t, &t.cli_exe, &t.cli_sha256, &t.cli_signature),
            "gui": exe_json(t, &t.gui_exe, &t.gui_sha256, &t.gui_signature),
            "findings": t.findings(),
            "warnings": t.warnings,
        }));
    }
    let not_installed: Vec<&str> = tools::KNOWN_TOOLS
        .iter()
        .copied()
        .filter(|k| !found.iter().any(|t| t.tool == *k))
        .collect();
    json!({
        "schema": SCHEMA_HUB_TOOLS,
        "hub": {"tool": TOOL_NAME, "version": TOOL_VERSION},
        "generated_utc": rv_hub_core::time::utc_now(),
        "signature_check": if signature_check_available() { "authenticode_rakvor_root" } else { "not_available" },
        "rakvor_root_sha256": rakvor_root_sha256(),
        "tools": list,
        "not_installed": not_installed,
        "signature_counts": counts,
        "session_log": session.map(|s| s.audit_path().display().to_string()),
        "exit_code": exit_code,
    })
}

/// The text lines of `--check-updates`: one line per tool with a newer release, then the tools that could not be
/// checked (or the off switch).
fn update_lines(lang: &str, u: &Value) -> Vec<String> {
    if u["disabled"].as_bool() == Some(true) {
        return vec![t(lang, "updates_off")];
    }
    let mut out = Vec::new();
    let mut failed: Vec<(String, String)> = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    if let Some(tools) = u["tools"].as_object() {
        for (tool, v) in tools {
            let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
            match v["status"].as_str() {
                Some("available") => out.push(tr(
                    lang,
                    "update_available",
                    &[
                        ("tool", tool.clone()),
                        ("latest", s("latest")),
                        ("installed", s("installed")),
                        ("url", s("url")),
                    ],
                )),
                Some("unknown_version") => unknown.push(tool.clone()),
                _ if v["reason"].is_string() => failed.push((tool.clone(), s("reason"))),
                _ => {}
            }
        }
    }
    if out.is_empty() && failed.is_empty() && unknown.is_empty() {
        out.push(t(lang, "updates_none"));
    }
    if !unknown.is_empty() {
        out.push(tr(
            lang,
            "updates_unknown",
            &[("tools", unknown.join(", "))],
        ));
    }
    if let Some((first, reason)) = failed.first() {
        out.push(tr(
            lang,
            "updates_failed",
            &[
                ("n", failed.len().to_string()),
                ("tool", first.clone()),
                ("reason", reason.clone()),
            ],
        ));
    }
    out
}

/// `rv-hub tools`: the inventory table (or JSON), warnings for unsigned executables, exit 3 for a bad signature.
/// The call is recorded in the hub session log (`tools_listed`).
pub fn tools_cmd(
    a: &ToolsArgs,
    found: &[ToolInfo],
    user_folders: &[PathBuf],
    session: &mut Session,
    w: &mut Out,
) -> u8 {
    let lang = a.lang.as_str();
    let bad = found
        .iter()
        .any(|t| exes(t).iter().any(|(_, _, s)| is_bad_signature(s)));
    let code = if bad { EXIT_FINDINGS } else { EXIT_OK };

    let record = json!({
        "user_folders": user_folders.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
        "tools": found.iter().map(|t| json!({
            "tool": t.tool, "version": t.version, "dir": t.dir.display().to_string(),
            "cli_sha256": t.cli_sha256, "gui_sha256": t.gui_sha256,
            "cli_signature": t.cli_signature, "gui_signature": t.gui_signature,
            "describe_source": t.describe_source,
        })).collect::<Vec<_>>(),
        "exit_code": code,
        "update_check": a.check_updates,
    });
    if let Err(e) = session.record("tools_listed", record) {
        w.eline(&format!("error: {e}"));
        return EXIT_ERROR;
    }

    let updates = a.check_updates.then(|| {
        let installed: BTreeMap<String, Option<String>> = found
            .iter()
            .map(|t| (t.tool.clone(), t.version.clone()))
            .chain(std::iter::once((
                TOOL_NAME.to_string(),
                Some(TOOL_VERSION.to_string()),
            )))
            .collect();
        rv_hub_core::releases::json(&installed, rv_hub_core::releases::latest_all().as_ref())
    });
    if a.json {
        let mut doc = tools_json(found, Some(session), code);
        if let Some(u) = &updates {
            doc["updates"] = u.clone();
        }
        w.line(&serde_json::to_string_pretty(&doc).unwrap_or_default());
        return code;
    }
    {
        let mut rows = vec![
            [
                "col_tool",
                "col_version",
                "col_source",
                "col_signature",
                "col_path",
            ]
            .iter()
            .map(|k| t(lang, k))
            .collect::<Vec<_>>(),
        ];
        for tool in found {
            let mut src: Vec<String> = tool
                .sources
                .iter()
                .map(|s| t(lang, &format!("src_{}", source_key(s))))
                .collect();
            if tool.describe_source == DescribeSource::Builtin {
                src.push(t(lang, "src_builtin"));
            }
            rows.push(vec![
                tool.tool.clone(),
                tool.version.clone().unwrap_or_else(|| t(lang, "unknown")),
                src.join("+"),
                tool_sig_label(lang, tool),
                tool.dir.display().to_string(),
            ]);
        }
        for k in tools::KNOWN_TOOLS {
            if !found.iter().any(|x| x.tool == k) {
                rows.push(vec![
                    k.to_string(),
                    t(lang, "none"),
                    t(lang, "src_builtin"),
                    t(lang, "sig_not_installed"),
                    t(lang, "none"),
                ]);
            }
        }
        for l in table(&rows) {
            w.line(&l);
        }
        w.line("");
        let check = if signature_check_available() {
            t(lang, "check_windows")
        } else {
            t(lang, "check_unavailable")
        };
        if found.is_empty() {
            w.line(&t(lang, "tools_none"));
        } else {
            w.line(&tr(
                lang,
                "tools_found",
                &[("n", found.len().to_string()), ("check", check)],
            ));
        }
        if a.check_signatures {
            w.line(&tr(lang, "sig_title", &[("root", rakvor_root_sha256())]));
            for tool in found {
                for (kind, p, s) in exes(tool) {
                    let detail = match s {
                        SignatureStatus::SignedOtherRoot { root_sha256 } => {
                            format!(" root {root_sha256}")
                        }
                        SignatureStatus::Invalid { reason }
                        | SignatureStatus::NotChecked { reason } => format!(" ({reason})"),
                        _ => String::new(),
                    };
                    let code = s
                        .finding(&tool.tool, p)
                        .map(|f| format!(" [{} {}]", f.code, f.severity.key()))
                        .unwrap_or_default();
                    w.line(&format!(
                        "  {} {kind}{}{}{code}{detail}  {}",
                        tool.tool,
                        i18n::colon(lang),
                        sig_label(lang, s),
                        p.display()
                    ));
                }
            }
        }
        w.line(&tr(
            lang,
            "session_log",
            &[("path", session.audit_path().display().to_string())],
        ));
    }
    for tool in found {
        for (_, p, s) in exes(tool) {
            let exe = p.display().to_string();
            match s {
                SignatureStatus::Unsigned => w.eline(&tr(
                    lang,
                    "warn_unsigned",
                    &[("tool", tool.tool.clone()), ("exe", exe)],
                )),
                s if is_bad_signature(s) => w.eline(&tr(
                    lang,
                    "err_bad_signature",
                    &[
                        ("tool", tool.tool.clone()),
                        ("status", sig_label(lang, s)),
                        ("exe", exe),
                    ],
                )),
                _ => {}
            }
        }
        for warning in &tool.warnings {
            w.eline(&tr(
                lang,
                "warn_tool",
                &[("tool", tool.tool.clone()), ("warning", warning.clone())],
            ));
        }
        if let (DescribeSource::Builtin, Some(p)) = (tool.describe_source, &tool.describe_problem)
            && !a.json
        {
            w.eline(&tr(
                lang,
                "describe_builtin",
                &[("tool", tool.tool.clone()), ("problem", p.to_string())],
            ));
        }
    }
    if let Some(u) = &updates {
        w.line("");
        for l in update_lines(lang, u) {
            w.line(&l);
        }
    }
    code
}

// ---------------------------------------------------------------------------------------------------------------
// case

pub struct CaseArgs {
    pub case_dir: PathBuf,
    pub json: bool,
    pub lang: String,
    /// `--evidence-dir`: where registered evidence is now, for the suggestions.
    pub evidence_dirs: Vec<PathBuf>,
}

fn run_status_key(s: RunStatus) -> &'static str {
    match s {
        RunStatus::Completed => "st_completed",
        RunStatus::Cancelled => "st_cancelled",
        RunStatus::Failed => "st_failed",
        RunStatus::Running => "st_running",
        RunStatus::NotInCaseLog => "st_not_in_case_log",
    }
}

fn ts_key(s: TimestampStatus) -> &'static str {
    match s {
        TimestampStatus::Obtained => "ts_obtained",
        TimestampStatus::Pending => "ts_pending",
        TimestampStatus::Off => "ts_off",
        TimestampStatus::Unknown => "ts_unknown",
    }
}

fn reason(lang: &str, s: &Suggestion) -> String {
    i18n::catalog(lang).text("suggest", &s.reason_key)
}

/// The `rakvor.hub-case/1` document.
pub fn case_json(v: &CaseView, suggestions: &[Suggestion], lang: &str) -> Value {
    json!({
        "schema": SCHEMA_HUB_CASE,
        "hub": {"tool": TOOL_NAME, "version": TOOL_VERSION},
        "generated_utc": rv_hub_core::time::utc_now(),
        "lang": lang,
        "case_dir": v.dir.display().to_string(),
        "case_id": v.case_id,
        "jurisdiction": v.jurisdiction,
        "created_utc": v.created_utc,
        "case_log_intact": v.case_log_intact,
        "evidence_count": v.evidence.len(),
        "evidence": v.evidence.iter().map(|e| json!({
            "evidence_id": e.evidence_id, "file_name": e.file_name, "path": e.path, "size": e.size,
            "hashes": e.hashes, "registered_utc": e.registered_utc, "registered_by_tool": e.registered_by_tool,
            "examined_by": e.examined_by, "superseded_by": e.superseded_by,
        })).collect::<Vec<_>>(),
        "runs": v.runs.iter().map(|r| json!({
            "tool": r.tool, "run_id": r.run_id, "run_dir": r.run_dir, "version": r.version,
            "status": r.status, "started_utc": r.started_utc, "finished_utc": r.finished_utc,
            "folder_present": r.folder_present, "evidence_ids": r.evidence_ids, "items": r.items,
            "severity": r.severity, "timestamp": r.timestamp,
        })).collect::<Vec<_>>(),
        "severity": v.severity,
        "timestamps": v.timestamps,
        "problems": v.problems,
        "suggestions": suggestions.iter().map(|s| json!({
            "tool": s.tool, "action": s.action, "reason_key": s.reason_key, "reason": reason(lang, s),
            "evidence_ids": s.evidence_ids, "run_dirs": s.run_dirs,
        })).collect::<Vec<_>>(),
    })
}

/// `rv-hub case`: the read-only dashboard summary. Reads the case through `case_view::read_case` and the
/// suggestions through `suggest::suggest`; never writes anything (not even the session log).
pub fn case_cmd(a: &CaseArgs, catalog: &[tools::Describe], w: &mut Out) -> u8 {
    let lang = a.lang.as_str();
    if !a.case_dir.is_dir() {
        w.eline(&tr(
            lang,
            "not_a_dir",
            &[("path", a.case_dir.display().to_string())],
        ));
        return EXIT_USAGE;
    }
    let view = rv_hub_core::case_view::read_case(&a.case_dir);
    let suggestions = rv_hub_core::suggest::suggest_with(&view, catalog, &a.evidence_dirs);
    let code = if view.case_id.is_some() {
        EXIT_OK
    } else {
        EXIT_ERROR
    };
    if a.json {
        w.line(
            &serde_json::to_string_pretty(&case_json(&view, &suggestions, lang))
                .unwrap_or_default(),
        );
        return code;
    }
    let none = t(lang, "none");
    match &view.case_id {
        Some(id) => w.text(&tr(
            lang,
            "case_header",
            &[
                ("case_id", id.clone()),
                (
                    "jurisdiction",
                    match view.jurisdiction.as_deref() {
                        Some("co") => t(lang, "jur_co"),
                        Some("fr") => t(lang, "jur_fr"),
                        Some(o) => o.to_string(),
                        None => none.clone(),
                    },
                ),
                ("created", view.created_utc.clone().unwrap_or(none.clone())),
            ],
        )),
        None => w.text(&t(lang, "case_none")),
    }
    w.text(&format!("  {}", a.case_dir.display()));
    w.text(&tr(
        lang,
        "evidence_count",
        &[("n", view.evidence.len().to_string())],
    ));
    if view.case_id.is_some() && view.evidence.is_empty() {
        w.text(&format!("  {}", t(lang, "evidence_none_collected")));
    }
    w.text(&t(
        lang,
        match view.case_log_intact {
            Some(true) => "case_log_intact",
            Some(false) => "case_log_broken",
            None => "case_log_none",
        },
    ));
    let sv = &view.severity;
    w.text(&tr(
        lang,
        "totals",
        &[
            ("high", sv.high.to_string()),
            ("medium", sv.medium.to_string()),
            ("low", sv.low.to_string()),
            ("info", sv.info.to_string()),
        ],
    ));
    w.text("");
    if view.runs.is_empty() {
        w.text(&t(lang, "runs_none"));
    } else {
        w.text(&t(lang, "runs_title"));
        let mut rows = vec![
            [
                "col_tool",
                "col_run_id",
                "col_time",
                "col_status",
                "col_findings",
                "col_timestamp",
            ]
            .iter()
            .map(|k| t(lang, k))
            .collect::<Vec<_>>(),
        ];
        for r in &view.runs {
            rows.push(vec![
                r.tool.clone(),
                r.run_id.clone(),
                r.started_utc.clone().unwrap_or(none.clone()),
                t(lang, run_status_key(r.status)),
                r.severity
                    .map(|s| format!("{}/{}/{}/{}", s.high, s.medium, s.low, s.info))
                    .unwrap_or(none.clone()),
                t(lang, ts_key(r.timestamp)),
            ]);
        }
        for l in table(&rows) {
            w.text(&format!("  {l}"));
        }
    }
    w.text("");
    if view.problems.is_empty() {
        w.text(&t(lang, "problems_none"));
    } else {
        w.text(&t(lang, "problems_title"));
        for p in &view.problems {
            w.text(&format!("  - {p}"));
        }
    }
    w.text("");
    w.text(&format!(
        "{}{}",
        i18n::catalog(lang).text("suggest", "title"),
        i18n::colon(lang).trim_end()
    ));
    if suggestions.is_empty() {
        w.text(&format!("  {}", t(lang, "suggest_none")));
    }
    for s in &suggestions {
        let what = match s.action {
            Action::Launch => format!("rv-hub launch {}", s.tool),
            Action::Timestamp => format!("{} timestamp", s.tool),
        };
        let mut extra = Vec::new();
        if !s.evidence_ids.is_empty() {
            extra.push(tr(
                lang,
                "suggest_items",
                &[("ids", s.evidence_ids.join(", "))],
            ));
        }
        if !s.run_dirs.is_empty() {
            extra.push(tr(lang, "suggest_runs", &[("runs", s.run_dirs.join(", "))]));
        }
        let extra = if extra.is_empty() {
            String::new()
        } else {
            format!(" ({})", extra.join("; "))
        };
        w.text(&format!(
            "  - {}{extra}",
            i18n::label_value(lang, &what, &reason(lang, s))
        ));
    }
    code
}

// ---------------------------------------------------------------------------------------------------------------
// launch

pub struct LaunchArgs {
    pub tool: String,
    pub case_dir: PathBuf,
    pub yes_untrusted: bool,
    pub lang: String,
}

/// The installation `launch` uses when a tool is found more than once: a Rakvor-signed GUI first, then by
/// source (registry, install folder, PATH, added folder), then by folder.
pub fn pick<'a>(found: &'a [ToolInfo], tool: &str) -> Option<&'a ToolInfo> {
    let mut c: Vec<&ToolInfo> = found
        .iter()
        .filter(|t| t.tool == tool && t.gui_exe.is_some())
        .collect();
    c.sort_by(|a, b| {
        (!a.gui_signature.is_rakvor(), a.sources.iter().min(), &a.dir).cmp(&(
            !b.gui_signature.is_rakvor(),
            b.sources.iter().min(),
            &b.dir,
        ))
    });
    c.first().copied()
}

/// `rv-hub launch`: starts the tool's GUI on the case through `launch::launch_with` and prints the pid.
/// A tool that is not Rakvor-signed is refused (exit 3) unless `yes_untrusted`; the refusal and the
/// confirmation are both recorded in the session log.
pub fn launch_cmd(
    a: &LaunchArgs,
    found: &[ToolInfo],
    session: &mut Session,
    verifier: &dyn SignatureVerifier,
    spawner: &dyn Spawner,
    w: &mut Out,
) -> u8 {
    let lang = a.lang.as_str();
    let known =
        tools::KNOWN_TOOLS.contains(&a.tool.as_str()) || found.iter().any(|t| t.tool == a.tool);
    if !known {
        w.eline(&tr(
            lang,
            "launch_unknown_tool",
            &[
                ("tool", a.tool.clone()),
                ("known", tools::KNOWN_TOOLS.join(", ")),
            ],
        ));
        return EXIT_USAGE;
    }
    let Some(tool) = pick(found, &a.tool) else {
        w.eline(&tr(lang, "launch_not_found", &[("tool", a.tool.clone())]));
        return EXIT_ERROR;
    };
    match launch_with(
        session,
        tool,
        &a.case_dir,
        a.yes_untrusted,
        verifier,
        spawner,
    ) {
        Ok(l) => {
            if !l.signature.is_rakvor() {
                w.eline(&tr(
                    lang,
                    "launch_untrusted",
                    &[
                        ("tool", l.tool.clone()),
                        ("status", sig_label(lang, &l.signature)),
                    ],
                ));
            }
            // A collection tool (rv-triage) is never opened on the case (`launch`): it starts with no arguments.
            let ok_key = if tool.describe.role.takes_case() {
                "launch_ok"
            } else {
                "launch_ok_collection"
            };
            w.line(&tr(
                lang,
                ok_key,
                &[
                    ("tool", l.tool.clone()),
                    (
                        "version",
                        l.version.clone().unwrap_or_else(|| t(lang, "unknown")),
                    ),
                    ("pid", l.pid.to_string()),
                    ("case", l.case_dir.display().to_string()),
                ],
            ));
            w.line(&tr(
                lang,
                "launch_exe",
                &[
                    ("exe", l.exe.display().to_string()),
                    ("sha256", l.exe_sha256.clone()),
                    ("status", sig_label(lang, &l.signature)),
                ],
            ));
            w.line(&format!("pid {}", l.pid));
            w.line(&tr(
                lang,
                "session_log",
                &[("path", session.audit_path().display().to_string())],
            ));
            EXIT_OK
        }
        Err(e) => {
            let code = match &e {
                LaunchError::NeedsConfirmation(_) | LaunchError::Changed { .. } => EXIT_FINDINGS,
                LaunchError::NotACase(_) => EXIT_USAGE,
                LaunchError::MissingExe(_) | LaunchError::Spawn(_) | LaunchError::Audit(_) => {
                    EXIT_ERROR
                }
            };
            if code == EXIT_FINDINGS {
                // The core records confirmations and launches; a refusal is recorded here.
                let _ = session.record(
                    "tool_launch_refused",
                    json!({"tool": tool.tool, "version": tool.version,
                           "exe": tool.gui_exe.as_ref().map(|p| p.display().to_string()),
                           "case_dir": a.case_dir.display().to_string(), "reason": e.to_string()}),
                );
            }
            let key = match &e {
                LaunchError::NeedsConfirmation(_) => "launch_refused",
                LaunchError::Changed { .. } => "launch_changed",
                _ => "launch_error",
            };
            w.eline(&tr(lang, key, &[("reason", e.to_string())]));
            code
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// describe

/// The hub's self-description, in the same `rakvor.describe/1` schema as the tools
/// (schemas/describe.schema.json). The schema's role enum has no `hub`: the hub is recorded in the case log as
/// an analysis tool (`CASE_ROLE`), so its role is `analysis`. serde_json sorts the keys.
pub fn describe() -> Value {
    json!({
        "schema": tools::SCHEMA_DESCRIBE,
        "tool": TOOL_NAME,
        "title": "RV Hub",
        "version": TOOL_VERSION,
        "role": "analysis",
        "main_verb": "verify",
        // The hub's input is a case folder; the files it reads directly are the case's JSON documents and
        // JSON Lines logs (case.json, registry.json, case-log.jsonl, audit.jsonl, review.jsonl).
        "accepts": {"extensions": ["json", "jsonl"], "signatures": []},
        "case_formats": [rv_hub_core::case::SCHEMA_CASE],
        "log_formats": [tools::LOG_AUDIT],
        "cli_exe": format!("{TOOL_NAME}.exe"),
        "gui_exe": format!("{TOOL_NAME}-gui.exe"),
        "exit_codes": {
            "0": "Completed; no high-severity finding (the case verifies).",
            "1": "Runtime error (case log locked, output not writable, session log not writable, tool not installed, download failed, release check turned off, installer cancelled or failed, ...).",
            "2": "Usage error (unknown option, bad value, not a case folder, case of another case, unknown tool, a tool RV Hub does not install).",
            "3": "Completed with at least one high-severity finding, a tool with a bad signature, a launch refused for an untrusted tool, or an installer refused (SHA-256 not in SHA256SUMS, or not signed under the Rakvor root).",
            "130": "Cancelled with Ctrl+C; partial reports and the cancellation are in the audit log."
        }
    })
}

/// Arguments of `rv-hub install`.
pub struct InstallArgs {
    pub tool: String,
    pub download_only: bool,
    /// Install even when the installed version is the latest release or newer (a reinstall or a downgrade).
    pub reinstall: bool,
    /// The installed version of the tool (None: not installed, or not readable).
    pub installed: Option<String>,
}

/// What `rv-hub install` needs from outside (real: HTTPS, the OS signature check, the system temp folder).
pub struct InstallEnv<'a> {
    pub off: bool,
    pub temp_root: &'a Path,
    pub fetcher: &'a dyn install::Fetcher,
    pub verifier: &'a dyn SignatureVerifier,
    /// Start the installer (false in tests: the run stops after the checks, as with --download-only).
    pub can_start: bool,
}

/// `rv-hub install TOOL`: latest release, SHA256SUMS, Rakvor signature, then the interactive installer (see
/// `rv_hub_core::install`). Every step goes to the session log. Exit 0 installed (or downloaded and verified with
/// --download-only), 1 runtime error (turned off, network, disk, installer failed or cancelled), 2 unknown tool,
/// 3 refused (checksum or signature).
pub fn install_cmd(
    a: &InstallArgs,
    env: &InstallEnv,
    record: &mut dyn FnMut(&str, Value) -> Result<(), String>,
    w: &mut Out,
) -> u8 {
    let mut log = |action: &str, d: Value| record(action, d);
    let version = match install::latest_for(&a.tool, env.off, env.fetcher) {
        Ok(v) => v,
        Err(e) => {
            let _ = log(
                "install_failed",
                json!({"tool": a.tool, "code": e.key(), "reason": e.to_string()}),
            );
            w.eline(&format!("error: {e}"));
            if let install::InstallError::UnknownTool(_) = e {
                w.eline(&format!(
                    "known tools: {}",
                    install::installable_tools().join(", ")
                ));
            }
            return e.exit_code();
        }
    };
    if !a.reinstall && !install::needed(a.installed.as_deref(), &version) {
        let inst = a.installed.clone().unwrap_or_default();
        let _ = log(
            "install_not_needed",
            json!({"tool": a.tool, "installed": inst, "latest": version}),
        );
        w.line(&format!(
            "{} {inst} is installed and the latest release is {version}: nothing to do (--reinstall installs {version} anyway)",
            a.tool
        ));
        return EXIT_OK;
    }
    w.line(&format!(
        "{} {version}: downloading {} and SHA256SUMS",
        a.tool,
        install::installer_name(&a.tool, &version)
    ));
    // Every step before the start is recorded first; a session log that cannot be written stops it (exit 1).
    let mut p = match install::prepare(
        &a.tool,
        &version,
        env.off,
        env.temp_root,
        env.fetcher,
        env.verifier,
        &mut log,
    ) {
        Ok(p) => p,
        Err(e) => {
            w.eline(&format!("error: {e}"));
            return e.exit_code();
        }
    };
    w.line(&format!(
        "OK  SHA-256 {} matches SHA256SUMS ({} bytes)",
        p.sha256, p.bytes
    ));
    w.line("OK  signed under the Rakvor root");
    if a.download_only || !env.can_start {
        p.lock = None;
        w.line(&format!(
            "verified installer (not started; verified now, not when you start it later): {}",
            p.installer.display()
        ));
        return match log(
            "install_download_kept",
            json!({"tool": p.tool, "version": p.version, "installer": p.installer.display().to_string()}),
        ) {
            Ok(()) => EXIT_OK,
            Err(e) => {
                w.eline(&format!("error: {}", install::InstallError::Audit(e)));
                EXIT_ERROR
            }
        };
    }
    let child = match install::start(&mut p, &mut log) {
        Ok(c) => c,
        Err(e) => {
            install::finish(p, env.temp_root, &mut log);
            w.eline(&format!("error: {e}"));
            return e.exit_code();
        }
    };
    if p.tool == TOOL_NAME {
        // The hub's installer replaces this program: do not hold it open. The download folder is deleted by a
        // later install (rv_hub_core::install::clean_stale).
        let r = log("install_handed_over", install::handed_over(&p, true));
        w.line("RV Hub's installer is open: follow it. This command ends now so the installer can replace it.");
        return match r {
            Ok(()) => EXIT_OK,
            Err(e) => {
                w.eline(&format!("error: {}", install::InstallError::Audit(e)));
                EXIT_ERROR
            }
        };
    }
    w.line("installer started: follow it (accept the licence, choose the options)");
    match install::wait_and_clean(p, child, env.temp_root, &mut log) {
        Some(0) => {
            w.line(&format!("{} {version} installed", a.tool));
            EXIT_OK
        }
        c => {
            w.eline(&format!(
                "error: the installer ended with exit code {} (cancelled or failed): nothing else was changed",
                c.map_or("none".to_string(), |c| c.to_string())
            ));
            EXIT_ERROR
        }
    }
}

/// Hashes of every file under `dir` (relative path → SHA-256): used by tests and by `case` callers to prove
/// that nothing was written.
pub fn tree_sha256(dir: &Path) -> BTreeMap<String, String> {
    fn walk(base: &Path, d: &Path, out: &mut BTreeMap<String, String>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, out);
            } else if let Some(h) = tools::sha256_of(&p) {
                let rel = p
                    .strip_prefix(base)
                    .unwrap_or(&p)
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(rel, h);
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

#[cfg(test)]
mod update_lines_tests {
    use super::update_lines;
    use serde_json::json;

    /// A tool whose installed version is unknown is reported, never counted as up to date (rv-hub#53 review).
    #[test]
    fn unknown_versions_are_not_up_to_date() {
        let u = json!({"checked": true, "disabled": false, "tools": {
            "rv-hashinv": {"status": "unknown_version", "installed": null, "latest": "0.5.1"},
            "rv-hub": {"status": "up_to_date", "installed": "0.6.3", "latest": "0.6.3"},
        }});
        let l = update_lines("en", &u);
        assert!(
            l.iter().all(|x| !x.contains("every installed tool")),
            "{l:?}"
        );
        assert!(
            l.iter()
                .any(|x| x.contains("unknown") && x.contains("rv-hashinv")),
            "{l:?}"
        );
        let ok = json!({"checked": true, "disabled": false, "tools": {
            "rv-hub": {"status": "up_to_date", "installed": "0.6.3", "latest": "0.6.3"},
            "rv-pdfauth": {"status": "not_installed", "installed": null, "latest": "0.4.3"},
        }});
        assert_eq!(update_lines("en", &ok).len(), 1);
        assert!(update_lines("en", &ok)[0].contains("every installed tool"));
        let av = json!({"checked": true, "disabled": false, "tools": {
            "rv-timeline": {"status": "available", "installed": "0.2.3", "latest": "0.3.0",
                            "url": "https://github.com/Panacota96/rv-timeline/releases/tag/v0.3.0"},
        }});
        assert!(update_lines("fr", &av)[0].contains("0.3.0"));
        assert!(update_lines("en", &json!({"disabled": true}))[0].contains("turned off"));
    }
}

#[cfg(test)]
mod install_tests {
    use super::*;
    use rv_hub_core::hash::{HashAlgo, hash_bytes};
    use rv_hub_core::signature::StaticVerifier;

    const BODY: &[u8] = b"MZ fake installer";

    /// A release that only exists in memory (no network in tests).
    struct Release {
        sums: String,
    }

    impl install::Fetcher for Release {
        fn get(&self, url: &str, _max: u64) -> Result<Vec<u8>, String> {
            if url.ends_with("/SHA256SUMS") {
                Ok(self.sums.clone().into_bytes())
            } else if url.ends_with("/rv-report-0.3.3-windows-x64-setup.exe") {
                Ok(BODY.to_vec())
            } else {
                Err("404".into())
            }
        }
        fn latest(&self, _tool: &str) -> Result<String, String> {
            Ok("0.3.3".into())
        }
    }

    fn run(tool: &str, sums: &str, status: SignatureStatus) -> (u8, String, String, Vec<String>) {
        let data = tempfile::tempdir().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let mut s = Session::start(data.path(), "Examiner Test", "cli", &[]).unwrap();
        let env = InstallEnv {
            off: false,
            temp_root: temp.path(),
            fetcher: &Release { sums: sums.into() },
            verifier: &StaticVerifier::always(status),
            can_start: false,
        };
        let (mut out, mut err) = (vec![], vec![]);
        let code = install_cmd(
            &InstallArgs {
                tool: tool.into(),
                download_only: true,
                reinstall: false,
                installed: None,
            },
            &env,
            &mut |a, d| s.record(a, d).map(|_| ()),
            &mut Out {
                out: &mut out,
                err: &mut err,
            },
        );
        let actions = std::fs::read_to_string(s.audit_path())
            .unwrap()
            .lines()
            .map(|l| {
                serde_json::from_str::<Value>(l).unwrap()["action"]
                    .as_str()
                    .unwrap()
                    .to_string()
            })
            .collect();
        assert!(rv_hub_core::audit::verify(&s.audit_path()).is_ok());
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
            actions,
        )
    }

    fn sums() -> String {
        format!(
            "{} *./rv-report-0.3.3-windows-x64-setup.exe\n",
            hash_bytes(BODY, HashAlgo::Sha256)
        )
    }

    #[test]
    fn download_only_verifies_and_records_every_step() {
        let (code, out, _, actions) = run("rv-report", &sums(), SignatureStatus::SignedRakvor);
        assert_eq!(code, EXIT_OK);
        assert!(
            out.contains("matches SHA256SUMS") && out.contains("not started"),
            "{out}"
        );
        for a in [
            "install_requested",
            "install_downloaded",
            "install_checksum_checked",
            "install_signature_checked",
            "install_download_kept",
        ] {
            assert!(actions.iter().any(|x| x == a), "{a} in {actions:?}");
        }
    }

    #[test]
    fn the_same_or_an_older_release_needs_reinstall() {
        let temp = tempfile::tempdir().unwrap();
        let env = InstallEnv {
            off: false,
            temp_root: temp.path(),
            fetcher: &Release { sums: sums() },
            verifier: &StaticVerifier::always(SignatureStatus::SignedRakvor),
            can_start: false,
        };
        let mut steps = vec![];
        for (installed, reinstall, fetched) in [
            ("0.3.3", false, false),
            ("0.4.0", false, false),
            ("0.3.2", false, true),
            ("0.3.3", true, true),
        ] {
            let (mut out, mut err) = (vec![], vec![]);
            let code = install_cmd(
                &InstallArgs {
                    tool: "rv-report".into(),
                    download_only: true,
                    reinstall,
                    installed: Some(installed.into()),
                },
                &env,
                &mut |a, _| {
                    steps.push(a.to_string());
                    Ok(())
                },
                &mut Out {
                    out: &mut out,
                    err: &mut err,
                },
            );
            let out = String::from_utf8(out).unwrap();
            assert_eq!(code, EXIT_OK, "{installed} {reinstall}");
            assert_eq!(
                out.contains("OK  SHA-256"),
                fetched,
                "{installed} {reinstall}: {out}"
            );
        }
        assert_eq!(
            steps.iter().filter(|a| *a == "install_not_needed").count(),
            2
        );
    }

    #[test]
    fn a_session_log_that_cannot_be_written_stops_before_any_download() {
        let temp = tempfile::tempdir().unwrap();
        let env = InstallEnv {
            off: false,
            temp_root: temp.path(),
            fetcher: &Release { sums: sums() },
            verifier: &StaticVerifier::always(SignatureStatus::SignedRakvor),
            can_start: false,
        };
        let (mut out, mut err) = (vec![], vec![]);
        let code = install_cmd(
            &InstallArgs {
                tool: "rv-report".into(),
                download_only: false,
                reinstall: false,
                installed: None,
            },
            &env,
            &mut |_, _| Err("disk full".to_string()),
            &mut Out {
                out: &mut out,
                err: &mut err,
            },
        );
        let err = String::from_utf8(err).unwrap();
        assert_eq!(code, EXIT_ERROR);
        assert!(err.contains("session log cannot be written"), "{err}");
        assert!(!String::from_utf8(out).unwrap().contains("OK  SHA-256"));
        assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 0);
    }

    #[test]
    fn refusals_and_unknown_tools_have_their_exit_codes() {
        let (code, _, err, actions) = run("rv-report", &sums(), SignatureStatus::Unsigned);
        assert_eq!(code, EXIT_FINDINGS);
        assert!(err.contains("not signed under the Rakvor root"), "{err}");
        assert_eq!(actions.last().map(String::as_str), Some("install_refused"));
        let bad = format!(
            "{} *./rv-report-0.3.3-windows-x64-setup.exe\n",
            "0".repeat(64)
        );
        let (code, _, err, _) = run("rv-report", &bad, SignatureStatus::SignedRakvor);
        assert_eq!(code, EXIT_FINDINGS);
        assert!(err.contains("SHA256SUMS says"), "{err}");
        let (code, _, err, actions) = run("notepad", &sums(), SignatureStatus::SignedRakvor);
        assert_eq!(code, EXIT_USAGE);
        assert!(err.contains("known tools: rv-triage"), "{err}");
        assert_eq!(actions.last().map(String::as_str), Some("install_failed"));
    }
}
