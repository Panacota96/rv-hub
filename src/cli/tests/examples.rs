//! The worked examples in each command's `--help` (EXAMPLES:) really work: they run, in a temporary folder,
//! against a copy of the repository's sample case folder (examples/sample/case) and its evidence. The sample paths
//! of the examples (E:\CASE-014, F:\copies, the portable folders, the hub's data folder, the example run id, ...)
//! are mapped to that folder; the hub's data folder and LOCALAPPDATA point into it, so the examiner's own session
//! logs are never written. Every subcommand that `docs-cli` documents, plus `docs-cli` itself, is run; the
//! exceptions are explicit: the subcommands in PARSE_ONLY and the single examples in NEEDS are only parsed (by the
//! unit test of src/main.rs, which also fails when a hidden subcommand is added that this list does not see).

use assert_cmd::Command;
use std::path::{Path, PathBuf};

const TOOL: &str = "rv-hub";
/// Subcommands whose examples are not run here, with the reason. They are parsed by the unit test in src/main.rs.
const PARSE_ONLY: &[(&str, &str)] = &[
    ("timestamp", "needs an RFC 3161 TSA on the network"),
    ("launch", "starts a tool's desktop app"),
    (
        "install",
        "downloads a release from github.com and starts its installer",
    ),
];
/// Single examples that are not run, by an option they carry, with the reason (parsed by the unit test).
const NEEDS: &[(&str, &str)] = &[("--tool-exe", "needs a portable copy of another Rakvor tool")];
/// The case folder the examples use; mapped to the copy of the sample case.
const EXAMPLE_CASE: &str = "E:/CASE-014";
/// The run id the examples use; replaced by a real run id of the same folder.
const EXAMPLE_RUN: &str = "20261019T101500Z-a1b2c3";
/// `verify` exits 3 on a high-severity finding (its cross-check asks the Rakvor tools installed on this machine, if
/// any) and `tools` on an executable signed under another root: both are results, not failures of the example.
const EXIT_FINDINGS: i32 = 3;
/// The subcommands whose examples may end with EXIT_FINDINGS.
const FINDINGS_OK: &[&str] = &["verify", "tools"];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn bin(cwd: &Path) -> Command {
    let mut c = Command::cargo_bin(TOOL).unwrap();
    c.current_dir(cwd)
        .env("RV_NO_TIMESTAMP", "1") // offline: the examples must not depend on a TSA
        .env("RV_NO_UPDATE_CHECK", "1") // update-check answers "turned off" (exit 0) without the network
        .env("RV_HUB_DATA_DIR", cwd.join("hub-data")) // the session logs of this test only
        .env("LOCALAPPDATA", cwd.join("local-app-data"));
    c
}

fn help(sub: &str) -> String {
    let mut args: Vec<&str> = sub.split(' ').collect();
    args.push("--help");
    let out = Command::cargo_bin(TOOL)
        .unwrap()
        .args(args)
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap()
}

/// Command lines under EXAMPLES: (same rule as the unit test in src/main.rs).
fn examples(help: &str) -> Vec<String> {
    let Some(section) = help.split("EXAMPLES:\n").nth(1) else {
        return vec![];
    };
    // Commands are indented by 4. clap wraps a long one onto further lines with the same indent: those lines
    // continue the command.
    let prefix = format!("{} ", TOOL);
    let mut out: Vec<String> = vec![];
    let mut in_command = false;
    for l in section
        .lines()
        .take_while(|l| l.is_empty() || l.starts_with(' '))
    {
        let t = l.trim();
        if t.starts_with(&prefix) {
            out.push(t.to_string());
            in_command = true;
        } else if in_command && l.starts_with("    ") && !t.is_empty() {
            if let Some(last) = out.last_mut() {
                last.push(' ');
                last.push_str(t);
            }
        } else {
            in_command = false;
        }
    }
    out
}

fn split_args(line: &str) -> Vec<String> {
    let (mut args, mut cur, mut quoted, mut any) = (vec![], String::new(), false, false);
    for c in line.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any {
                    args.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            c => {
                cur.push(c);
                any = true;
            }
        }
    }
    if any {
        args.push(cur);
    }
    if let Some(i) = args.iter().position(|a| a == ">") {
        args.truncate(i);
    }
    args
}

/// Copies a folder with its subfolders.
fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to.join(e.file_name()));
        } else {
            std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
    }
}

/// The first run folder name under `dir` (a runs/<tool>/ or a logs/ folder).
fn a_run(dir: &Path) -> String {
    let mut runs: Vec<String> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {}", dir.display(), e))
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    runs.sort();
    runs.into_iter()
        .next()
        .unwrap_or_else(|| panic!("no run in {}", dir.display()))
}

