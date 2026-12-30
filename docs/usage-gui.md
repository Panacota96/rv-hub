# Using the desktop app (Windows 10/11)

Start **RV Hub** from the Start menu ("Rakvor") or double-click `rv-hub-gui.exe` (portable zip). The app also runs
on virtual machines without a graphics driver (software rendering). `rv-hub-gui.exe --case-dir E:\CASE-014`, or a
case folder dropped on the icon, opens that case at start.

One window, three tabs: **Tools** (which Rakvor tools are installed and trustworthy), **Case** (what has been done
and what is next) and **Verify** (whole-case verification). The interface language (English, Español, Français) is
chosen top right and changes every label at once; it is independent of the report language. What each button does and what it writes, task by
task: [quick-guide.md](quick-guide.md).

```mermaid
flowchart LR
    T["Tools<br/>cards · signature badges · Launch"] -->|Launch on the open case| X[["tool GUI --case-dir CASE"]]
    C["Case<br/>open / create · evidence · runs · suggestions"] -->|one-click suggestion| X
    C -->|Create case| H[["rv-hashinv GUI --case-dir EMPTY"]]
    V["Verify<br/>options · progress · results"] -->|writes only runs/rv-hub/RUN-ID| K[("case folder")]
    X --> K
    H --> K
    K -->|Refresh, or window regains focus| C
```

## How to use (help in the app)

Every tab has a **How to use** button in the top bar, next to the tab buttons. It opens a panel over the window with
the help of the current tab: what the tab is for, the steps in order, a table of every field and button (its label
as shown, what it means, whether it is required, and the default when it is optional, what to enter, what makes it
invalid), what the tab writes and where, and the path of the full guide in the install folder
(`docs\quick-guide.md`, in the interface language). The screen list at the top of the panel switches to the help of
another tab. **Close** or Escape closes it. In the form itself, required fields end with ` *`, and hovering over a
field shows the same meaning text. Opening, switching and closing the panel are recorded in the session log
(`ui_help_opened`, `ui_help_screen_selected`, `ui_help_guide_opened`, `ui_help_closed`). The same text, generated
from the same data, is in [quick-guide.md](quick-guide.md) ("In-app help").

For each guide request, `ui_help_guide_opened` records the path and a `result`. If the path check fails,
`refused` means nothing was launched. If the viewer could not be started, `launch_failed` includes the system
error in `error` and the panel shows a message. A successful retry clears it. `launch_requested` means the
system accepted the request. It does not confirm that the viewer displayed the guide.

```mermaid
flowchart LR
    B["How to use<br/>(top bar, every tab)"] --> P["Help panel<br/>current tab"]
    P --> S["purpose · steps"]
    P --> F["fields table<br/>label · meaning · required/default · input · invalid when"]
    P --> O["outputs<br/>runs/rv-hub/RUN-ID · session log"]
    P --> G["docs\quick-guide*.md<br/>in the install folder"]
    D[("i18n/LANG.json<br/>section help")] --> P
    D --> Q["quick guide tables<br/>(generated, tested)"]
    D --> T["hover text and * on<br/>required fields"]
```

## Tools

![Tools tab](images/hub-tools.png)

One card per tool found in the installed programs, `%LOCALAPPDATA%\Programs\Rakvor`, the `PATH` and the folders you
add. A known tool (rv-triage, rv-hashinv, rv-pdfauth, rv-imgauth, rv-rsmf, rv-certcheck, rv-mailauth, rv-avauth, rv-timeline, rv-report) that is not
found is shown dimmed as *not installed*. RV Triage's card is labelled *collection — runs on the suspect machine*: its
Launch opens it with no arguments, never on the open case (it runs on the machine being collected, from removable
media; register its package with RV HashInv). Each card shows the version, where it was
found, the install path and the signature badge of the GUI executable:

| Badge | Meaning | Launch |
| --- | --- | --- |
| green **Rakvor-signed** | valid Authenticode signature chaining to the Rakvor root | starts at once |
| amber **Unsigned** | no signature (e.g. a developer build) | asks first, stating the risk |
| red **Signed by another root** | signed, but not published by Rakvor | asks first, stating the risk |
| red **Invalid signature** | modified after signing, or broken | asks first, stating the risk |
| grey **Signature not checked** | not Windows, or the file could not be checked | asks first, stating the risk |

**Launch** opens the tool on the open case (`--case-dir`). With no case open, it opens the tool without one, after
asking. RV Triage (collection) always opens without arguments, even with a case open. The executable is hashed and its signature checked again at launch; if it changed since the list was made,
you are asked again or the launch is refused (refresh the list).

