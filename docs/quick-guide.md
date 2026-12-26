# Quick guide

RV Hub is the front door of the Rakvor suite. It finds the installed Rakvor tools and checks that each one is signed
by Rakvor, shows a read-only summary of a case folder (evidence, runs, findings, what to do next), opens a tool's
desktop app on the case, and verifies the whole case: the case log, every run's audit log and recorded outputs, the
timestamps, optionally the evidence again, and a cross-check that asks each run's own tool to verify its logs too.
It never opens or changes the evidence, and the only thing it writes into a case is its own verification run. Like
every Rakvor tool, it reports **signals, not verdicts**: an intact case shows that verification found no edited, deleted or
reordered entry and no changed output, not
that the evidence or any finding is true. This page covers the six common tasks. The full guide is
[usage.md](usage.md), and every option is in [usage-cli.md](usage-cli.md).

```mermaid
flowchart LR
    T["1 · tools"] --> L["3 · launch TOOL --case-dir"]
    C[("Case folder")] --> S["2 · case"]
    S --> L
    L --> C
    C --> V["4 · verify --case-dir"]
    V --> R[("runs/rv-hub/RUN-ID<br/>logs + reports")]
    R --> VL["5 · verify-log / verify-case"]
    R -. "offline run" .-> TS["6 · timestamp"]
```

## Two ways to use it

| Mode | Program | When to use it |
| --- | --- | --- |
| Desktop app (GUI) | `rv-hub-gui.exe` (Start menu: *RV Hub*) | Windows 10/11. Three tabs: **Tools**, **Case** and **Verify**. |
| Command line (CLI) | `rv-hub.exe` | Scripts and the same tasks: `tools`, `case`, `launch`, `verify`, and the log commands. |

Both use the same engine. A verification from the Verify tab and from `rv-hub verify` gives the same findings.

## Desktop app: what each button does

Every action is written, with its time, to the hub's session log
(`%LOCALAPPDATA%\Rakvor\RV Hub\logs\<SESSION-ID>\audit.jsonl`). The Verify options also go into the verification
run's own audit log when it starts.

