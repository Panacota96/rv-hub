# Architecture

One engine, two front-ends. The engine (`src/core`, crate `rv_hub_core`) does all the work and never prints; the
CLI and the GUI turn user input into calls of its public API and render what it returns (for the main verb, the
`Event` stream). Both interfaces therefore produce identical logs and reports.

RV Hub is the main app of the ten Rakvor tools (rv-triage, rv-hashinv, rv-pdfauth, rv-imgauth, rv-rsmf, rv-certcheck, rv-mailauth, rv-avauth, rv-timeline, rv-report). Each tool stays a
separate signed program; the hub discovers them, checks their signatures, launches them on a case folder, shows a
read-only case dashboard with next-step suggestions, and verifies the whole case.

```mermaid
flowchart TB
    subgraph Front-ends
        CLI["rv-hub (src/cli)<br/>clap · indicatif"]
        GUI["rv-hub-gui (src/gui)<br/>egui · wgpu"]
    end
    subgraph Core["rv_hub_core (src/core) — public API"]
        TOOLS["tools<br/>discover · describe · builtin"]
        SIG["signature<br/>SignatureVerifier"]
        LAUNCH["launch<br/>+ session log"]
        VIEW["case_view<br/>read_case"]
        SUG["suggest"]
        RUN["run (verify)<br/>RunConfig → Event stream"]
    end
    subgraph Shared["template lineage (same code as the tools)"]
        CHECKS["checks"]
        AU["audit · case · verify · trust · review"]
        REP["report/ JSON · HTML · PDF"]
        I18N["i18n en/es/fr"]
    end
    WIN["signature/windows.rs<br/>WinVerifyTrust (cfg windows, the only unsafe)"]
    EXE[["tool executables<br/>describe --json · verify-log · GUI --case-dir"]]
    CASE[("case folder<br/>case.json · case-log.jsonl · registry · runs/")]
    CLI & GUI --> TOOLS & LAUNCH & VIEW & SUG & RUN
    TOOLS --> SIG --> WIN
    TOOLS -- "describe --json (timeout)" --> EXE
    LAUNCH -- "<gui_exe> --case-dir" --> EXE
    RUN -- "verify-log (cross-check)" --> EXE
    VIEW --> CASE
    SUG --> VIEW
    RUN --> CHECKS --> AU
    RUN --> REP --> I18N
    RUN -- "reads; writes only runs/rv-hub/ + 2 case-log entries" --> CASE
```

## Follow a case across repositories

Start with the question the examiner needs to answer. Each executable owns its analysis and writes
its own run records. The [case folder](case-folder.md) lets another tool refer to those records.
The arrows below show a possible investigation. You can choose only the relevant tools.

```mermaid
flowchart LR
    T[Triage package and logs] --> H[HashInv intake]
    F[Existing files] --> H
    H --> C[Case records and evidence registry]
    C --> S[Selected specialist]
    S --> R[Run records and outputs]
    R --> L[Timeline]
    R --> D[Report]
    R --> V[Hub verification]
```