**Portable folders**: a text field, *Browse…* (Windows) and **Add** add e.g. an unzipped release on a USB stick,
**Remove** takes one out; **Refresh** looks again. Added folders are remembered. **Check for new releases (every
Rakvor tool)** asks github.com for the latest release of each tool; the check itself downloads nothing (the install and update
buttons below download only when clicked).

**Install latest** (a tool that is not installed) and **Update to X.Y.Z** (a newer release was found) first open
a confirmation dialog: the tool's title and id, the version to install (and the installed one for an update),
the release page, and what happens next (download `setup.exe` and `SHA256SUMS` from github.com, check the
SHA-256 and the Rakvor signature, then open the normal installer, where you accept the licence), and what a pass
does not prove (`SHA256SUMS` comes from the same release, so a compromised GitHub account or signing key passes
both checks; the signature does not say which tool or version; revocation is not checked). **Install** goes on
(recorded before anything is downloaded; if it cannot be recorded, nothing starts), **Cancel** or Escape stops
(recorded too); the list is refreshed
when the installer ends. **Update RV Hub**, next to the new-release line at the top, asks the same way, then
closes the hub so the installer can replace it. On a dimmed *not installed* card the install control stays at
full strength: **Install latest**; disabled with *Checking the latest release…* while the check runs; the reason
and **Retry** when the check failed; or a note that installing from the hub is off (tick *Check for new
releases* to turn it back on). See [usage.md](usage.md) (2.7) for the checks.

While the tool list is being made (at start-up) or refreshed (after an install, **Refresh** or a folder added),
no card offers an install or an update: a card not yet known as installed says *Looking for installed tools…*,
and the dialog's **Install** waits until the list is known. An install of the version already installed (or an
older one) is refused and recorded (`install_not_needed`), as `rv-hub install` does. When a release is listed
before its files are uploaded (`SHA256SUMS` or `setup.exe` answers HTTP 404), the notice says that the release
files are not published yet: try again in a few minutes.

Messages (a tool started, an install finished, an error) appear in a notice under the tabs. A long notice wraps
to the window's width; **Close** next to it dismisses it.

## Case

![Case tab](images/hub-case.png)

- **Open** a case folder (the folder with `case.json`): type or paste it, use *Browse…*, pick one of the **Recent**
  cases, or drop the folder on the window (on any tab).
- **Create case** starts rv-hashinv on an empty (or new) folder: the intake tool creates `case.json`. RV Hub never
  writes `case.json` itself.
- The header shows the case id, the jurisdiction (custody form) and a quick check of the case-log chain.
- **Evidence**: id, file, size and the tools whose runs examined each item. A case with no evidence yet adds
  "Collected with RV Triage? Register its package folder with RV HashInv."
- **Runs**: tool, run id, time (UTC), findings High / Medium / Low / Info, timestamp (obtained, pending, off) and
  status. A run in which a verification of this session found a problem
  says so here until the same check finds none.
- **Findings by severity** over all runs, and any **problems** reading the folder. A broken case log is listed first, in
  red.
- **Evidence copies in** (optional): the folder where the evidence is now, when it is no longer at its registered
  path. Suggestions that depend on a file's content (a `.txt` that is a WhatsApp export, a file whose content is
  a PDF, an image or an email, an Outlook `.msg` whose message class says email or Teams) look for it there by file name, as `rv-hub case --evidence-dir` does. It is the same value as
  the Verify tab's re-hash folder; a folder that does not exist is refused.
- **Suggested next steps**, each with its reason and a one-click button that opens the suggested tool on the case.
  RV Timeline is suggested once runs of two or more tools are complete and the case has no timeline newer than
  them (in the screenshot it is not installed, so the line says so instead of offering the button).
  When the case log is broken, going to **Verify** is the first step. For a pending timestamp, each run shows the
  command to run when online (`<tool> timestamp "<run>\logs"`) with a **Copy command** button.

The view is read-only: nothing in the case folder is changed. It is read again with **Refresh** and whenever the
window regains the focus (for example after closing a tool that added a run).

## Verify