| Button or box | What it does | What it writes |
| --- | --- | --- |
| **Tools**, **Case**, **Verify** (tabs) | Switch between the three views. | `ui_tab_selected` |
| **Refresh** (Tools tab) | Looks for the installed tools again (installed programs, `%LOCALAPPDATA%\Programs\Rakvor`, the `PATH`, the added folders). | `ui_tools_refreshed`, `ui_tools_listed` |
| **Check for new releases (every Rakvor tool)** | Asks github.com once for the latest release of every tool (the check itself downloads nothing; the **Install latest** and **Update to %{latest}** buttons it brings download only when clicked). | `ui_release_check_changed` |
| **Install latest** or **Update to %{latest}** (on a tool's card, for example **Update to 0.4.4**) | Shown when the tool is not installed, or when the release check found a newer release. Downloads the release's installer and `SHA256SUMS` from github.com, checks the SHA-256 and the Rakvor signature, then opens the installer: you accept the licence yourself. Asks first (the install dialog below). The tool list is refreshed when it ends. On a card that is not installed the button stays at full strength: disabled with *Checking the latest release…* while the check runs; replaced by the reason and **Retry** when the check failed, or by a note that installing from the hub is off when the release check is turned off. Hidden on an installed card that is up to date. While the tool list is being made or refreshed (start-up, after an install) no card offers it (*Looking for installed tools…*); an install of the version already installed is refused (`install_not_needed`). Release files not published yet (HTTP 404): the notice says to try again in a few minutes. | `ui_install_clicked`, then (after **Install**) `install_requested`, `install_downloaded`, `install_checksum_checked`, `install_signature_checked`, `install_launched`, `install_finished`, `install_cleaned` (or `install_refused` / `install_failed`) |
| **Retry** (on a card that is not installed, when the release check failed) | Runs the release check of every tool again. | `ui_release_check_retried` |
| **Install**, **Cancel** (install dialog) | The dialog opened by **Install latest**, **Update to %{latest}** and **Update RV Hub** shows the tool's title and id, the version to install (and the installed one), the release page, and what happens next (download `setup.exe` and `SHA256SUMS`, check the SHA-256 and the Rakvor signature, open the normal installer; for the hub, the hub closes), and what a pass does not prove: `SHA256SUMS` comes from the same release, so whoever controls the GitHub account or the signing key passes both checks; the signature does not say which tool or version; revocation is not checked (details in [usage.md](usage.md) 2.7). **Install** starts it; **Cancel** or Escape starts nothing. **Install** is written before anything is downloaded, and nothing starts if it cannot be written; **Cancel** is recorded too. The command line (`rv-hub install`) has no dialog: it is already an explicit command. | `ui_install_confirmed`, `ui_install_cancelled` |
| **Update RV Hub** (next to the new-release line at the top) | Asks first (install dialog), then the same download and checks for RV Hub's own installer; once the installer is open, RV Hub closes so the installer can replace it. Disabled while a verification runs. | the same `install_*` entries, then `install_handed_over` and `hub_closing_for_update` |
| **Launch** (on a tool's card) | Opens the tool's desktop app on the open case (`--case-dir`); RV Triage always opens without one. The executable is hashed and its signature checked again first. | `ui_launch_clicked`, then `tool_launched` |
| **Open**, **I understand the risk, open it**, **Cancel** (launch dialog) | Confirm a launch without a case, or of a tool that is not Rakvor-signed (stating the risk), or cancel it. | `ui_launch_without_case_confirmed`, `ui_launch_untrusted_confirmed`, `ui_launch_cancelled` |
| **Browse…**, **Add** and **Remove** (*Portable folders*) | Add a folder to look in (for example an unzipped release on a USB stick), or remove it. Added folders are remembered. | `ui_folder_added`, `ui_folder_removed` |
| **Browse…** and **Open** (Case tab), a **Recent** case, or a folder dropped on the window | Open a case folder (the one with `case.json`). The view is read-only. | `ui_case_opened` |
| **Refresh** and **Close** (Case tab) | Read the case again (also done when the window regains focus), or close it. | `ui_case_refreshed`, `ui_case_closed` |
| **Browse…** next to **Create case** (and **Create case**) | Starts RV HashInv on an empty folder: the intake tool creates `case.json`; RV Hub never writes it. | `ui_create_case_clicked` |
| **Browse…** next to **Evidence copies in** | The folder where the evidence is now, when it is no longer at its registered path (shared with the Verify tab). | `ui_case_evidence_dir_changed` |
| **Open %{tool}** (one per suggested next step, for example **Open RV Timeline**) | Opens the suggested tool on the case. | `ui_launch_clicked`, then `tool_launched` |
| **Go to Verify** (first step when the case log is broken) | Opens the Verify tab on this case. | `ui_tab_selected` |
| **Copy command** (under a pending timestamp) | Copies the `timestamp` command of that run, to paste in a terminal when online. Nothing is run. | - |
| **Also re-hash the registered evidence files** (Verify tab) | Reads every registered item again and compares it with the registry. | `ui_rehash_changed` |
| **Ask each run's own tool to verify its logs too (installed, Rakvor-signed tools)** | The cross-check (on by default). | `ui_crosscheck_changed` |
| **Browse…** next to **TSA CA bundle** | Also checks the TSA certificate chain of every timestamp token against those roots. | `ui_tsa_ca_changed` |
| Hash algorithm tick boxes (*2. Hash algorithms (choose 1 or 2)*), report language, examiner, case id | The settings of the verification run. | `ui_hash_selection_changed`, `ui_language_changed` |
| **RFC 3161 timestamp**: **Request it (sends only a hash)** (tick box) and the TSA address (*4. Trust*) and **Browse…** next to **Signing certificate (.p12/.pfx)** | Timestamp the verification run's audit log; sign every PDF with your certificate (its **Certificate password** is kept in memory only, never logged). The custody form is chosen in the same section. | `ui_timestamp_changed`, `ui_signing_certificate_changed`, `ui_jurisdiction_changed` |
| **Start verification** | Starts the verification with the settings shown. | `ui_verify_started` (and `ui_start_clicked` in the run) |
| **Cancel** | Stops the verification. | `ui_cancel_clicked` |
| **Open report**, **Open run folder** | Open the statistics page or `<case>/runs/rv-hub/<RUN-ID>`. | `ui_report_opened`, `ui_run_folder_opened` |
| **Close** (next to a notice) | Dismisses the notice (a long notice wraps to the window's width). | Nothing |
| **How to use** (top bar, next to the tabs) | Opens the help of the current tab: what it is for, the steps, every field (required or optional, default, what to enter, what makes it invalid) and what it writes. Switch to another tab's help at the top of the panel; **Close** or Escape closes it; **Open the guide** asks the system to open this page from the install folder. Required fields are marked ` *` in the window, and every field shows its meaning when hovered. | `ui_help_opened`, `ui_help_screen_selected`, `ui_help_guide_opened`, `ui_help_closed` |

The **Interface language** selector (top right) is recorded as `ui_interface_language_changed`.

## In-app help: the fields of each tab

The same text as the **How to use** panel, generated from `i18n/en.json` (section `help`): a test fails when the two differ.

<!-- help:begin (generated from i18n help data: do not edit by hand) -->

### Tools

Lists the Rakvor tools installed on this PC, checks that each one is signed by Rakvor, and opens a tool on the open case. It can also install or update a tool from its official release.

1. Read each card: version, where it was found, and the signature badge (Rakvor-signed, Unsigned, Signed by another root, Invalid signature).
2. For a portable copy (for example on a USB stick), type its folder in Add a portable folder and press Add.
3. Open a case in the Case tab first if the tool should work on it, then press Launch on the tool's card.
4. Confirm in the dialog when no case is open or the tool is not Rakvor-signed (read the risk first).
5. To install or update, keep the release check on, press Install latest or Update to &lt;version&gt;, read the dialog and press Install. The Install latest and Update buttons on tool cards appear only after the list of installed tools has been made.

| Field (as shown) | What it means | Required? | What to enter | Invalid when |
| --- | --- | --- | --- | --- |
| **Interface language** | Language of the window's labels and of this help. It does not change the report language. | Optional (default: English, or the last language chosen) | Pick English, Español or Français in the list (top right). | - |
| **Check for new releases (every Rakvor tool)** | Turns the release check on or off for every Rakvor tool on this PC: one request per tool to its public release page on github.com. Off also hides the install and update buttons. | Optional (default: ticked, unless RV_NO_UPDATE_CHECK=1 is set or it was turned off before) | Tick or untick. | - |
| **Refresh** | Looks for the installed tools again (installed programs, %LOCALAPPDATA%\Programs\Rakvor, the PATH and the added folders) and checks the releases again. | Button | Click. | - |
| **Launch** | Opens the tool's desktop app on the open case (--case-dir), or without a case when none is open; RV Triage always opens without one. The executable is hashed and its signature checked again first. | Button | Click (disabled when the tool is not installed). | Refused when the executable changed since it was listed. |
| **Open** | The launch dialog, shown for a launch without a case, a collection tool, or a tool that is not Rakvor-signed: Open (or I understand the risk, open it) starts the tool, Cancel starts nothing. Your answer is recorded. | Button | Read the dialog, then click Open or Cancel (Escape cancels). | - |
| **Install latest** | Install latest (tool not installed) or Update to &lt;version&gt; (newer release found): downloads the release's installer and SHA256SUMS from github.com, checks the SHA-256 and the Rakvor signature, then opens the normal installer. | Button | Click, then confirm in the install dialog. | Refused when the SHA-256 does not match SHA256SUMS or the signature does not chain to the Rakvor root. Installing the same version or an older one is refused. To reinstall, use rv-hub install &lt;tool&gt; --reinstall. |
| **Retry** | Runs the release check of every tool again after it failed (for example without network). | Button | Click. | - |
| **Install** | The install dialog: the tool, the version, the release page, the steps and what a pass does not prove. Install starts the download; Cancel or Escape starts nothing. Install is recorded before anything is downloaded. | Button | Read the dialog, then click Install or Cancel. | Install is disabled while another install runs, when the release check is off, or (RV Hub) while a verification runs. |
| **Update RV Hub** | Shown at the top when a newer RV Hub release exists: installs it the same way, then RV Hub closes so that the installer can replace it. | Button | Click, then confirm in the install dialog. | Disabled while a verification runs. |
| **Add a portable folder** | A folder that holds a portable copy of a Rakvor tool (for example an unzipped release on a USB stick). It is remembered and searched at every refresh. | Optional (default: no added folder) | A folder path, for example E:\rakvor-portable; press Add or Enter, or use Browse... | Not an existing folder, or already added. |
| **Remove** | Removes an added folder from the list; the folder itself is not touched. | Button | Click Remove next to the folder. | - |

What it writes and shows:

- Session log: %LOCALAPPDATA%\Rakvor\RV Hub\logs\&lt;SESSION-ID&gt;\audit.jsonl (every click, launch and install step with its UTC time), with audit.log and environment.json in the same folder.
- Settings: %LOCALAPPDATA%\Rakvor\RV Hub\settings.json (added folders, recent cases, interface language).
- On screen: one card per tool with its version, source, path, signature badge and release line; launches and installs end with a notice.
- Nothing is written to a case folder from this screen; an install downloads into a temporary folder that a later install deletes.

### Case

Shows a read-only summary of a case folder: case id, custody form, case log check, registered evidence, every tool run with its findings, and the suggested next steps. Nothing in the case folder is changed.

1. Type or browse to the case folder (the folder with case.json) and press Open, pick a Recent case, or drop the folder on the window.
2. Read the header (case id, custody form, case log check), then the Evidence and Runs tables.
3. If the evidence was moved, fill Evidence copies in with the folder where it is now.
4. Use the Open &lt;tool&gt; buttons under Suggested next steps to open the right tool on the case.
5. No case yet: type an empty folder next to Create case and press Create case; RV HashInv opens to create it.

| Field (as shown) | What it means | Required? | What to enter | Invalid when |
| --- | --- | --- | --- | --- |
| **Case folder** | The case folder to show: the folder that holds case.json, created by the intake tool (RV HashInv). | Required | A folder path, for example E:\CASE-014; press Open or Enter, use Browse..., a Recent case, or drop the folder on the window. | Not a folder. A folder without case.json opens with a warning that it is not a case yet. |
| **Recent** | The case folders opened before on this PC (kept in settings.json). | Optional (default: none until a case was opened) | Pick one in the list. | - |
| **Refresh** | Reads the case folder again (also done when the window regains the focus). | Button | Click (shown when a case is open). | - |
| **Close** | Closes the case view; nothing is written. | Button | Click (shown when a case is open). | - |
| **Create case** | An empty or new folder for a new case. RV Hub never writes case.json: it opens RV HashInv (the intake tool), which creates the case there. | Optional (default: empty (nothing is created)) | A folder path, for example E:\CASE-015, then press Create case. | Empty, a file instead of a folder, a folder that is already a case or is not empty, or RV HashInv not installed. |
| **Evidence copies in** | Where the evidence copies are now, when they are no longer at their registered path: the suggestions and the re-hash read the files there. Shared with the Verify tab. | Optional (default: empty (the registered paths)) | A folder path, for example E:\copies, or Browse...; leave empty when the evidence is where it was registered. | A folder that does not exist is refused and the field shows the previous value. |
| **Open &lt;tool&gt;** | Opens the suggested tool on the case (one button per suggestion, for example Open RV Timeline). | Button | Click. | - |

What it writes and shows:

- Nothing is written in the case folder: the view is read-only.
- Session log: %LOCALAPPDATA%\Rakvor\RV Hub\logs\&lt;SESSION-ID&gt;\audit.jsonl records each case opened, refreshed or closed and each tool launched.
- On screen: the case header, the Evidence table (ID, file, size, examined by), the Runs table (tool, run ID, time, findings H/M/L/I, timestamp, status), the findings by severity, problems reading the case and the suggestions.
- The case is read again when the window regains the focus (a tool may have added a run).

### Verify

Verifies the whole case: the case log, every run's audit log and recorded outputs, the timestamps, optionally the evidence again, and a cross-check by each run's own tool. An intact case shows that verification found no edited, deleted or reordered entry and no changed output (truncation and a full rewrite of a log need an outside anchor: the case log or a timestamp), not that a finding is true.

1. Fill Case folder (it follows the case opened in the Case tab).
2. Choose the options: re-hash the evidence, the cross-check, a TSA CA bundle, one or two hash algorithms.
3. Set the report language, the examiner and (optionally) the case ID; check the custody form, the trusted timestamp and the optional signing certificate.
4. Press Start verification and follow the progress bar; Cancel stops it and writes partial reports.
5. Read the summary and the Results table, then press Open report or Open run folder.

| Field (as shown) | What it means | Required? | What to enter | Invalid when |
| --- | --- | --- | --- | --- |
| **Case folder** | The case folder to verify (the folder that holds case.json). | Required | A folder path, for example E:\CASE-014, or Browse...; filled with the case opened in the Case tab. | Empty (Start verification stays disabled), not a case folder, or a Case ID of another case. |
| **Also re-hash the registered evidence files** | Reads every registered evidence file again and compares its hashes with the registry. | Optional (default: unticked) | Tick to re-hash (slower on large evidence). | - |
| **Evidence copies in** | Where the evidence copies are now, for the re-hash, when they are not at their registered path. Shared with the Case tab. | Optional (default: empty (the registered paths)) | A folder path or Browse... (enabled when the re-hash is ticked). | With the re-hash ticked, verification cannot start if the path does not point to an existing folder. The typed path stays in the field so you can correct it. |
| **Ask each run's own tool to verify its logs too (installed, Rakvor-signed tools)** | Asks each run's own tool (installed and Rakvor-signed) to verify its logs too, and reports when it disagrees. | Optional (default: ticked) | Tick or untick. | - |
| **TSA CA bundle** | PEM or DER root certificates used to check the TSA certificate chain of every timestamp token (--tsa-ca). | Optional (default: empty (chain not checked)) | A .pem, .crt, .cer or .der file, or Browse...; leave empty to skip the chain check. | A file that does not exist or cannot be read: the start is refused with a message. |
| **2. Hash algorithms (choose 1 or 2)** | The hash algorithms of the re-hash and of the run's own files. | Required | Tick one or two of md5, sha1, sha256, sha512, sha3-256, blake3 (sha256 at start); with two ticked the others are disabled. | No algorithm or more than two (the last box cannot be unticked). |
| **Report language** | Language of the reports: English, Español, Français or all three. | Optional (default: The interface language) | Pick in the list. | - |
| **Output folder if the case log is broken** | Where the run is written only if the case log is broken; otherwise it always goes into the case folder. | Optional (default: rakvor-out) | A folder path, for example D:\rakvor-out. | - |
| **Examiner** | Your name as recorded in the audit log and the reports. | Optional (default: your Windows user name) | Free text, for example Examiner 1. | - |
| **Case ID** | The case identifier, checked against case.json. | Optional (default: empty (the id in case.json)) | Text, for example CASE-2026-014; leave empty to use the case's own id. | An id of another case is refused. |
| **Custody form** | The custody form written with the reports: Colombia (Fiscalia) or France (scelle). | Optional (default: Colombia) | Pick in the list. | - |
| **Trusted timestamp** | Adds a trusted timestamp (RFC 3161) to the verification run's audit log, from the TSA address shown. | Optional (default: ticked, DigiCert's TSA address) | Tick, and keep or type the TSA address (an http:// or https:// URL). | TSA unreachable: the run goes on and a warning says the timestamp is missing (add it later with rv-hub timestamp). |
| **Signing certificate (.p12/.pfx)** | Your PKCS#12 certificate (.p12 or .pfx): every PDF report is signed with it. The file must contain an RSA private key. | Optional (default: empty (PDFs not signed)) | A file path or Browse...; leave empty for unsigned PDFs. The typed path is applied when the field loses focus or Enter is pressed. | A file that does not exist: the start is refused with a message. |
| **Certificate password** | The password of the signing certificate. Kept in memory only, never written to a log. | Optional (default: empty) | The certificate's password. | A wrong password: the certificate cannot be opened and an error is shown. |
| **Start verification** | Starts the verification with the settings shown; they are locked while it runs. | Button | Click (enabled when Case folder is filled). | - |
| **Cancel** | Stops the verification after the current item; partial reports are written and the cancellation is in the audit log. | Button | Click (shown while it runs). | - |
| **Open report** | Opens the run's statistics page (HTML report). | Button | Click after the run. | - |
| **Open run folder** | Opens the folder the results are in: &lt;CASE&gt;\runs\rv-hub\&lt;RUN-ID&gt;, or the output folder when the case log is broken. | Button | Click after the run. | - |

What it writes and shows:

- The verification run: &lt;CASE&gt;\runs\rv-hub\&lt;RUN-ID&gt;\logs (audit.jsonl, audit.log, hashes.csv, environment.json, timestamp-SEQ.tsr/.json) and &lt;CASE&gt;\runs\rv-hub\&lt;RUN-ID&gt;\reports (statistics.json, .html and .pdf per language, one folder per item).
- case-log.jsonl in the case folder gets run_started and run_finished for this run; no evidence file and nothing else in the case is changed.
- Only when the case log is broken is the run written to Output folder instead.
- On screen: progress, elapsed and remaining time, counts by severity, finding codes, the Results table (item, kind, status, findings) and the warnings.
- Session log: %LOCALAPPDATA%\Rakvor\RV Hub\logs\&lt;SESSION-ID&gt;\audit.jsonl records the options and the start; the options also go into the run's own audit log.

The evidence is never modified: Rakvor tools only read it. Every result is a signal, not a verdict: it says what was observed, not what it proves.
<!-- help:end -->

## Task 1: List the installed tools

1. Check the build once on this PC: `rv-hub self-test` must print `PASS` for every algorithm (exit code 0).
2. List the tools; add `--add-folder` for a portable folder, `--check-signatures` for the details of every signature,
   `--check-updates` to ask github.com for the latest releases, `--json` for scripts:

   ```powershell
   rv-hub tools
   ```

3. Read the table. On a workstation with three older Rakvor releases installed (install paths shortened to
   `%LOCALAPPDATA%`), it prints:

   ```text
   TOOL          VERSION  SOURCE                 SIGNATURE        PATH
   rv-certcheck  0.2.0    registry+PATH          signed (Rakvor)  %LOCALAPPDATA%\Programs\Rakvor\RV CertCheck
   rv-hashinv    0.3.1    registry+PATH+builtin  signed (Rakvor)  %LOCALAPPDATA%\Programs\Rakvor\RV HashInv
   rv-pdfauth    0.2.1    registry+PATH+builtin  signed (Rakvor)  %LOCALAPPDATA%\Programs\Rakvor\RV PDFAuth
   rv-triage     -        builtin                not installed    -
   rv-imgauth    -        builtin                not installed    -
   rv-rsmf       -        builtin                not installed    -
   rv-mailauth   -        builtin                not installed    -
   rv-avauth     -        builtin                not installed    -
   rv-timeline   -        builtin                not installed    -
   rv-report     -        builtin                not installed    -

   3 tool(s) found. Signature check: Authenticode, chain to the Rakvor root.
   ```

**What it writes:** only the hub's session log (`%LOCALAPPDATA%\Rakvor\RV Hub\logs\<SESSION-ID>\`, or
`RV_HUB_DATA_DIR`), with the SHA-256 of every executable. No case folder is written.

**How to read the result:** `signed (Rakvor)` means a valid Authenticode signature chaining to the Rakvor root. An
unsigned executable (a developer build) gives a warning line and exit code 0; an executable signed under another root
or whose signature does not verify gives exit code 3: do not use that copy. A tool whose `describe` fails (an old
release) is described from the built-in table, with a line saying so.

Tools options:

| Option | What it sets |
| --- | --- |
| `--add-folder` | Also look for tools in this folder and its subfolders (repeat for several). |
| `--check-signatures` | Print the signature of every executable (status, finding, reason or root thumbprint). |
| `--check-updates` | Ask github.com for the latest release of every tool (notify only). |
| `--json` | One JSON object for scripts. |
| `--lang` (`-l`) | Language of the printed text: en, es or fr. |
| `--actor` (`-a`) | Name written in the session log. |

## Task 2: Read the summary of a case

1. Point `case` at the case folder (the one with `case.json`); add `--evidence-dir` when the evidence copies are
   no longer at their registered path, `--add-folder` to use the tools of a portable folder for the suggestions:

   ```powershell
   rv-hub case --case-dir case
   ```

2. Read the summary. On a copy of the sample case (`examples\sample\case`) in `case`:

   ```text
   Case SAMPLE-1  jurisdiction: Colombia  created: 2026-10-29T11:00:57.077Z
     case
   Evidence items: 5
   Case log: intact (quick check; `rv-hub verify` verifies the whole case)
   Findings: high 0, medium 0, low 1, info 6

   Runs:
     TOOL        RUN ID                   STARTED (UTC)             STATUS     FINDINGS H/M/L/I  TIMESTAMP
     rv-hashinv  20261029T110057Z-48a8f9  2026-10-29T11:00:57.104Z  completed  0/0/0/0           off
     rv-pdfauth  20261029T110057Z-221da1  2026-10-29T11:00:57.182Z  completed  0/0/0/1           off
     rv-imgauth  20261029T110057Z-95dba9  2026-10-29T11:00:57.273Z  completed  0/0/1/2           off
     rv-rsmf     20261029T110057Z-c0bff8  2026-10-29T11:00:57.396Z  completed  0/0/0/3           off

   Problems: none

   Suggested next steps:
     - rv-hub launch rv-timeline: Runs of two or more tools are complete and no case timeline has been built yet: RV Timeline puts their events in one timeline.
   ```

**What it writes:** nothing. The case folder is read, never changed.

**How to read the result:** this is a summary, not a verification: the case-log check is quick, and the findings
are the tools' own counts. Each suggestion says why; it never replaces the examiner's judgement. `--json` prints one
`rakvor.hub-case/1` object. Exit code 1 means that the folder has no `case.json` (the summary is still printed); exit
code 2 means a folder that does not exist.

Case options:

| Option | What it sets |
| --- | --- |
| `--case-dir` | The case folder. Required. |
| `--evidence-dir` | Where the evidence copies are now (looked up by file name). |
| `--add-folder` | Also use the tools of this folder for the suggestions. |
| `--json` | One `rakvor.hub-case/1` object. |
| `--lang` (`-l`) | Language of the printed text and of the suggestions' reasons. |

## Task 3: Open a tool on the case

1. Choose the tool (from the suggestions, or any listed tool):

   ```powershell
   rv-hub launch rv-timeline --case-dir case
   ```

2. The tool's desktop app opens with the case folder filled in, and the hub prints its process id. A tool that is not
   Rakvor-signed (a developer build) is refused unless you add `--yes-untrusted`, which is recorded first. Use
   `--add-folder` for a portable copy, `--lang` and `--actor` for the messages and the session log.

**What it writes:** the session log (`tool_launched` with the tool, version, executable SHA-256, signature, case and
pid). The tool writes its own run into the case.

**How to read the result:** exit code 0 means that the tool started. Exit code 1 means that it is not installed or
could not start; exit code 2 an unknown tool name or, for an analysis tool, a folder that is not a case; exit code 3
a tool that is not Rakvor-signed without `--yes-untrusted`, or an executable that changed since it was listed.
RV Triage (collection) always opens without the case: it runs on the machine being collected.

## Task 4: Verify a case

1. Run `verify` on the case folder:

   ```powershell
   rv-hub verify --case-dir case --lang es --actor "Ana Ruiz" --no-timestamp
   ```

2. Read the summary. On the same copy, on a workstation where RV HashInv and RV PDFAuth are installed (so they can
   be asked; RV ImgAuth and RV RSMF are not):

   ```text
   DONE  run 20261201T171519Z-42cc3e
     items: 5  bytes: 66337  errors: 0  elapsed: 13.6 s
     findings: high 0, medium 0, low 0, info 6
     codes: CROSSCHECK_UNAVAILABLE, RUN_LOG_INTACT
     timestamp: off
     report: case\runs/rv-hub/20261201T171519Z-42cc3e\reports\statistics.es.html
     logs:   case\runs/rv-hub/20261201T171519Z-42cc3e\logs
     case:   SAMPLE-1 (run recorded in the case log) | runs 4 (intact 4, broken 0, outputs changed 0, not in case log 0) | evidence re-hashed 0 (match 0, differ 0, missing 0) | cross-check agree 2, disagree 0, not done 2
   ```

3. To read the evidence again, add `--rehash` (and `--evidence-dir` where the copies are now). With a copy of
   `examples\sample\evidence` in `copies`, `rv-hub verify --case-dir case --rehash --evidence-dir copies --crosscheck off
   --no-timestamp` ends with `evidence re-hashed 5 (match 5, differ 0, missing 0)`.

**What it writes:** its own run inside the case, `<case>\runs\rv-hub\<RUN-ID>\` (logs and reports, one item per case
log, run and evidence file), and the run's `run_started` and `run_finished` entries in `case-log.jsonl`. Nothing
else in the case changes. When the case log itself fails verification it is never extended: the run goes to `--out`.

**How to read the result:** exit code 0 means no high-severity finding: every chain, link, timestamp and recorded
output checked is intact. `CROSSCHECK_UNAVAILABLE` (info) means that a run's own tool could not be asked (not
installed here); a different answer from that tool is the high finding `TOOL_VERIFY_DISAGREES`. Exit code 3 means at
least one high finding (a broken run, a changed output, evidence that differs from the registry). An intact case
shows that verification found no edited, deleted or reordered entry and no changed output (truncation and a full
rewrite of a log need an outside anchor: the case log or a timestamp); it does not prove that a finding is right.

Verify options:

| Option | What it sets |
| --- | --- |
| `--case-dir` | The case folder. Required. |
| `--rehash` | Also read every registered evidence file again. |
| `--evidence-dir` | Where the evidence copies are now (looked up by file name). |
| `--evidence` (`-E`) | Only these evidence ids (`E0001,E0002`). |
| `--crosscheck` | `auto` (default: ask each run's own tool) or `off`. |
| `--add-folder` | Also look for the tools to ask in this folder. |
| `--tool-exe` | Ask this executable for a tool (`rv-pdfauth=D:\portable\rv-pdfauth.exe`). |
| `--tsa-ca` | CA bundle the TSA certificate of every token must chain to. |
| `--hash` (`-H`) | One or two of md5, sha1, sha256, sha512, sha3-256, blake3 (default sha256). |
| `--lang` (`-l`) | Report language(s): en, es, fr (comma-separated) or all. |
| `--actor` (`-a`) | Examiner name in the audit log and the reports. |
| `--case` (`-c`) | The case id: when given, it must match `case.json`. |
| `--jurisdiction` (`-j`) | Recorded; the case's own jurisdiction sets the custody form. |
| `--out` (`-o`) | Where the run goes only when the case log is broken (default `rakvor-out`). |
| `--progress` (`-p`) | bar, jsonl or none. |
| `--tsa-url`, `--no-timestamp` | RFC 3161 authority for the run's own log, or no request (Task 6). |
| `--sign-cert`, `--sign-pass-env` | Sign every PDF with your certificate; the variable that holds its password. |

## Task 5: Verify a log or a case folder

1. Check one run's audit log with `verify-log` (an rv-hub verification run, a hub session log, or any Rakvor tool's
   run), or the whole case folder with `verify-case`:

   ```powershell
   rv-hub verify-log case\runs\rv-hub\20261201T171519Z-42cc3e\logs
   rv-hub verify-case case
   ```

2. Read the output (after the two verifications of Task 4):

   ```text
   OK  32 entries, chain intact: case\runs\rv-hub\20261201T171519Z-42cc3e\logs\audit.jsonl
       truncation: the final entry #32 is anchored by the case log (run_finished)
       outputs: 60 verified of 60 recorded (sha256)
   OK  case SAMPLE-1: 14 case-log entries, 5 registered items, 6 runs verified: case
       outputs: 317 verified of 317 recorded by the runs' audit logs
       final case-log entry: #14 9f2c…
       note: a case whose logs were all rewritten, or cut at the end with their run folders, cannot be told from an original: compare the final hash with a copy kept elsewhere
   ```

3. Add `--tsa-ca <TSA roots.pem>` to `verify-log` to check the TSA certificate chain too, and `--rehash` to
   `verify-case` to read every registered item again.

**What it writes:** nothing. Both commands only read.

**How to read the result:** `OK` (exit code 0) means that no entry was edited, deleted or re-ordered, that the log
still reaches the entry the case log recorded (the `truncation` line says which entries are anchored), and that every recorded output still has its digest. `verify-case` is the same
check every Rakvor tool has; `verify` (Task 4) adds the report, the per-item findings and the cross-check. A run folder that the case log does not announce, or a finished run whose end
is missing there, is a problem too. Items registered on a network path are named, not opened, unless you add
`--allow-network-paths`: whoever made the case wrote that path. Add
`--tsa-ca <CA bundle>` to check who issued the timestamps too; without it, that is a warning. `BROKEN`
(exit code 3) lists one problem per line. Exit code 1 means that the log or the `--tsa-ca` file cannot be read
(`verify-log`), or that the folder is not a case folder (`verify-case`).

## Task 6: Add the timestamp after offline work

1. Offline, verify with `--no-timestamp` (or `RV_NO_TIMESTAMP=1`); without it, an offline run shows
   `timestamp: pending`.
2. Once the network is back, timestamp the run's log folder:

   ```powershell
   rv-hub timestamp case\runs\rv-hub\20261201T171540Z-86228c\logs
   ```

3. Read the result: `OK  timestamp 2026-12-01T17:15:51Z by http://timestamp.digicert.com covers entry #51`. Use
   `--tsa-url` to choose another authority, and `--actor` to name the examiner in the new audit entry.
4. Run `verify-log` on the same folder. It now shows the timestamp line and `TSA signature valid`:

   ```text
   OK  52 entries, chain intact: case\runs\rv-hub\20261201T171540Z-86228c\logs\audit.jsonl
       timestamp 2026-12-01T17:15:51Z by http://timestamp.digicert.com covers entry #51: TSA signature valid (signer: CN=DigiCert SHA256 RSA4096 Timestamp Responder 2026 1,O=DigiCert\, Inc.,C=US); chain not checked (pass --tsa-ca <CA bundle> to validate it)
       truncation: entries up to #51 are anchored by the case log (run_finished); 1 entry after it (timestamp_obtained) cannot be proven complete
       outputs: 126 verified of 127 recorded (sha256), 1 skipped
       not re-hashed: logs/timestamp-00051.tsr (RFC 3161 token: checked by the timestamp verification)
   ```

**What it writes:** `timestamp-<SEQ>.tsr` (the RFC 3161 token) and `timestamp-<SEQ>.json` in the log folder, and
the `timestamp_obtained` entry in `audit.jsonl`.

**How to read the result:** exit code 0 means that the timestamp was obtained and logged. Exit code 1 means that the
authority could not be reached; nothing changed, so try again later. Exit code 3 means that the log is missing or
broken; no timestamp is added to a log whose chain is broken. The timestamp proves when the verification log existed. It is
eIDAS-qualified only if the TSA address is that of a qualified trust service provider (QTSP) on an EU trusted list;
the default address (DigiCert) is not one (to be verified with counsel for each filing).

## Other commands

| Command | What it does |
| --- | --- |
| `rv-hub self-test` | Checks every hash algorithm against published test values. |
| `rv-hub update-check` | Tells you whether a newer release of RV Hub is published. It only notifies: nothing is downloaded. `RV_NO_UPDATE_CHECK=1` turns it off. |
| `rv-hub install TOOL` | Installs or updates a Rakvor tool (or `rv-hub install rv-hub`, RV Hub itself) from its latest release: the installer's SHA-256 must match `SHA256SUMS` and its signature must chain to the Rakvor root, then it opens for you to follow. `--download-only` stops after the checks and prints the installer's path. Every step goes to the session log; `RV_NO_UPDATE_CHECK=1` turns it off. |
| `rv-hub describe --json` | Prints RV Hub's own description (schema `rakvor.describe/1`). It reads and writes nothing. |

## Exit codes

| Code | Meaning | Returned by |
| --- | --- | --- |
| 0 | `tools`: no bad signature; `case`: summary printed; `launch`: the tool started; `verify`: no high-severity finding; the log commands: everything checked is intact. | every command |
| 1 | Runtime error: the session log cannot be written, a tool not installed or that could not start (`launch`), case log locked, output not writable, a `--tsa-ca` or signing certificate that cannot be read, TSA unreachable (`timestamp` only), not a case folder (`case`, `verify-case`), a failed self-test, or an update check that could not be made. For `install`: turned off, a download failed, or the installer was cancelled or failed. | every command except `describe` |
| 2 | Usage error: unknown option or bad value, unknown tool name or a folder that is not a case (`launch`), a folder that does not exist (`case`), a folder that is not a case folder or `--case` of another case (`verify`). For `install`: a tool RV Hub does not install. | every command |
| 3 | `tools`: an executable signed under another root or with a signature that does not verify; `launch`: refused (not Rakvor-signed without `--yes-untrusted`, or changed since it was listed); `verify`: at least one high-severity finding; a broken log, a failed case check, or (for `update-check`) a newer release. For `install`: the installer refused (SHA-256 not matching `SHA256SUMS`, or not signed under the Rakvor root). | `tools`, `launch`, `verify`, `verify-log`, `verify-case`, `timestamp`, `update-check`, `install` |
| 130 | Cancelled with Ctrl+C: the cancellation is in the audit log. | `verify` |

## Where the outputs go

```mermaid
flowchart TB
    D["%LOCALAPPDATA%\Rakvor\RV Hub (or RV_HUB_DATA_DIR)"] --> S["logs/SESSION-ID/<br/>audit.jsonl · audit.log · environment.json"]
    D --> ST["settings.json<br/>added folders · recent cases · interface language"]
    C["--case-dir CASE"] --> RUN["runs/rv-hub/&lt;RUN-ID&gt;/"]
    RUN --> L["logs/<br/>audit.jsonl · audit.log · hashes.csv · environment.json · timestamp-SEQ.tsr/.json"]
    RUN --> R["reports/<br/>statistics.json/.LANG.html/.LANG.pdf · items/NNNNN-name/"]
    C --> CJ["case-log.jsonl<br/>run_started · run_finished"]
```

`tools` and `launch` write only the hub's session log; `case` writes nothing. `verify` writes its run inside the case folder, under
`<CASE>/runs/rv-hub/<RUN-ID>/`, and only falls back to `--out` when the case log itself is broken. Keep the case
folder whole: each run's log folder records what was checked.