/// Maps the sample paths of an example argument to the temporary folder: the case folder, the `logs` folder of the
/// examples run from the run folder (`cd E:\CASE-014\runs\rv-hub\<RUN-ID>`), the hub's session logs, the evidence
/// copies, the portable folders and the TSA roots.
fn localize(arg: &str, t: &Path) -> String {
    let unix = arg.replace('\\', "/");
    let case = t.join("CASE-014");
    for (sample, local) in [
        ("F:/copies", "F-copies"),
        ("E:/rakvor-portable", "E-rakvor-portable"),
        ("D:/dev", "D-dev"),
    ] {
        if let Some(rest) = unix.strip_prefix(sample) {
            return format!("{}{}", t.join(local).display(), rest);
        }
    }
    if let Some(rest) = unix.strip_prefix("%LOCALAPPDATA%/Rakvor/RV Hub/logs/") {
        let logs = t.join("hub-data/logs");
        return logs
            .join(rest.replace(EXAMPLE_RUN, &a_run(&logs)))
            .display()
            .to_string();
    }
    let rest = if let Some(rest) = unix.strip_prefix(EXAMPLE_CASE) {
        rest.to_string()
    } else if unix == "logs" {
        format!("/runs/{}/{}/logs", TOOL, EXAMPLE_RUN)
    } else if unix == "digicert-tsa-roots.pem" {
        // Any CA certificate will do: the offline runs have no timestamp token to chain to it.
        return repo()
            .join("packaging/signing/rakvor-code-signing-root.cer")
            .display()
            .to_string();
    } else {
        return arg.to_string();
    };
    let rest = if rest.contains(EXAMPLE_RUN) {
        rest.replace(EXAMPLE_RUN, &a_run(&case.join("runs").join(TOOL)))
    } else {
        rest
    };
    format!("{}{}", case.display(), rest)
}

#[test]
fn help_examples_run_against_the_sample_case() {
    let tmp = tempfile::tempdir().unwrap();
    let t = tmp.path();
    copy_dir(&repo().join("examples/sample/case"), &t.join("CASE-014"));
    // The evidence copies "moved to another drive" and the (empty) portable tool folders.
    copy_dir(
        &repo().join("examples/sample/evidence"),
        &t.join("F-copies"),
    );
    for d in ["E-rakvor-portable", "D-dev", "hub-data", "local-app-data"] {
        std::fs::create_dir_all(t.join(d)).unwrap();
    }

    // Every documented subcommand (docs-cli lists them; verify comes first, so its runs exist before the verify-log
    // examples), then docs-cli itself (hidden from the list, its example only prints).
    let (top, nested) = (format!("## {} ", TOOL), format!("### {} ", TOOL));
    let docs = bin(t).arg("docs-cli").output().unwrap();
    let mut order: Vec<String> = String::from_utf8_lossy(&docs.stdout)
        .lines()
        .filter_map(|l| {
            l.strip_prefix(&top)
                .or_else(|| l.strip_prefix(&nested))
                .map(str::to_string)
        })
        .collect();
    assert_eq!(
        order.first().map(String::as_str),
        Some("verify"),
        "{:?}",
        order
    );
    order.push("docs-cli".into());
    let mut ran = 0;
    for sub in &order {
        if PARSE_ONLY.iter().any(|(p, _)| p == sub) {
            continue;
        }
        let words: Vec<&str> = sub.split(' ').collect();
        let lines = examples(&help(sub));
        assert!(!lines.is_empty(), "`{} {}` has no EXAMPLES", TOOL, sub);
        for line in lines {
            let args = split_args(&line);
            if args.get(1..=words.len()).is_none_or(|w| *w != words[..]) {
                // A help may also show another command; that command runs with its own help.
                continue;
            }
            if NEEDS.iter().any(|(o, _)| args.iter().any(|a| a == o)) {
                continue;
            }
            let local: Vec<String> = args[1..].iter().map(|a| localize(a, t)).collect();
            let out = bin(t).args(&local).output().unwrap();
            let ok = match out.status.code() {
                Some(0) => true,
                Some(EXIT_FINDINGS) => FINDINGS_OK.contains(&sub.as_str()),
                _ => false,
            };
            assert!(
                ok,
                "example `{}` (run as {:?}) failed with {:?}:\n{}{}",
                line,
                local,
                out.status.code(),
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            ran += 1;
        }
    }
    assert!(ran >= 23, "{} examples ran", ran);
    // The verify examples wrote their runs inside the case and recorded them in the case log; the other commands
    // wrote their session logs in the test's own hub data folder.
    let case_log = std::fs::read_to_string(t.join("CASE-014/case-log.jsonl")).unwrap();
    assert!(case_log.contains("\"rv-hub\""), "{}", case_log);
    assert!(t.join("hub-data/logs").is_dir());
    // Every timestamp example names a log folder the examples above created (it is only parsed: no TSA).
    for line in examples(&help("timestamp")) {
        let args = split_args(&line);
        assert!(
            Path::new(&localize(&args[2], t))
                .join("audit.jsonl")
                .is_file(),
            "{}",
            line
        );
    }
}