The options of `rv-hub verify`: the case folder (follows the open case), *re-hash the registered evidence* (with an
optional folder where the copies are now, shared with the Case tab), the cross-check (ask each run's own
installed, Rakvor-signed tool to verify its logs too), the **TSA CA bundle** (`--tsa-ca`: PEM or DER roots; with
it, every run's timestamp token is also checked for a TSA certificate chain to those roots at the token's genTime;
without it the TSA signature is checked and the chain is reported as not checked; an unreadable bundle is refused
before the run starts), 1 or 2 hash algorithms, the report language, the examiner and case id, and the trust section
(trusted timestamp, PDF signing certificate and password — kept in memory only — and the custody form). The
signing certificate path is applied (and recorded once) when you leave the field or press Enter, so a path with
spaces can be typed as it is.

**Start verification** shows progress, the elapsed time (always moving), the estimated time remaining and **Cancel**.
Closing the window during a verification also requests cancellation. The window stays until the partial reports and
the audit log are complete (a pending timestamp request can take up to 15 seconds, and a file on a storage device
that does not answer, longer). If the verification itself fails or the case log cannot be completed, the error is
shown and you close the window again.
Cancellation does not interrupt a cross-check. The hub waits up to 120 seconds for the current tool's `verify-log`.
An installation still being checked when the window starts closing stops before its installer starts.
The results table has one row per item — the case log, each run, each re-hashed evidence file — with its verdict
(ok, attention, problem) and its findings by name (the code is in the tooltip). Above it, one line says the worst
verdict and names the items that have it, followed by the findings by severity, the timestamp state and the folder
the results are in. A green line means that these checks found no problem, not that the case is authentic. The
line is amber when not every item was checked or some checks could not be made, and the lines below it say what was not
checked. The Case tab keeps naming the items with a problem until they verify without one, while the app is open. **Open
report** opens the statistics page in the report language; **Open run folder** opens that folder:
`<case>/runs/rv-hub/<RUN-ID>`, or the output folder when the case log is broken, because a broken case is never
written to.

## What the app records

Every action is written, with its time (`at_utc`), to the hub's session log
(`%LOCALAPPDATA%\Rakvor\RV Hub\logs\<SESSION-ID>\audit.jsonl`, a hash chain). Verify options also go into the
verification run's own audit log, as in every Rakvor tool.

| Action | Logged as |
| --- | --- |
| Switch tab / interface language | `ui_tab_selected`, `ui_interface_language_changed` |
| Refresh tools, add / remove a folder | `ui_tools_refreshed`, `ui_tools_listed`, `ui_folder_added`, `ui_folder_removed`; `discovery_failed` when the search for tools stops without a result |
| Launch | `ui_launch_clicked`, then the core's `tool_launched` (tool, version, exe SHA-256, signature, case, pid) |
| Confirm an untrusted tool | `ui_launch_untrusted_confirmed`, then the core's `tool_untrusted_confirmed` |
| Confirm a launch without a case / cancel the dialog | `ui_launch_without_case_confirmed`, `ui_launch_cancelled` |
| Open / refresh / close a case, create a case | `ui_case_opened`, `ui_case_refreshed`, `ui_case_closed`, `ui_create_case_clicked` |
| Set the evidence folder in the Case tab | `ui_case_evidence_dir_changed` (and `ui_evidence_dir_changed` in the next verification run) |
| Change a Verify option | `ui_rehash_changed`, `ui_crosscheck_changed`, `ui_tsa_ca_changed`, `ui_hash_selection_changed`, … |
| Start / cancel a verification | `ui_verify_started` (+ `ui_start_clicked` in the run), `ui_cancel_clicked`; `verify_interrupted` when the verification stops without a result |
| Close the window during a verification | `ui_window_close_requested` once in the session log. In the run, `run_cancelled` if cancellation is detected while processing items, then `run_finished` |
| Open the report / the run folder | `ui_report_opened`, `ui_run_folder_opened` |
| Install or update a tool, update the hub | `ui_install_clicked` (the dialog opens), `ui_install_confirmed` or `ui_install_cancelled`, `ui_release_check_retried` (**Retry**), then the core's `install_*` steps (URL, size, SHA-256, checksum match, signature, pid, exit code, cleanup); `install_handed_over`, `hub_closing_for_update`; `install_left_running` when the window closes during a tool's installer; `install_interrupted` when the outcome of an install is unknown |

## Settings

Added folders, recent cases and the interface language are saved in `settings.json` in the hub data folder
(`%LOCALAPPDATA%\Rakvor\RV Hub`; override with `RV_HUB_DATA_DIR`). When that folder cannot be written, a folder in
the temp directory is used instead and the window says so; when neither can be written, settings last for the
session only. When no session log can be created, launching is disabled (it must be audited).

## Same results as the command line

The Verify tab calls the same engine as `rv-hub verify`; `environment.json` records `"frontend": "gui"`.