| Question | Where to start | What to keep separate |
| --- | --- | --- |
| Was the requested material fully collected? | [rv-triage](https://github.com/Panacota96/rv-triage/blob/main/docs/architecture.md) | A readable prefix and a complete file |
| Can we relate this file to a collection? | [rv-hashinv](https://github.com/Panacota96/rv-hashinv/blob/main/docs/architecture.md) | A new digest and an acquisition record |
| Which device does the container name? | [rv-avauth](https://github.com/Panacota96/rv-avauth/blob/main/docs/architecture.md) | Device metadata and recording origin |
| Which bytes did the image parser see? | [rv-imgauth](https://github.com/Panacota96/rv-imgauth/blob/main/docs/architecture.md) | Image characteristics and file continuity |
| Which revisions can be recovered? | [rv-pdfauth](https://github.com/Panacota96/rv-pdfauth/blob/main/docs/architecture.md) | A revision boundary and the intent of an edit |
| Could the input be decoded? | [rv-certcheck](https://github.com/Panacota96/rv-certcheck/blob/main/docs/architecture.md) | Decoding and trust validation |
| Does a signature have a usable key? | [rv-mailauth](https://github.com/Panacota96/rv-mailauth/blob/main/docs/architecture.md) | Domain alignment and signature verification |
| Which calendar order did the export use? | [rv-rsmf](https://github.com/Panacota96/rv-rsmf/blob/main/docs/architecture.md) | Date order and time zone |
| Can we place two events in order? | [rv-timeline](https://github.com/Panacota96/rv-timeline/blob/main/docs/architecture.md) | A displayed clock value and an anchored instant |
| Can the report quote this source? | [rv-report](https://github.com/Panacota96/rv-report/blob/main/docs/architecture.md) | An intact record and a justified conclusion |

### Worked handoff

A collector saves four bytes before a read error. Triage records `PARTIAL_READ`. HashInv can later
match all four bytes against the collection log. Both observations are consistent. The comparison
covers the saved prefix. A report should preserve the incomplete acquisition and identify the run
that recorded it. If only the package arrives, the missing log also prevents that comparison.

To investigate this example, follow the first two walkthroughs above, then inspect
[Hub's run checks](../src/core/src/checks.rs). The fixtures exercise separate decisions.
A full integration check would pass one package through the tools and compare the resulting records.

## Developer walkthrough

[Core API](../src/core/src/lib.rs) · [Reading run records](theory.md#how-to-interpret-a-run-record)

**Can a run log be intact with a pending timestamp?**

Chain consistency, log format recognition and external time evidence answer separate questions. Preserve the individual results when displaying a summary.

Read [B5 Case-log, run-log and review-log checks](theory.md#b5-case-log-run-log-and-review-log-checks) and inspect [checks.rs](../src/core/src/checks.rs).
Before running the test, predict which result the caller should surface and which conclusion would
require more evidence. From the repository root, after [setting up the build](development.md), run

```sh
cargo test --locked -p rv-hub-core --lib review_log_unknown_log_and_pending_timestamp
```

Expect one matching test to pass. A run with zero matching tests leaves this example unchecked.

The fixture produces `TIMESTAMP_PENDING`, `UNKNOWN_LOG_FORMAT` and `RUN_LOG_INTACT` together. The intact chain alone cannot establish an external time.

## Frozen public API (`rv_hub_core`)

The CLI and GUI stages code against these modules and types only.

| Module | Entry points | Types |
| --- | --- | --- |
| `tools` | `discover(&DiscoverOptions, &dyn SignatureVerifier) -> Vec<ToolInfo>`, `DiscoverOptions::from_env(user_folders)`, `describe(cli, timeout)`, `parse_describe(bytes)`, `builtin(tool)`, `catalog(&[ToolInfo]) -> Vec<Describe>`, `read_uninstall_registry()`, `sha256_of(path)` | `ToolInfo`, `Describe`, `Accepts`, `SignatureSpec`, `MagicPart`, `ToolRole`, `Source`, `DescribeSource`, `DescribeProblem`, `RegistryEntry`, `KnownAppId`, consts `KNOWN_TOOLS`, `APP_IDS`, `SCHEMA_DESCRIBE`, `LOG_AUDIT`, `LOG_REVIEW` |
| `signature` | `SignatureVerifier::verify(exe)`, `OsVerifier`, `StaticVerifier`, `classify(outcome, root, rakvor_root)`, `trust_outcome(hresult)`, `rakvor_root_sha256()`, `SignatureStatus::finding(tool, exe)` | `SignatureStatus { SignedRakvor, SignedOtherRoot{root_sha256}, Invalid{reason}, Unsigned, NotChecked{reason} }`, `TrustOutcome` |
| `launch` | `launch(&mut Session, &ToolInfo, case_dir, confirm_untrusted) -> Result<Launched, LaunchError>`, `launch_with(…, verifier, spawner)`, `launch_without_case(&mut Session, &ToolInfo, confirm_untrusted)`, `launch_without_case_with(…, verifier, spawner)` (no arguments; `tool_launched` with `case_dir: null`) | `Launched`, `LaunchError`, `Spawner`, `DetachedSpawner` |
| `session` | `Session::start(data_dir, actor, frontend, args)`, `Session::start_default(…)`, `Session::record(action, details)`, `data_dir()` | `Session` |
| `case_view` | `read_case(dir) -> CaseView` | `CaseView`, `EvidenceRow`, `RunRow`, `RunStatus`, `TimestampStatus`, `SeverityTotals` |
| `suggest` | `suggest(&CaseView, &[Describe]) -> Vec<Suggestion>`, `suggest_with(…)`, `accepts(…)`, `looks_like_whatsapp(…)`, `looks_like_email(…)`, `looks_like_mbox(…)`, `read_message_class(…)`, `msg_kind(…)` | `Suggestion`, `Action { Launch, Timestamp }` |
| `run` | `run(&RunConfig, &mut sink, &AtomicBool) -> Result<RunSummary, CaseError>`, `preflight(&RunConfig)` | `RunConfig`, `RunSummary`, `CrossCheckMode { Auto, Off }` |
| `findings` | `Finding::of(code)`, `severity_of(code)` | `Finding`, `Severity`, consts `CODES`, `LIMITATIONS` |
| `report` | (written by `run`) | `Item`, `ItemKind`, `Verdict`, `CrossCheck`, `Tally`, `CaseInfo` |

Template modules kept unchanged in behaviour: `audit`, `case` (`verify_case`, `rehash_registry` for `verify-case`),
`verify` (`verify-log`, now also checking `review.jsonl`), `trust`, `hash`, `env`, `events`, `i18n`, `time`.

## Discovery and signatures

```mermaid
sequenceDiagram
    autonumber
    participant F as Front-end
    participant T as tools::discover
    participant S as SignatureVerifier
    participant X as rv-tool executable
    F->>T: DiscoverOptions::from_env(user folders)
    T->>T: HKCU Uninstall\{AppId}_is1 → InstallLocation (Windows)
    T->>T: %LOCALAPPDATA%\Programs\Rakvor\*\rv-*.exe, PATH (known tools), user folders
    T->>S: verify(cli), verify(gui)
    S-->>T: SignedRakvor | SignedOtherRoot | Invalid | Unsigned | NotChecked
    alt Rakvor-signed (or not checkable: not Windows)
        T->>X: describe --json (timeout 10 s)
        X-->>T: rakvor.describe/1 (extra fields kept, other schema refused)
    else signed by someone else / unsigned / invalid
        T->>T: never executed
    end
    T-->>F: Vec<ToolInfo> (paths, SHA-256, sources, describe or builtin, signatures, warnings)
```

`signature/windows.rs` calls `WinVerifyTrust` (`WINTRUST_ACTION_GENERIC_VERIFY_V2`, `WTD_UI_NONE`, no revocation,
cache-only URL retrieval: the signature check makes no network request), reads the signer chain built by the provider
(`WTHelperProvDataFromStateData` → `WTHelperGetProvSignerFromChain` → the chain context of
`CertGetCertificateChain`), copies the root certificate and closes the state. `classify` (safe, tested everywhere)
compares the root's SHA-256 with the bundled `packaging/signing/rakvor-code-signing-root.cer`. A valid signature
whose root is not in the Windows store (`CERT_E_UNTRUSTEDROOT`) is still `SignedRakvor` when that root is the
Rakvor root: the root is pinned, not taken from the OS store.

Why `unsafe` there: the WinTrust API is C, with raw pointers in and out. The crate is `forbid(unsafe_code)` on
every other platform; on Windows `forbid` cannot be relaxed by a module, so the crate is `deny(unsafe_code)` and
only `signature/windows.rs` allows it. Every pointer stays inside one function, is checked for null, and only an
HRESULT and a copy of the certificate bytes leave it.

| Status | Inventory finding | Severity |
| --- | --- | --- |
| `SignedRakvor` | `TOOL_SIGNED_RAKVOR` | info |
| `SignedOtherRoot` | `TOOL_SIGNED_OTHER_ROOT` | high |
| `Invalid` | `TOOL_SIGNATURE_INVALID` | high |
| `Unsigned` | `TOOL_UNSIGNED` | medium |
| `NotChecked` | none (limitation `SIGNATURE_CHECK_WINDOWS_ONLY`) | — |

## Launch

`launch` refuses a missing GUI executable, re-hashes it (refused when it changed since discovery), re-checks its
signature and, unless it is `SignedRakvor`, requires `confirm_untrusted = true`, audited as
`tool_untrusted_confirmed` before the process starts. It then starts `<gui_exe> --case-dir CASE` detached and
records `tool_launched` (tool, version, exe SHA-256, signature, case, pid) in the hub's session log:
`%LOCALAPPDATA%\Rakvor\RV Hub\logs\<SESSION-ID>\audit.jsonl` (Linux: `$XDG_DATA_HOME/rakvor/rv-hub/logs/…`;
override `RV_HUB_DATA_DIR`). A folder without `case.json` can only be opened with the intake tool.

## Whole-case verification (`run`, main verb `verify`)

```mermaid
sequenceDiagram
    autonumber
    participant UI as CLI / GUI
    participant R as run.rs
    participant C as case folder
    participant H as runs/rv-hub/RUN-ID
    participant X as <tool> verify-log
    UI->>R: run(RunConfig{case_dir, rehash, crosscheck, …})
    R->>C: preflight (case.json, --case, evidence ids)
    R->>C: snapshot: case log bytes + entries, run folders, registry
    alt case log intact
        R->>C: case-log run_started (under lock, after re-verifying)
        R->>H: audit: run_started, case_linked
    else case log broken (never extended)
        R->>H: written to --out instead, audit: case_not_extended
    end
    loop each item: case log, each run, (--rehash) each evidence file
        R->>H: item_started, item_hashed
        R->>R: checks.rs (audit chain, links, timestamps, review, unknown logs, registry)
        opt run item and --crosscheck auto
            R->>X: verify-log <run>/logs (installed + Rakvor-signed, or --tool-exe)
            X-->>R: exit 0 / 3 → compared with the hub's verdict
            R->>H: crosscheck
        end
        R->>H: item_verified{findings, facts, verdict}
    end
    R->>H: hashes.csv, per-item technical/summary/custody, statistics, timestamp
    R->>H: run_finished
    R->>C: case-log run_finished (audit head + entries)
    R-->>UI: RunSummary (codes, tally) → exit 0 / 3
```

Run items carry two verdicts. **Full** is exactly `verify::verify_log` (chain, timestamp tokens, review log,
truncation against the timestamp and the case log, and the re-hash of the recorded outputs, `outputs.rs`): what rv-hashinv, rv-rsmf, rv-certcheck, rv-mailauth and rv-timeline's
`verify-log` answer. **Chain** leaves out the truncation check against the case log: what rv-pdfauth and rv-imgauth's current
`verify-log` answer ([rv-hub#21](https://github.com/Panacota96/rv-hub/issues/21)). The cross-check accepts the
tool's verdict when it equals the full one, or, for rv-pdfauth and rv-imgauth only (no truncation check), the
chain-only one; anything else is `TOOL_VERIFY_DISAGREES` (high). The hub's own findings never depend on the tool,
except that `RUN_LOG_INTACT`, decided in `checks::check_run`, is withdrawn by the cross-check when it raises
`TOOL_VERIFY_DISAGREES` for that run ([theory.md B6](theory.md#b6-the-cross-check-rule-two-verdicts)).

Tools for the cross-check: `RunConfig::tools` when the front-end passes them (the GUI passes its Tools-tab
inventory, added folders included), else `tools::discover(DiscoverOptions::from_env(cfg.add_folders))` (the CLI: registry,
install folder, `PATH`, and the `--add-folder` folders), plus `--tool-exe` overrides, which are used whatever their signature.

| Code | Severity | Raised when |
| --- | --- | --- |
| `CASE_LOG_BROKEN` | high | case-log chain, case.json digest, registry digest, or run_finished without run_started |
| `RUN_LOG_BROKEN` | high | run audit chain, case_linked link, run_finished head, entries after run_finished, timestamp token (including a `timestamp_obtained` entry whose token and metadata were deleted), any other verify-log problem, or the run folder missing |
| `RUN_OUTPUT_CHANGED` | high | a file the run's audit log records no longer has its digests (missing, changed, replaced, or an unsafe path): one per file |
| `REVIEW_LOG_BROKEN` | high | `review.jsonl` chain or anchor (to this run's run_finished) |
| `RUN_NOT_IN_CASE_LOG` | high | a run folder the case log never announced |
| `TOOL_VERIFY_DISAGREES` | high | the run's own tool's verify-log differs from both hub verdicts, or says intact on a run with `RUN_OUTPUT_CHANGED` |
| `EVIDENCE_REHASH_MISMATCH` | high | `--rehash`: digest differs from the registry |
| `EVIDENCE_MISSING` | high | `--rehash`: not at its path nor in `--evidence-dir`, or unreadable |
| `UNKNOWN_LOG_FORMAT` | medium | another `*.jsonl` in a run's `logs/` |
| `TIMESTAMP_PENDING` | low | `timestamp_pending` without a later `timestamp_obtained` |
| `CROSSCHECK_UNAVAILABLE` | info | tool not installed / not Rakvor-signed / failed / run folder missing |
| `TOOL_CHANGED_SINCE_DISCOVERY` | medium | the discovered cross-check executable's SHA-256 differs from discovery, or it is no longer Rakvor-signed, just before its run: it is not run |
| `RUN_LOG_INTACT` | info | a run item whose verify-log verdict is intact, with no high finding from the hub's own checks; withdrawn when the run's tool disagrees (`TOOL_VERIFY_DISAGREES`) |

The hub never writes another tool's file: only `runs/rv-hub/<RUN-ID>/` and its two case-log entries
(`role: analysis`, `purpose: verification`). The case log is hashed as found, before those entries; since it is
append-only, the digests cover its first *N* bytes (recorded in the item's facts).

The only network access of `run` is the optional RFC 3161 request for the hub's own chain head (`trust::timestamp_head`,
`--tsa-url`, on by default; `--no-timestamp` / `RV_NO_TIMESTAMP=1`). Timestamp tokens of the runs are checked for the
hash they cover (`trust::verify_timestamps`), not for the TSA's CMS signature.

## Case dashboard and suggestions

`case_view::read_case` never fails: a missing, extra or malformed file is a line in `problems`. It reads
`case.json`, the registry, the case log (runs in order, then unannounced run folders), each run's audit log
(timestamp status) and `reports/statistics.json` (findings by severity, examined evidence ids).
`suggest::suggest` applies the table in `suggest.rs` using each tool's `accepts` (describe or built-in), reading
at most the first few kilobytes of an evidence file, read-only, and only when it exists. For an Outlook `.msg` (or
any compound file) it also reads the MAPI message class with the `cfb` crate, read-only, to choose between
rv-mailauth (email) and rv-rsmf (Teams), or to suggest both when the class is unreadable
([theory.md B10](theory.md#b10-the-dashboard-and-the-suggestion-rules)). rv-timeline is suggested from the runs
table, not from the evidence: once two or more intake/analysis tools have completed runs and no completed timeline
run is newer than the newest of them. A collection tool (rv-triage, `ToolRole::Collection`) is never suggested and
its runs never count; `launch` never passes it `--case-dir` (it starts with no arguments, and `tool_launched` records
the folder in `case_dir_not_passed`).

## GUI state

`src/gui/src/state/` holds every rule the window enforces, without drawing code, so it is unit-tested headless:
`mod.rs` (`HubState`: tabs, session log, `audit` of every `ui_*` action, launch confirmation, verify config),
`tools.rs` (cards and badges), `case.rs` (dashboard model), `verify.rs` (Verify options → `RunConfig`, progress) and
`settings.rs` (`settings.json`, `rakvor.hub-settings/1`, with a temp-directory fallback). `app.rs` only draws.
`src/gui/examples/hub_screenshot.rs` renders the window headless to the PNGs in `docs/images/`, with a faked
discovery of the released tool versions.

## Run states (as the GUI sees them)

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Running: Start (case folder chosen)
    Running --> Finished: RunFinished
    Running --> Cancelled: Cancel → partial reports
    Running --> Failed: error (e.g. case log locked)
    Finished --> Running: Start again (new run ID)
    Cancelled --> Running
    Failed --> Running
```

## Why Rust

See [ADR 0001](adr/0001-language.md).
