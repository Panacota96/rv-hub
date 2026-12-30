//! The window. Drawing only: rules live in `state`, work lives in the core (discovery and verification on worker
//! threads). Rakvor dark theme; three tabs (Tools, Case, Verify); interface language EN/ES/FR switchable at any
//! time (texts from i18n "ui").

use crate::help::Help;
use crate::state::verify::Verdict;
use crate::state::{
    Badge, CaseModel, HubState, InstallButton, LaunchEnv, LaunchTarget, Phase, ReleaseCheck, Tab,
    Tone, ToolCard, install_control, status_key,
};
use eframe::egui;
use rv_hub_core::i18n::label_value;
use rv_hub_core::launch::{DetachedSpawner, Spawner};
use rv_hub_core::report::ItemKind;
use rv_hub_core::signature::{OsVerifier, SignatureVerifier};
use rv_hub_core::suggest::Action;
use rv_hub_core::tools::ToolInfo;
use rv_hub_core::{Event, HashAlgo, RunConfig, RunSummary, TOOL_VERSION};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

// Rakvor palette
const NIGHT: egui::Color32 = egui::Color32::from_rgb(0x0D, 0x11, 0x17);
const NIGHT2: egui::Color32 = egui::Color32::from_rgb(0x1A, 0x1F, 0x26);
const EDGE: egui::Color32 = egui::Color32::from_rgb(0x2B, 0x32, 0x40);
const BLUE: egui::Color32 = egui::Color32::from_rgb(0x2A, 0x5C, 0xFF);
const VIOLET: egui::Color32 = egui::Color32::from_rgb(0x6B, 0x00, 0xFF);
const CYAN: egui::Color32 = egui::Color32::from_rgb(0x00, 0xE5, 0xFF);
const MIST: egui::Color32 = egui::Color32::from_rgb(0xE6, 0xE6, 0xE6);
const GREEN: egui::Color32 = egui::Color32::from_rgb(0x3F, 0xB9, 0x50);
const AMBER: egui::Color32 = egui::Color32::from_rgb(0xFF, 0xB0, 0x40);
const RED: egui::Color32 = egui::Color32::from_rgb(0xFF, 0x6B, 0x6B);
const GREY: egui::Color32 = egui::Color32::from_rgb(0x8B, 0x94, 0x9E);
const UI_LANGS: [(&str, &str); 3] = [("en", "English"), ("es", "Español"), ("fr", "Français")];

fn tone_color(t: Tone) -> egui::Color32 {
    match t {
        Tone::Green => GREEN,
        Tone::Amber => AMBER,
        Tone::Red => RED,
        Tone::Grey => GREY,
    }
}

enum Msg {
    Event(Event),
    Done(Box<Result<RunSummary, rv_hub_core::case::CaseError>>),
}

/// What the install worker reports (rv_hub_core::install): every audited step, then the end.
enum InstallMsg {
    /// One `install_*` step for the session log; the worker waits for the answer and stops when it could not be
    /// written.
    Log(
        String,
        serde_json::Value,
        std::sync::mpsc::Sender<Result<(), String>>,
    ),
    /// RV Hub's own installer has started: the window closes so the installer can replace the hub (unless a
    /// verification is running).
    HubInstallerStarted(Box<rv_hub_core::install::Prepared>),
    /// The tool's installer ended (its exit code), or the install stopped (why; worded by the window in the
    /// interface language).
    Done(Result<Option<i32>, rv_hub_core::install::InstallError>),
}

pub struct HubApp {
    state: HubState,
    verifier: Box<dyn SignatureVerifier>,
    spawner: Box<dyn Spawner>,
    rx: Option<Receiver<Msg>>,
    /// `RunFinished`, held back until the worker's result arrives: the window stays locked until then.
    final_event: Option<Event>,
    worker: Option<JoinHandle<()>>,
    closing: Option<crate::state::Notice>,
    run_error: bool,
    discover_rx: Option<Receiver<Vec<ToolInfo>>>,
    cancel: Arc<AtomicBool>,
    started: Option<Instant>,
    themed: bool,
    /// The window had the focus in the last frame (the case view is re-read when it comes back).
    focused: bool,
    /// Text being typed; applied (and audited) on Enter or a button.
    case_entry: String,
    create_entry: String,
    folder_entry: String,
    verify_case_entry: String,
    case_evidence_entry: String,
    verify_evidence_entry: String,
    tsa_ca_entry: String,
    /// The signing certificate path being typed: applied (trimmed, and audited once) when the field loses the
    /// focus or Enter is pressed, not at every keystroke (HUB-QA-07).
    sign_cert_entry: String,
    /// The height of the tallest card of each row of the Tools tab in the last frame: the cards of a row are
    /// drawn as tall as that one (HUB-QA-14).
    card_rows: Vec<f32>,
    /// The latest release of every tool, once the start-up (or Refresh) check finished (rv_hub_core::releases).
    latest: Option<rv_hub_core::releases::Latest>,
    /// The same check as it stands (running, off, finished), read once per frame of the Tools tab: it decides
    /// each card's install control ([`install_control`]).
    release_check: ReleaseCheck,
    /// The release-check setting could not be saved.
    release_error: Option<String>,
    /// The release check is turned off (read once per frame): no install or update button.
    release_off: bool,
    /// The install running on a worker thread (tool, version) and its messages.
    installing: Option<(String, String)>,
    install_rx: Option<Receiver<InstallMsg>>,
    /// The "How to use" panel (help.rs) over the registry help_fields::SCREENS.
    help: Help,
}

/// Applies the Rakvor dark theme.
pub fn apply_theme(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = NIGHT;
    v.window_fill = NIGHT2;
    v.extreme_bg_color = NIGHT2; // text fields
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, EDGE);
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, EDGE);
    v.faint_bg_color = egui::Color32::from_rgb(0x14, 0x19, 0x20);
    v.override_text_color = Some(MIST);
    v.selection.bg_fill = BLUE;
    v.hyperlink_color = CYAN;
    v.widgets.inactive.bg_fill = NIGHT2;
    v.widgets.inactive.weak_bg_fill = NIGHT2;
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, CYAN);
    v.widgets.active.bg_fill = BLUE;
    ctx.set_visuals(v);
}

impl HubApp {
    /// The real window: settings and session log in the hub data folder, OS signature check, detached spawner.
    pub fn new() -> Self {
        Self::from_parts(
            HubState::start_default(),
            Box::new(OsVerifier),
            Box::new(DetachedSpawner),
        )
    }

    /// A window over an existing state (headless rendering, e.g. the documentation screenshots). No discovery
    /// is started when the state already holds one.
    pub fn from_parts(
        state: HubState,
        verifier: Box<dyn SignatureVerifier>,
        spawner: Box<dyn Spawner>,
    ) -> Self {
        let case_entry = state
            .case
            .as_ref()
            .map(|c| c.view.dir.display().to_string())
            .unwrap_or_default();
        let verify_case_entry = state.verify.case_dir.clone();
        let case_evidence_entry = state.verify.evidence_dir.clone();
        let verify_evidence_entry = state.verify.evidence_dir.clone();
        let tsa_ca_entry = state.verify.tsa_ca.clone();
        let sign_cert_entry = state.verify.sign_cert.clone();
        let mut app = HubApp {
            state,
            verifier,
            spawner,
            rx: None,
            final_event: None,
            worker: None,
            closing: None,
            run_error: false,
            discover_rx: None,
            cancel: Arc::new(AtomicBool::new(false)),
            started: None,
            themed: false,
            focused: true,
            case_entry,
            create_entry: String::new(),
            folder_entry: String::new(),
            verify_case_entry,
            case_evidence_entry,
            verify_evidence_entry,
            tsa_ca_entry,
            sign_cert_entry,
            card_rows: vec![],
            latest: None,
            release_check: None,
            release_error: None,
            release_off: rv_hub_core::update::disabled(),
            installing: None,
            install_rx: None,
            help: Help::new(
                |l| rv_hub_core::i18n::catalog(l).root(),
                crate::help_fields::SCREENS,
            ),
        };
        if !app.state.discovered {
            app.state.discovering = true;
        }
        app
    }

    /// `--case-dir DIR` (or a folder given to the executable) opens that case.
    pub fn with_args(args: impl IntoIterator<Item = std::ffi::OsString>) -> Self {
        let mut app = Self::new();
        let args: Vec<std::ffi::OsString> = args.into_iter().collect();
        let dir = match args.iter().position(|a| a == "--case-dir") {
            Some(i) => args.get(i + 1).cloned(),
            None => args.first().cloned(),
        };
        if let Some(d) = dir {
            let text = PathBuf::from(d).display().to_string();
            app.state.audit(
                "ui_case_dir_from_launcher",
                serde_json::json!({"path": text}),
            );
            if app.state.open_case(&text) {
                app.state.set_tab(Tab::Case);
            }
            app.sync_entries();
        }
        app
    }

    pub fn state(&self) -> &HubState {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut HubState {
        &mut self.state
    }

    fn sync_entries(&mut self) {
        if let Some(c) = &self.state.case {
            self.case_entry = c.view.dir.display().to_string();
        }
        self.verify_case_entry = self.state.verify.case_dir.clone();
        self.sync_option_entries();
    }

    /// Applies pending option edits before switching tabs or starting a verification. Returns false if
    /// the Verify evidence folder was refused.
    fn commit_entries(&mut self) -> bool {
        if self.case_evidence_entry.trim().trim_matches('"') != self.state.verify.evidence_dir {
            self.commit_case_evidence_entry();
        }
        let evidence_ok = self.commit_verify_evidence_entry();
        self.state.verify.set_tsa_ca(&self.tsa_ca_entry);
        self.state.verify.set_sign_cert(&self.sign_cert_entry);
        self.sign_cert_entry = self.state.verify.sign_cert.clone();
        self.sync_option_entries();
        evidence_ok
    }

    fn commit_case_evidence_entry(&mut self) {
        if self.state.set_evidence_dir(&self.case_evidence_entry) {
            self.verify_evidence_entry
                .clone_from(&self.state.verify.evidence_dir);
        }
        self.case_evidence_entry
            .clone_from(&self.state.verify.evidence_dir);
    }

    /// The Verify case folder as typed, before its field lost the focus.
    fn commit_verify_case_entry(&mut self) {
        let entry = self.verify_case_entry.trim().trim_matches('"').to_string();
        if !entry.is_empty() && entry != self.state.verify.case_dir {
            self.state.verify.set_case_dir(&entry);
        }
    }

    fn commit_verify_evidence_entry(&mut self) -> bool {
        if !self.state.apply_evidence_dir(&self.verify_evidence_entry) {
            return false;
        }
        self.verify_evidence_entry
            .clone_from(&self.state.verify.evidence_dir);
        self.case_evidence_entry
            .clone_from(&self.state.verify.evidence_dir);
        true
    }

    /// Refreshes the Case evidence and TSA CA fields while preserving pending Verify edits.
    fn sync_option_entries(&mut self) {
        self.case_evidence_entry = self.state.verify.evidence_dir.clone();
        self.tsa_ca_entry = self.state.verify.tsa_ca.clone();
    }

    // ---- workers ------------------------------------------------------------------------------------------

    fn start_discovery(&mut self, ctx: &egui::Context) {
        let opts = self.state.discover_options();
        let (tx, rx) = channel();
        self.discover_rx = Some(rx);
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let tools = rv_hub_core::tools::discover(&opts, &OsVerifier);
            let _ = tx.send(tools);
            repaint.request_repaint();
        });
    }

    fn poll_discovery(&mut self, ctx: &egui::Context) {
        if self.state.discovering && self.discover_rx.is_none() {
            self.start_discovery(ctx);
        }
        let Some(rx) = &self.discover_rx else { return };
        match rx.try_recv() {
            Ok(tools) => {
                self.discover_rx = None;
                self.state.apply_discovery(tools);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.discover_rx = None;
                self.state.discovering = false;
                self.state.tools_unknown = true;
                // The result of an install stays readable: this text is added to the notice already shown.
                let earlier = self.state.notice.take();
                self.state.audit(
                    "discovery_failed",
                    serde_json::json!({"reason": "worker stopped unexpectedly"}),
                );
                let log_error = self.state.notice.take();
                let before: Vec<_> = earlier.into_iter().chain(log_error).collect();
                let tone = if before.iter().any(|n| n.tone == Tone::Red) {
                    Tone::Red
                } else {
                    Tone::Amber
                };
                let mut parts: Vec<String> = before.into_iter().map(|n| n.text).collect();
                parts.push(self.state.tr("discovery_interrupted"));
                self.state.notice = Some(crate::state::Notice {
                    tone,
                    text: parts.join(" "),
                });
            }
        }
    }

    /// Starts the install or update of `tool` at `version` on a worker thread: download, SHA256SUMS, Rakvor
    /// signature, then the interactive installer (rv_hub_core::install). Each step is sent back for the session log.
    /// Called only from the install confirmation dialog, after `ui_install_confirmed` was written.
    fn start_install(&mut self, ctx: &egui::Context, tool: String, version: String) {
        if self.closing.is_some() || self.installing.is_some() || self.release_off {
            return;
        }
        if self.state.session.is_none() {
            let text = self.state.tr("launch_needs_session");
            self.state.warn(text);
            return;
        }
        if tool == rv_hub_core::TOOL_NAME && self.state.hub_update_blocked().is_some() {
            return;
        }
        // Already installed at this version or newer (the GUI's counterpart of `rv-hub install`'s check): refused
        // and recorded as install_not_needed (HUB-QA-04).
        let title = self
            .state
            .tools
            .iter()
            .find(|t| t.tool == tool)
            .map(|t| t.title.clone())
            .unwrap_or_else(|| tool.clone());
        if !self.state.check_install_needed(&tool, &title, &version) {
            return;
        }
        let closed = self.state.tr("install_window_closed");
        let (tx, rx) = channel();
        self.install_rx = Some(rx);
        self.installing = Some((tool.clone(), version.clone()));
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            use rv_hub_core::install;
            let send = |m: InstallMsg| {
                let _ = tx.send(m);
                repaint.request_repaint();
            };
            // Each step is recorded by the window before the worker goes on (a step that cannot be recorded stops
            // the install; a closed window answers nothing, which also stops it).
            let mut log = |a: &str, d: serde_json::Value| {
                let (reply, answer) = channel();
                send(InstallMsg::Log(a.to_string(), d, reply));
                answer.recv().unwrap_or_else(|_| Err(closed.clone()))
            };
            let temp = install::temp_root();
            let result = match install::prepare(
                &tool,
                &version,
                rv_hub_core::update::disabled(),
                &temp,
                &install::HttpsFetcher::default(),
                &OsVerifier,
                &mut log,
            ) {
                Err(e) => Err(e),
                Ok(mut p) => match install::start(&mut p, &mut log) {
                    Err(e) => {
                        install::finish(p, &temp, &mut log);
                        Err(e)
                    }
                    Ok(_) if tool == rv_hub_core::TOOL_NAME => {
                        // The download folder stays until a later install (the hub ends first).
                        send(InstallMsg::HubInstallerStarted(Box::new(p)));
                        return;
                    }
                    Ok(child) => Ok(install::wait_and_clean(p, child, &temp, &mut log)),
                },
            };
            send(InstallMsg::Done(result));
        });
    }

    /// Records the install worker's steps in the session log; at the end, a notice and a new tool list.
    fn poll_install(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.install_rx else { return };
        let mut msgs = vec![];
        let interrupted = loop {
            match rx.try_recv() {
                Ok(m) => msgs.push(m),
                Err(e) => break e == std::sync::mpsc::TryRecvError::Disconnected,
            }
        };
        for m in msgs {
            match m {
                InstallMsg::Log(a, d, reply) => {
                    let mut r = self.state.record_step(&a, d);
                    if let Err(e) = &r {
                        let text = e.clone();
                        self.state.warn(text);
                    } else if self.closing.is_some() && a == "install_signature_checked" {
                        // Last step before install::start. Still record the worker's outcome.
                        r = Err("window closing before installer launch".into());
                    }
                    let _ = reply.send(r);
                }
                InstallMsg::HubInstallerStarted(p) => {
                    // Checked again: a verification may have started while the installer was downloaded.
                    let exits = self.closing.is_some() || self.state.hub_update_blocked().is_none();
                    let version = self.installing.clone().unwrap_or_default().1;
                    let _ = self.state.record_step(
                        "install_handed_over",
                        rv_hub_core::install::handed_over(&p, exits),
                    );
                    self.installing = None;
                    self.install_rx = None;
                    if exits {
                        self.state.audit(
                            "hub_closing_for_update",
                            serde_json::json!({"version": version}),
                        );
                        if self.closing.is_none() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    } else {
                        self.state.notice = Some(crate::state::Notice {
                            tone: Tone::Amber,
                            text: self.state.tr("install_hub_close_later"),
                        });
                    }
                    return;
                }
                InstallMsg::Done(r) => {
                    self.install_finished(r);
                    rv_hub_core::releases::start_all();
                    return;
                }
            }
        }
        if interrupted {
            // The worker ended without a result: the installer may or may not have run.
            let (tool, version) = self.installing.take().unwrap_or_default();
            let logged = self.state.record_step(
                "install_interrupted",
                serde_json::json!({"tool": tool, "version": version, "reason": "worker stopped unexpectedly"}),
            );
            self.install_rx = None;
            self.discover_rx = None;
            // Before the notice: a log error in here must not replace it.
            self.state.request_refresh_tools();
            let mut text = self.state.trf(
                "install_interrupted",
                &[("tool", tool.as_str()), ("version", version.as_str())],
            );
            if let Err(e) = logged {
                text = format!("{text} {e}");
            }
            self.state.notice = Some(crate::state::Notice {
                tone: Tone::Red,
                text,
            });
        }
    }

    /// The install ended (the installer's exit code) or stopped (why): the notice says so, and a new tool list is
    /// made. Until it arrives no card offers an install or an update (the cards still show the version from before
    /// the install, HUB-QA-04); a discovery already running started before the installer ended, so its result is
    /// dropped and a new one runs.
    fn install_finished(&mut self, r: Result<Option<i32>, rv_hub_core::install::InstallError>) {
        let (tool, version) = self.installing.take().unwrap_or_default();
        let p = [("tool", tool.as_str()), ("version", version.as_str())];
        self.state.notice = Some(match r {
            Ok(Some(0)) => crate::state::Notice {
                tone: Tone::Green,
                text: self.state.trf("install_done", &p),
            },
            Ok(code) => {
                let code = code.map_or("-".to_string(), |c| c.to_string());
                crate::state::Notice {
                    tone: Tone::Amber,
                    text: self
                        .state
                        .trf("install_exit_code", &[p[0], p[1], ("code", code.as_str())]),
                }
            }
            Err(e) => {
                let reason = self.state.install_error_text(&e);
                crate::state::Notice {
                    tone: Tone::Red,
                    text: self.state.trf(
                        "install_stopped",
                        &[p[0], p[1], ("reason", reason.as_str())],
                    ),
                }
            }
        });
        self.install_rx = None;
        self.discover_rx = None;
        self.state.request_refresh_tools();
    }

    fn start_verify(&mut self, ctx: &egui::Context) {
        self.state.session_error = None;
        self.commit_verify_case_entry();
        // A bad evidence folder blocks the start only when the re-hash uses it: with the re-hash off
        // the field is disabled and the run never reads it (Codex review on #73).
        if !self.commit_entries() && self.state.verify.rehash {
            return;
        }
        let cfg: RunConfig = match self.state.verify_config() {
            Ok(c) => c,
            Err(e) => {
                self.state.notice = Some(crate::state::Notice {
                    tone: Tone::Amber,
                    text: e,
                });
                return;
            }
        };
        self.state.notice = None;
        self.state.verify_started();
        self.cancel.store(false, Ordering::SeqCst);
        self.closing = None;
        self.run_error = false;
        self.final_event = None;
        self.started = Some(Instant::now());
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let cancel = self.cancel.clone();
        let repaint = ctx.clone();
        self.worker = Some(std::thread::spawn(move || {
            let tx2 = tx.clone();
            let r2 = repaint.clone();
            let mut sink = move |e: &Event| {
                let _ = tx2.send(Msg::Event(e.clone()));
                r2.request_repaint();
            };
            let result = rv_hub_core::run(&cfg, &mut sink, &cancel);
            let _ = tx.send(Msg::Done(Box::new(result)));
            repaint.request_repaint();
        }));
    }

    fn handle_close(&mut self, ctx: &egui::Context) {
        if self.rx.is_some() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.cancel.store(true, Ordering::SeqCst);
            if self.closing.is_none() {
                self.state
                    .audit("ui_window_close_requested", serde_json::json!({}));
                self.closing = Some(crate::state::Notice {
                    tone: Tone::Amber,
                    text: self.state.tr("closing"),
                });
            }
        }
        if self.closing.is_none() {
            return;
        }
        // Service the installer even when minimized, before deciding whether to exit.
        self.poll_install(ctx);
        self.drain();
        if self.rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        if let Some(text) = self.state.session_error.take() {
            self.state.notice = Some(crate::state::Notice {
                tone: Tone::Red,
                text,
            });
            self.run_error = true;
        }
        if self.run_error || matches!(self.state.verify.phase, Phase::Failed(_)) {
            self.closing = None;
            self.state.set_tab(Tab::Verify);
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        } else {
            // `closing` stays set: no installer may start before the window is gone.
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn drain(&mut self) {
        let Some(rx) = &self.rx else { return };
        let mut finished = false;
        loop {
            let m = match rx.try_recv() {
                Ok(m) => m,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    if let Some(e) = self.final_event.take() {
                        self.state.verify.apply(&e);
                    }
                    if !finished {
                        let text = self.state.tr("worker_interrupted");
                        self.state.verify.fail(text);
                        self.state.audit(
                            "verify_interrupted",
                            serde_json::json!({"reason": "worker stopped unexpectedly"}),
                        );
                        finished = true;
                    }
                    break;
                }
            };
            if matches!(m, Msg::Done(_))
                && let Some(e) = self.final_event.take()
            {
                self.state.verify.apply(&e);
            }
            match m {
                Msg::Event(e @ Event::RunFinished { .. }) => self.final_event = Some(e),
                Msg::Event(e) => {
                    self.run_error |= matches!(&e, Event::Error { path: None, .. });
                    if let Event::Timestamp { status, reason, .. } = &e
                        && status != "ok"
                    {
                        let text = self.state.trf(
                            "timestamp_warning",
                            &[("reason", reason.as_deref().unwrap_or("-"))],
                        );
                        self.state.verify.warnings.push(text);
                    }
                    self.state.verify.apply(&e)
                }
                Msg::Done(r) => {
                    if let Err(e) = *r {
                        self.state.verify.fail(e.message);
                    }
                    finished = true;
                }
            }
        }
        if finished {
            self.rx = None;
            self.started = None;
            self.state.verify_finished();
        }
    }

    fn launch_tool(&mut self, index: usize, origin: &str) {
        let env = LaunchEnv {
            verifier: &*self.verifier,
            spawner: &*self.spawner,
        };
        self.state.request_launch(index, origin, &env);
    }

    // ---- common chrome ------------------------------------------------------------------------------------

    fn header(&mut self, ui: &mut egui::Ui) {
        self.brand_header(ui);
        self.update_banner(ui);
    }

    /// The start-up release check (rv_hub_core::update): a line with the release page when a newer release is
    /// published, and the **Update RV Hub** button (asked first; then download, checks, installer, and the hub
    /// closes); nothing while it runs, when it is turned off or when it could not be made.
    fn update_banner(&mut self, ui: &mut egui::Ui) {
        use rv_hub_core::update;
        let mut update_to = None;
        match update::gui_check() {
            Some(None) => ui
                .ctx()
                .request_repaint_after(std::time::Duration::from_millis(500)),
            Some(Some(c)) => {
                if let (
                    Some(text),
                    update::Check::Available {
                        url,
                        latest,
                        current,
                    },
                ) = (update::banner(&c, "RV Hub", &self.state.ui_lang), &c)
                {
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(egui::Color32::from_rgb(0xF5, 0xB0, 0x41), text);
                        ui.hyperlink_to(url.as_str(), url.as_str());
                        let blocked = self.state.hub_update_blocked();
                        let hover = self.state.tr(blocked.unwrap_or("install_hub_help"));
                        if !self.release_off
                            && self
                                .help
                                .field_tip(
                                    ui.add_enabled(
                                        self.installing.is_none() && blocked.is_none(),
                                        egui::Button::new(self.state.tr("install_hub")),
                                    )
                                    .on_hover_text(hover.clone())
                                    .on_disabled_hover_text(hover),
                                    "tools",
                                    "update_hub",
                                )
                                .clicked()
                        {
                            update_to = Some((latest.clone(), current.clone()));
                        }
                    });
                }
            }
            None => {}
        }
        if let Some((v, current)) = update_to {
            self.state.request_install(
                rv_hub_core::TOOL_NAME,
                "RV Hub",
                &v,
                Some(&current),
                "banner",
            );
        }
    }

    fn brand_header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(38.0, 38.0), egui::Sense::hover());
            ui.painter().rect(
                rect,
                8.0,
                NIGHT2,
                egui::Stroke::new(2.0, BLUE),
                egui::StrokeKind::Inside,
            );
            ui.painter().text(
                rect.center() - egui::vec2(0.0, 3.0),
                egui::Align2::CENTER_CENTER,
                "RV",
                egui::FontId::proportional(16.0),
                MIST,
            );
            ui.painter().line_segment(
                [
                    rect.center() + egui::vec2(-8.0, 10.0),
                    rect.center() + egui::vec2(8.0, 10.0),
                ],
                egui::Stroke::new(2.0, CYAN),
            );
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("R A K V O R  ·  RV Hub")
                        .strong()
                        .size(16.0),
                );
                let desc = rv_hub_core::i18n::catalog(&self.state.ui_lang).brand()["descriptor"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                ui.label(egui::RichText::new(desc).color(CYAN).size(10.0));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let current = UI_LANGS
                    .iter()
                    .find(|(k, _)| *k == self.state.ui_lang)
                    .map(|(_, v)| *v)
                    .unwrap_or("English");
                let mut chosen = None;
                let r = egui::ComboBox::from_id_salt("ui-lang")
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        for (k, v) in UI_LANGS {
                            if ui.selectable_label(self.state.ui_lang == k, v).clicked() {
                                chosen = Some(k);
                            }
                        }
                    });
                self.help.field_tip(r.response, "tools", "ui_lang");
                if let Some(k) = chosen {
                    self.state.set_ui_lang(k);
                }
                ui.label(self.state.tr("ui_lang"));
                ui.weak(format!("v{}", TOOL_VERSION));
            });
        });
        let (r, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 3.0), egui::Sense::hover());
        let third = r.width() / 3.0;
        for (i, c) in [BLUE, VIOLET, CYAN].iter().enumerate() {
            ui.painter().rect_filled(
                egui::Rect::from_min_size(
                    r.min + egui::vec2(third * i as f32, 0.0),
                    egui::vec2(third, 3.0),
                ),
                0.0,
                *c,
            );
        }
        ui.add_space(4.0);
        let note = self.state.tr("audit_note");
        let mut note_below = false;
        ui.horizontal(|ui| {
            for t in Tab::ALL {
                let on = self.state.tab == t;
                let text = egui::RichText::new(self.state.tr(t.key())).size(15.0);
                let text = if on { text.strong().color(CYAN) } else { text };
                let b = egui::Button::new(text)
                    .fill(if on { NIGHT2 } else { NIGHT })
                    .stroke(egui::Stroke::new(1.0, if on { CYAN } else { EDGE }))
                    .min_size(egui::vec2(110.0, 28.0));
                if ui.add(b).clicked() {
                    self.commit_entries();
                    self.state.set_tab(t);
                }
            }
            // The "How to use" panel of the current tab (help.rs; R-045).
            ui.add_space(12.0);
            self.help.how_to_use(ui, help_screen(self.state.tab));
            // Next to the tabs when it fits, else on its own line below them, so that it never covers the tab
            // buttons at the minimum window size (HUB-QA-13).
            let font = egui::TextStyle::Body.resolve(ui.style());
            let note_w = ui
                .ctx()
                .fonts_mut(|f| f.layout_no_wrap(note.clone(), font, GREY).size().x);
            if note_w + ui.spacing().item_spacing.x <= ui.available_width() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.weak(&note);
                });
            } else {
                note_below = true;
            }
        });
        if note_below {
            ui.add(egui::Label::new(egui::RichText::new(&note).weak()).wrap());
        }
        if let Some(n) = &self.closing {
            ui.colored_label(tone_color(n.tone), &n.text);
        }
        if let Some(n) = self.state.notice.clone() {
            // The text wraps in the width left by the dismiss button, so a long notice never widens the window
            // and the button stays visible (HUB-QA-06); the button is a word, not a symbol the bundled fonts may
            // lack (HUB-QA-01).
            let dismiss = self.state.tr("dismiss");
            ui.horizontal_top(|ui| {
                let font = egui::TextStyle::Button.resolve(ui.style());
                let button_w = ui
                    .ctx()
                    .fonts_mut(|f| f.layout_no_wrap(dismiss.clone(), font, MIST).size().x)
                    + 2.0 * ui.spacing().button_padding.x
                    + ui.spacing().item_spacing.x;
                let text_w = (ui.available_width() - button_w).max(80.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(text_w, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_max_width(text_w);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&n.text).color(tone_color(n.tone)),
                            )
                            .wrap(),
                        );
                    },
                );
                if ui.small_button(dismiss).clicked() {
                    self.state.dismiss_notice();
                }
            });
        }
        ui.separator();
    }

    fn section_title(ui: &mut egui::Ui, text: String) {
        ui.add_space(6.0);
        ui.label(egui::RichText::new(text).color(CYAN).strong().size(15.0));
    }

    fn pill(ui: &mut egui::Ui, text: &str, color: egui::Color32) -> egui::Response {
        egui::Frame::new()
            .fill(color.gamma_multiply(0.18))
            .stroke(egui::Stroke::new(1.0, color))
            .corner_radius(10.0)
            .inner_margin(egui::Margin::symmetric(8, 2))
            .show(ui, |ui| {
                ui.label(egui::RichText::new(text).color(color).size(12.0).strong());
            })
            .response
    }

    fn card_frame() -> egui::Frame {
        egui::Frame::new()
            .fill(NIGHT2)
            .stroke(egui::Stroke::new(1.0, EDGE))
            .corner_radius(8.0)
            .inner_margin(egui::Margin::same(12))
    }

    // ---- Tools tab ----------------------------------------------------------------------------------------

    fn tools_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            Self::section_title(ui, self.state.tr("tools_title"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(!self.state.discovering, |ui| {
                    if self
                        .help
                        .field_tip(ui.button(self.state.tr("refresh")), "tools", "refresh")
                        .clicked()
                    {
                        self.state.request_refresh_tools();
                        rv_hub_core::releases::start_all();
                    }
                });
                let mut on = !self.release_off;
                let r = ui.checkbox(&mut on, self.state.tr("check_releases"));
                if self
                    .help
                    .field_tip(r, "tools", "check_releases")
                    .on_hover_text(self.state.tr("check_releases_help"))
                    .changed()
                    && let Err(e) = self.state.set_release_check(on)
                {
                    self.release_error = Some(e);
                }
                if matches!(rv_hub_core::releases::all_result(), Some(None)) {
                    ui.spinner();
                    ui.weak(self.state.tr("checking_releases"));
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(500));
                }
                if self.state.discovering {
                    ui.spinner();
                    ui.weak(self.state.tr("discovering"));
                }
                if let Some((tool, version)) = &self.installing {
                    ui.spinner();
                    ui.weak(
                        self.state
                            .trf("installing", &[("tool", tool), ("version", version)]),
                    );
                }
            });
        });
        ui.weak(self.state.tr("tools_help"));
        if let Some(e) = &self.release_error {
            ui.colored_label(AMBER, e);
        }
        match &self.state.case {
            Some(c) => ui.label(label_value(
                &self.state.ui_lang,
                &self.state.tr("launch_tip_case"),
                &c.view.dir.display().to_string(),
            )),
            None => ui.weak(self.state.tr("launch_tip_no_case")),
        };
        ui.add_space(6.0);
        let cards = self.state.cards.clone();
        self.release_check = rv_hub_core::releases::all_result();
        self.latest = match &self.release_check {
            Some(Some(Some(l))) => Some(l.clone()),
            _ => None,
        };
        let per_row = if ui.available_width() > 900.0 { 2 } else { 1 };
        let rows = cards.len().div_ceil(per_row);
        self.card_rows.resize(rows, 0.0);
        for (r, row) in cards.chunks(per_row).enumerate() {
            // Every card of a row is as tall as the tallest one was in the last frame (HUB-QA-14).
            let min_h = if per_row > 1 { self.card_rows[r] } else { 0.0 };
            let mut tallest: f32 = 0.0;
            ui.columns(per_row, |cols| {
                for (col, card) in cols.iter_mut().zip(row) {
                    tallest = tallest.max(self.tool_card(col, card, min_h));
                }
            });
            if self.card_rows[r] != tallest {
                self.card_rows[r] = tallest;
                ui.ctx().request_repaint();
            }
            ui.add_space(8.0);
        }
        self.folders_section(ui);
    }

    /// The card's release line: a newer release (with its page) for an installed tool, the latest release for a
    /// tool not installed; nothing before the check finished, when it is off or when it failed.
    fn release_line(&self, ui: &mut egui::Ui, c: &ToolCard) {
        let Some(latest) = &self.latest else {
            return;
        };
        let Some(Ok(l)) = latest.get(&c.tool) else {
            return;
        };
        let page = if c.installed {
            match rv_hub_core::releases::status(&c.tool, c.version.as_deref(), latest) {
                Some(rv_hub_core::update::Check::Available {
                    latest,
                    current,
                    url,
                }) => {
                    ui.colored_label(
                        AMBER,
                        self.state.trf(
                            "update_available_card",
                            &[("latest", latest.as_str()), ("installed", current.as_str())],
                        ),
                    );
                    url
                }
                _ => return,
            }
        } else {
            ui.weak(self.state.trf("latest_release", &[("latest", l.as_str())]));
            rv_hub_core::update::release_page(&c.tool, l)
        };
        ui.hyperlink_to(self.state.tr("release_page"), page);
    }

    /// One tool card, at least `min_h` tall (its content); returns the height its content needs.
    fn tool_card(&mut self, ui: &mut egui::Ui, c: &ToolCard, min_h: f32) -> f32 {
        let tr = |k: &str| self.state.tr(k);
        let mut launch = false;
        let mut install = None;
        let mut retry = false;
        let mut needed: f32 = 0.0;
        let button = install_control(
            c,
            self.release_off,
            &self.release_check,
            self.state.discovering || self.state.tools_unknown,
        );
        let unknown = self.state.tools_unknown && !self.state.discovering;
        let status = tr(if unknown && !c.installed {
            "tools_unknown"
        } else {
            status_key(c, self.state.discovered)
        });
        ui.scope(|ui| {
            if !c.installed {
                ui.multiply_opacity(0.45);
            }
            Self::card_frame().show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.set_min_height(min_h);
                let top = ui.cursor().top();
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&c.title).strong().size(17.0));
                    ui.weak(&c.tool);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if c.installed {
                            let r = Self::pill(
                                ui,
                                &tr(c.badge.label_key()),
                                tone_color(c.badge.tone()),
                            );
                            if let Some(detail) = self.state.signature_detail(&c.signature) {
                                r.on_hover_text(detail);
                            }
                        } else {
                            Self::pill(ui, &status, GREY);
                        }
                    });
                });
                if let Some(k) = c.role_key() {
                    ui.colored_label(CYAN, tr(k));
                }
                if c.installed {
                    let sources: Vec<String> = c.sources.iter().map(|k| tr(k)).collect();
                    let lang = &self.state.ui_lang;
                    ui.label(format!(
                        "{}   ·   {}",
                        label_value(
                            lang,
                            &tr("version"),
                            &c.version.clone().unwrap_or_else(|| tr("version_unknown"))
                        ),
                        label_value(lang, &tr("source"), &sources.join(", "))
                    ));
                    ui.label(
                        egui::RichText::new(label_value(lang, &tr("install_path"), &c.path))
                            .weak()
                            .monospace()
                            .size(11.5),
                    );
                    if c.builtin_describe {
                        ui.weak(tr("builtin_describe"));
                    }
                    self.release_line(ui, c);
                    for w in &c.warnings {
                        ui.colored_label(AMBER, w);
                    }
                } else {
                    ui.label(&status);
                    self.release_line(ui, c);
                    ui.add_space(14.0);
                }
                ui.add_space(4.0);
                let tip = tr(c.launch_tip_key(self.state.case.is_some()));
                let fill = if c.badge == Badge::SignedRakvor {
                    BLUE
                } else {
                    NIGHT
                };
                let b = egui::Button::new(
                    egui::RichText::new(tr("launch"))
                        .strong()
                        .color(egui::Color32::WHITE),
                )
                .fill(fill)
                .min_size(egui::vec2(96.0, 26.0));
                ui.horizontal_wrapped(|ui| {
                    let r = ui.add_enabled(c.can_launch(), b).on_hover_text(tip);
                    if self.help.field_tip(r, "tools", "launch").clicked() {
                        launch = true;
                    }
                    // The install control is drawn at full opacity on a dimmed (not installed) card, so that it
                    // is plainly clickable.
                    ui.scope(|ui| {
                        ui.set_opacity(1.0);
                        match &button {
                            InstallButton::Hidden => {}
                            InstallButton::Discovering if unknown => {
                                ui.weak(tr("tools_unknown"));
                            }
                            InstallButton::Discovering => {
                                ui.spinner();
                                ui.weak(tr("discovering_installed"));
                            }
                            InstallButton::Available(v) => {
                                let install_label = if c.installed {
                                    self.state.trf("install_update", &[("latest", v.as_str())])
                                } else {
                                    tr("install_latest")
                                };
                                let ib =
                                    egui::Button::new(egui::RichText::new(install_label).strong())
                                        .fill(BLUE)
                                        .min_size(egui::vec2(96.0, 26.0));
                                let r = ui
                                    .add_enabled(self.installing.is_none(), ib)
                                    .on_hover_text(tr("install_help"));
                                if self.help.field_tip(r, "tools", "install").clicked() {
                                    install = Some(v.clone());
                                }
                            }
                            InstallButton::Checking => {
                                ui.add_enabled(false, egui::Button::new(tr("install_latest")));
                                ui.spinner();
                                ui.weak(tr("install_checking"));
                                ui.ctx()
                                    .request_repaint_after(std::time::Duration::from_millis(500));
                            }
                            InstallButton::Failed(reason) => {
                                ui.colored_label(
                                    AMBER,
                                    self.state.trf(
                                        "install_check_failed",
                                        &[("reason", reason.as_str())],
                                    ),
                                );
                                let r = ui.button(tr("install_retry"));
                                if self.help.field_tip(r, "tools", "retry").clicked() {
                                    retry = true;
                                }
                            }
                            InstallButton::Off => {
                                ui.weak(tr("install_off"));
                            }
                        }
                    });
                });
                needed = ui.cursor().top() - top;
            });
        });
        if launch && let Some(i) = c.tool_index {
            self.launch_tool(i, "tools");
        }
        if let Some(v) = install {
            let installed = c.version.as_deref().filter(|_| c.installed);
            self.state
                .request_install(&c.tool, &c.title, &v, installed, "tools");
        }
        if retry {
            self.state.audit(
                "ui_release_check_retried",
                serde_json::json!({"tool": c.tool}),
            );
            rv_hub_core::releases::start_all();
        }
        needed
    }

    fn folders_section(&mut self, ui: &mut egui::Ui) {
        Self::section_title(ui, self.state.tr("folders_title"));
        let mut remove = None;
        for (i, f) in self.state.settings.user_folders.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.monospace(f.display().to_string());
                let r = ui.small_button(self.state.tr("remove"));
                if self.help.field_tip(r, "tools", "remove_folder").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            self.state.remove_folder(i);
        }
        ui.horizontal(|ui| {
            ui.label(self.help.field_label("tools", "add_folder"));
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.folder_entry)
                    .hint_text(self.state.tr("add_folder_hint"))
                    .desired_width(320.0),
            );
            let r = self.help.field_tip(r, "tools", "add_folder");
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            #[cfg(windows)]
            if ui.button(self.state.tr("browse")).clicked()
                && let Some(d) = rfd::FileDialog::new().pick_folder()
            {
                self.folder_entry = d.display().to_string();
            }
            if ui.button(self.state.tr("add")).clicked() || enter {
                let text = self.folder_entry.clone();
                if self.state.add_folder(&text) {
                    self.folder_entry.clear();
                }
            }
        });
    }

    // ---- confirmation dialog ------------------------------------------------------------------------------

    fn confirm_dialog(&mut self, ctx: &egui::Context) {
        let Some(p) = self.state.pending.clone() else {
            return;
        };
        let title = self
            .state
            .tools
            .get(p.tool_index)
            .map(|t| t.title.clone())
            .unwrap_or(p.tool.clone());
        let mut go = false;
        let mut cancel = false;
        let resp = egui::Modal::new(egui::Id::unique("confirm-launch")).show(ctx, |ui| {
            ui.set_max_width(520.0);
            ui.label(
                egui::RichText::new(self.state.tr("confirm_title"))
                    .strong()
                    .size(17.0)
                    .color(CYAN),
            );
            ui.add_space(6.0);
            if let Some(s) = &p.untrusted {
                let b = Badge::of(s);
                let status = self.state.tr(b.label_key());
                Self::pill(ui, &status, tone_color(b.tone()));
                ui.label(
                    egui::RichText::new(self.state.trf(
                        "confirm_untrusted",
                        &[("tool", &title), ("status", &status)],
                    ))
                    .strong(),
                );
                if let Some(k) = p.risk_key() {
                    ui.colored_label(tone_color(b.tone()), self.state.tr(k));
                }
                if let Some(exe) = self
                    .state
                    .tools
                    .get(p.tool_index)
                    .and_then(|t| t.gui_exe.as_ref())
                {
                    ui.weak(exe.display().to_string());
                }
            }
            let collection = self
                .state
                .tools
                .get(p.tool_index)
                .is_some_and(|t| !t.describe.role.takes_case());
            match &p.target {
                // Never opened on a case (the core passes no argument): say so instead of --case-dir.
                _ if collection => {
                    ui.label(self.state.trf("confirm_collection", &[("tool", &title)]));
                }
                LaunchTarget::NoCase => {
                    ui.label(self.state.trf("confirm_no_case", &[("tool", &title)]));
                }
                LaunchTarget::Case(d) => {
                    ui.label(format!("--case-dir {}", d.display()));
                }
            }
            ui.weak(self.state.tr("confirm_recorded"));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let label = if p.untrusted.is_some() {
                    self.state.tr("confirm_go_untrusted")
                } else {
                    self.state.tr("confirm_go")
                };
                let fill = if p.untrusted.is_some() {
                    RED.gamma_multiply(0.6)
                } else {
                    BLUE
                };
                let r = ui.add(egui::Button::new(egui::RichText::new(label).strong()).fill(fill));
                if self.help.field_tip(r, "tools", "confirm_launch").clicked() {
                    go = true;
                }
                if ui.button(self.state.tr("cancel")).clicked() {
                    cancel = true;
                }
            });
        });
        if resp.should_close() && !go {
            cancel = true;
        }
        if go {
            let env = LaunchEnv {
                verifier: &*self.verifier,
                spawner: &*self.spawner,
            };
            self.state.confirm_pending(&env);
            self.sync_entries();
        } else if cancel {
            self.state.cancel_pending();
        }
    }

    /// The install confirmation (R-044): what will be installed, from which release page and how. Only
    /// **Install** starts it; **Cancel**, Escape or a click outside closes it. The confirmation is written before
    /// anything is downloaded (not written: nothing starts); the cancel is audited too (a failed write only shows a
    /// notice, since nothing starts either way).
    fn install_dialog(&mut self, ctx: &egui::Context) {
        let Some(p) = self.state.pending_install.clone() else {
            return;
        };
        let blocked = self.install_blocked(&p);
        let mut go = false;
        let mut cancel = false;
        let resp = egui::Modal::new(egui::Id::unique("confirm-install")).show(ctx, |ui| {
            ui.set_max_width(560.0);
            ui.label(
                egui::RichText::new(self.state.tr("install_confirm_title"))
                    .strong()
                    .size(17.0)
                    .color(CYAN),
            );
            ui.add_space(6.0);
            ui.label(self.state.trf(
                "install_confirm_tool",
                &[("title", &p.title), ("tool", &p.tool)],
            ));
            ui.label(
                egui::RichText::new(
                    self.state
                        .trf("install_confirm_version", &[("version", &p.version)]),
                )
                .strong(),
            );
            if let Some(i) = &p.installed {
                ui.label(
                    self.state
                        .trf("install_confirm_installed", &[("installed", i)]),
                );
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(self.state.tr("install_confirm_source"));
                ui.hyperlink_to(p.page.as_str(), p.page.as_str());
            });
            ui.add_space(4.0);
            ui.label(self.state.tr("install_confirm_steps"));
            // What a pass does not prove (signals, not verdicts): the same limits as usage.md 2.7.
            ui.colored_label(GREY, self.state.tr("install_confirm_limits"));
            if p.is_hub() {
                ui.colored_label(AMBER, self.state.tr("install_confirm_hub"));
            }
            if let Some(k) = blocked {
                ui.colored_label(AMBER, self.state.tr(k));
            }
            ui.weak(self.state.tr("install_confirm_recorded"));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let r = ui.add_enabled(
                    blocked.is_none(),
                    egui::Button::new(
                        egui::RichText::new(self.state.tr("install_confirm_go")).strong(),
                    )
                    .fill(BLUE),
                );
                if self.help.field_tip(r, "tools", "install_confirm").clicked() {
                    go = true;
                }
                if ui.button(self.state.tr("cancel")).clicked() {
                    cancel = true;
                }
            });
        });
        if resp.should_close() && !go {
            cancel = true;
        }
        self.finish_install_dialog(ctx, go, cancel);
    }

    /// Why the pending install cannot start now (an i18n key), or None: one install at a time, not with the
    /// release check turned off, and RV Hub not while it cannot close (hub_update_blocked).
    fn install_blocked(&self, p: &crate::state::PendingInstall) -> Option<&'static str> {
        if self.release_off {
            Some("install_off")
        } else if self.installing.is_some() {
            Some("installing_other")
        } else if self.state.discovering && !p.is_hub() {
            // The tool list is being refreshed: whether (and at which version) the tool is installed is not
            // known yet.
            Some("install_wait_discovery")
        } else if self.state.tools_unknown && !p.is_hub() {
            Some("discovery_interrupted")
        } else if p.is_hub() {
            self.state.hub_update_blocked()
        } else {
            None
        }
    }

    /// The dialog's answer: **Install** records the confirmation and starts the install (nothing starts when it
    /// could not be recorded or the install is blocked); **Cancel** records the cancel and starts nothing.
    fn finish_install_dialog(&mut self, ctx: &egui::Context, go: bool, cancel: bool) {
        if go {
            if let Some(p) = &self.state.pending_install
                && self.install_blocked(p).is_some()
            {
                return;
            }
            if let Some((tool, version)) = self.state.confirm_install() {
                self.start_install(ctx, tool, version);
            }
        } else if cancel {
            self.state.cancel_install();
        }
    }

    // ---- Case tab -----------------------------------------------------------------------------------------

    /// A folder dropped on any tab is opened as the case (Verify follows the open case).
    fn take_dropped_case(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if dropped.is_empty() {
            return;
        }
        let Some(d) = dropped.iter().find(|p| p.is_dir()) else {
            self.state.warn(self.state.tr("drop_a_folder"));
            return;
        };
        if self.state.open_case(&d.display().to_string()) && self.state.tab == Tab::Tools {
            self.state.set_tab(Tab::Case);
        }
        self.sync_entries();
    }

    fn case_tab(&mut self, ui: &mut egui::Ui) {
        Self::section_title(ui, self.help.field_label("case", "case_folder"));
        // Wrapped rows: at the minimum window size the buttons go to the next line instead of being cut off
        // (HUB-QA-13).
        ui.horizontal_wrapped(|ui| {
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.case_entry)
                    .hint_text(self.state.tr("case_open_hint"))
                    .desired_width(380.0_f32.min(ui.available_width())),
            );
            let r = self.help.field_tip(r, "case", "case_folder");
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            #[cfg(windows)]
            if ui.button(self.state.tr("browse")).clicked()
                && let Some(d) = rfd::FileDialog::new().pick_folder()
            {
                self.case_entry = d.display().to_string();
                let t = self.case_entry.clone();
                self.state.open_case(&t);
            }
            if ui.button(self.state.tr("case_open")).clicked() || enter {
                let t = self.case_entry.clone();
                self.state.open_case(&t);
                self.sync_entries();
            }
            if self.state.case.is_some() {
                let r = ui.button(self.state.tr("refresh"));
                if self.help.field_tip(r, "case", "refresh_case").clicked() {
                    self.state.refresh_case(true);
                }
                let r = ui.button(self.state.tr("case_close"));
                if self.help.field_tip(r, "case", "close_case").clicked() {
                    self.state.close_case();
                }
            }
            let recent = self.state.settings.recent_cases.clone();
            if !recent.is_empty() {
                let mut chosen = None;
                let r = egui::ComboBox::from_id_salt("recent")
                    .selected_text(self.state.tr("recent"))
                    .show_ui(ui, |ui| {
                        for r in &recent {
                            if ui
                                .selectable_label(false, r.display().to_string())
                                .clicked()
                            {
                                chosen = Some(r.clone());
                            }
                        }
                    });
                self.help.field_tip(r.response, "case", "recent");
                if let Some(r) = chosen {
                    self.state.open_case(&r.display().to_string());
                    self.sync_entries();
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(self.help.field_label("case", "create_case"));
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.create_entry)
                    .hint_text(self.state.tr("create_hint"))
                    .desired_width(300.0_f32.min(ui.available_width())),
            );
            self.help.field_tip(r, "case", "create_case");
            #[cfg(windows)]
            if ui.button(self.state.tr("browse")).clicked()
                && let Some(d) = rfd::FileDialog::new().pick_folder()
            {
                self.create_entry = d.display().to_string();
            }
            if ui.button(self.state.tr("create_case")).clicked() {
                let env = LaunchEnv {
                    verifier: &*self.verifier,
                    spawner: &*self.spawner,
                };
                let t = self.create_entry.clone();
                self.state.request_create_case(&t, &env);
                self.sync_entries();
            }
        })
        .response
        .on_hover_text(self.state.tr("create_case_help"));
        ui.weak(self.state.tr("create_case_help"));
        ui.separator();
        let Some(c) = self.state.case.clone() else {
            ui.label(self.state.tr("no_case_open"));
            return;
        };
        self.case_header(ui, &c);
        let tr = |k: &str| self.state.tr(k);
        Self::section_title(ui, tr("evidence_title"));
        if c.evidence.is_empty() {
            ui.weak(tr("evidence_none"));
            ui.weak(tr("evidence_none_collected"));
        } else {
            egui::Grid::new("evidence")
                .striped(true)
                .num_columns(4)
                .spacing([18.0, 4.0])
                .show(ui, |ui| {
                    for h in ["col_id", "col_file", "col_size", "col_examined"] {
                        ui.label(egui::RichText::new(tr(h)).strong());
                    }
                    ui.end_row();
                    for e in &c.evidence {
                        ui.monospace(&e.id);
                        match &e.superseded_by {
                            Some(s) => ui.label(format!(
                                "{}  ({})",
                                e.file,
                                self.state.trf("superseded", &[("id", s)])
                            )),
                            None => ui.label(&e.file),
                        };
                        ui.label(&e.size);
                        ui.label(&e.examined_by);
                        ui.end_row();
                    }
                });
        }
        Self::section_title(ui, tr("runs_title"));
        if c.runs.is_empty() {
            ui.weak(tr("runs_none"));
        } else {
            egui::Grid::new("runs")
                .striped(true)
                .num_columns(6)
                .spacing([18.0, 4.0])
                .show(ui, |ui| {
                    for h in [
                        "col_tool",
                        "col_run",
                        "col_time",
                        "col_findings",
                        "col_timestamp",
                        "col_status",
                    ] {
                        ui.label(egui::RichText::new(tr(h)).strong());
                    }
                    ui.end_row();
                    for r in &c.runs {
                        ui.label(&r.tool);
                        ui.monospace(&r.run_id);
                        ui.label(&r.time);
                        match &r.findings {
                            Some(s) => {
                                ui.horizontal(|ui| {
                                    ui.colored_label(
                                        if s.high > 0 { RED } else { GREY },
                                        s.high.to_string(),
                                    );
                                    ui.label("/");
                                    ui.colored_label(
                                        if s.medium > 0 { AMBER } else { GREY },
                                        s.medium.to_string(),
                                    );
                                    ui.label("/");
                                    ui.colored_label(GREY, s.low.to_string());
                                    ui.label("/");
                                    ui.colored_label(GREY, s.info.to_string());
                                });
                            }
                            None => {
                                ui.weak("—");
                            }
                        }
                        let ts = match r.timestamp_key {
                            "ts_obtained" => GREEN,
                            "ts_pending" => AMBER,
                            _ => GREY,
                        };
                        ui.colored_label(ts, tr(r.timestamp_key));
                        let st = match r.status_key {
                            "st_completed" => MIST,
                            "st_running" | "st_cancelled" => AMBER,
                            _ => RED,
                        };
                        if self
                            .state
                            .verify
                            .run_has_problem(&c.view.dir, &r.tool, &r.run_id)
                        {
                            ui.colored_label(RED, tr("st_verify_problem"));
                        } else {
                            ui.colored_label(st, tr(r.status_key));
                        }
                        ui.end_row();
                    }
                });
        }
        Self::section_title(ui, tr("totals_title"));
        ui.horizontal(|ui| {
            let cat = rv_hub_core::i18n::catalog(&self.state.ui_lang);
            let s = c.view.severity;
            for (k, n, col) in [
                ("high", s.high, RED),
                ("medium", s.medium, AMBER),
                ("low", s.low, CYAN),
                ("info", s.info, GREY),
            ] {
                Self::pill(
                    ui,
                    &format!("{}  {}", cat.severity(k), n),
                    if n > 0 { col } else { GREY },
                );
            }
        });
        Self::section_title(ui, tr("problems_title"));
        let log_broken = c.view.case_log_intact == Some(false);
        if log_broken {
            ui.colored_label(RED, format!("• {}", tr("case_log_broken")));
        }
        let verified = self.state.verify.problems_in(&c.view.dir);
        if !verified.is_empty() {
            let line = label_value(
                &self.state.ui_lang,
                &tr("st_verify_problem"),
                &verified.join(", "),
            );
            ui.colored_label(RED, format!("• {line}"));
        }
        if c.view.problems.is_empty() {
            if !log_broken && verified.is_empty() {
                ui.weak(tr("no_problems"));
            }
        } else {
            for p in &c.view.problems {
                let edited = c.view.edited.contains(p);
                ui.colored_label(if edited { RED } else { AMBER }, format!("• {p}"));
            }
        }
        self.evidence_dir_row(ui);
        self.suggestions(ui, &c);
    }

    /// Where the evidence copies are now: the suggestions read a file's content there when it is not at its
    /// registered path (`rv-hub case --evidence-dir`); the same value is the Verify tab's re-hash folder.
    fn evidence_dir_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(self.help.field_label("case", "evidence_dir"));
            let hint = self.state.tr("case_evidence_dir_hint");
            // Wide enough for the whole hint when the window allows it (HUB-QA-13).
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.case_evidence_entry)
                    .hint_text(hint)
                    .desired_width(560.0_f32.min(ui.available_width())),
            );
            let r = self.help.field_tip(r, "case", "evidence_dir");
            if !r.has_focus() && !r.lost_focus() {
                self.case_evidence_entry = self.state.verify.evidence_dir.clone();
            }
            if r.lost_focus() {
                self.commit_case_evidence_entry();
            }
            #[cfg(windows)]
            if ui.button(self.state.tr("browse")).clicked()
                && let Some(p) = rfd::FileDialog::new().pick_folder()
            {
                self.case_evidence_entry = p.display().to_string();
                self.commit_case_evidence_entry();
            }
        });
    }

    fn case_header(&self, ui: &mut egui::Ui, c: &CaseModel) {
        let tr = |k: &str| self.state.tr(k);
        Self::card_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if !c.is_case {
                ui.colored_label(AMBER, tr("not_a_case_yet"));
            }
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{}  {}",
                        tr("case_id"),
                        c.view.case_id.clone().unwrap_or_else(|| "—".into())
                    ))
                    .strong()
                    .size(18.0),
                );
                let jur = match c.view.jurisdiction.as_deref() {
                    Some("fr") => tr("jur_fr"),
                    Some("co") => tr("jur_co"),
                    Some(o) => o.to_string(),
                    None => "—".into(),
                };
                Self::pill(ui, &jur, CYAN);
                let (key, col) = (
                    c.case_log_key(),
                    match c.view.case_log_intact {
                        Some(true) => GREEN,
                        Some(false) => RED,
                        None => GREY,
                    },
                );
                Self::pill(ui, &tr(key), col);
            });
            ui.label(
                egui::RichText::new(c.view.dir.display().to_string())
                    .monospace()
                    .weak(),
            );
            let lang = &self.state.ui_lang;
            ui.weak(format!(
                "{}   ·   {}   ·   {}",
                label_value(
                    lang,
                    &tr("created"),
                    &c.view
                        .created_utc
                        .as_deref()
                        .map(crate::state::case::short_utc)
                        .unwrap_or_else(|| "—".into())
                ),
                label_value(
                    lang,
                    &tr("read_at"),
                    &crate::state::case::short_utc(&c.read_utc)
                ),
                tr("read_only_note")
            ));
        });
    }

    fn suggestions(&mut self, ui: &mut egui::Ui, c: &CaseModel) {
        let title = rv_hub_core::i18n::catalog(&self.state.ui_lang).text("suggest", "title");
        Self::section_title(ui, title);
        // A broken case log, or an edited case.json or registry, comes before any other step.
        if c.view.case_log_intact == Some(false) || !c.view.edited.is_empty() {
            let mut go = false;
            Self::card_frame().show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("»").color(RED).strong());
                    ui.label(self.state.tr("suggest_verify_broken"));
                    go = ui.button(self.state.tr("go_to_verify")).clicked();
                });
            });
            ui.add_space(4.0);
            if go {
                self.state.set_tab(Tab::Verify);
            }
        }
        if c.suggestions.is_empty() {
            ui.weak(self.state.tr("no_suggestions"));
            return;
        }
        let mut launch = None;
        for (i, s) in c.suggestions.iter().enumerate() {
            Self::card_frame().show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("»").color(CYAN).strong());
                    ui.label(self.state.suggestion_text(s));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let title = self
                            .state
                            .tools
                            .get(s.tool_index.unwrap_or(usize::MAX))
                            .map(|t| t.title.clone())
                            .unwrap_or(s.tool.clone());
                        if s.tool_index.is_some() {
                            let b = egui::Button::new(
                                egui::RichText::new(
                                    self.state.trf("launch_suggested", &[("tool", &title)]),
                                )
                                .strong()
                                .color(egui::Color32::WHITE),
                            )
                            .fill(BLUE);
                            if self
                                .help
                                .field_tip(ui.add(b), "case", "open_suggested")
                                .clicked()
                            {
                                launch = Some(i);
                            }
                        } else if s.tool != rv_hub_core::TOOL_NAME {
                            ui.weak(
                                self.state
                                    .trf("suggest_not_installed", &[("tool", &s.tool)]),
                            );
                        }
                    });
                });
                if s.action == Action::Timestamp {
                    ui.weak(self.state.tr("suggest_timestamp_hint"));
                    // Nothing may be added to a case that does not verify.
                    let sound = c.view.case_log_intact != Some(false) && c.view.edited.is_empty();
                    let commands = if sound {
                        timestamp_commands(&c.view.dir, s)
                    } else {
                        vec![]
                    };
                    for command in commands {
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(self.state.tr("copy_command")).clicked() {
                                ui.ctx().copy_text(command.clone());
                            }
                            ui.monospace(&command);
                        });
                    }
                }
            });
            ui.add_space(4.0);
        }
        if let Some(i) = launch {
            let env = LaunchEnv {
                verifier: &*self.verifier,
                spawner: &*self.spawner,
            };
            self.state.launch_suggestion(i, &env);
        }
    }

    // ---- Verify tab ---------------------------------------------------------------------------------------

    fn verify_tab(&mut self, ui: &mut egui::Ui) {
        let enabled = !self.state.verify.is_running();
        self.verify_case_section(ui, enabled);
        ui.columns(2, |cols| {
            self.hashing_section(&mut cols[0], enabled);
            self.report_section(&mut cols[0], enabled);
            self.trust_section(&mut cols[1], enabled);
        });
        self.run_section(ui);
        self.results_section(ui);
    }

    fn verify_case_section(&mut self, ui: &mut egui::Ui, enabled: bool) {
        Self::section_title(ui, self.state.tr("evidence"));
        ui.label(self.state.tr("evidence_help"));
        ui.add_enabled_ui(enabled, |ui| {
            ui.horizontal(|ui| {
                ui.label(self.help.field_label("verify", "case_dir"));
                let hint = self.state.tr("case_dir_hint");
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.verify_case_entry)
                        .hint_text(hint)
                        .desired_width(380.0),
                );
                let r = self.help.field_tip(r, "verify", "case_dir");
                // Follows the open case unless the user is typing here.
                if !r.has_focus() && !r.lost_focus() {
                    self.verify_case_entry = self.state.verify.case_dir.clone();
                }
                if r.lost_focus() {
                    let entry = self.verify_case_entry.clone();
                    self.state.verify.set_case_dir(&entry);
                }
                #[cfg(windows)]
                if ui.button(self.state.tr("browse")).clicked()
                    && let Some(d) = rfd::FileDialog::new().pick_folder()
                {
                    self.verify_case_entry = d.display().to_string();
                    let entry = self.verify_case_entry.clone();
                    self.state.verify.set_case_dir(&entry);
                }
            });
            let mut rehash = self.state.verify.rehash;
            let r = ui.checkbox(&mut rehash, self.state.tr("rehash"));
            if self.help.field_tip(r, "verify", "rehash").changed() {
                self.state.verify.set_rehash(rehash);
            }
            ui.add_enabled_ui(self.state.verify.rehash, |ui| {
                ui.horizontal(|ui| {
                    ui.label(self.help.field_label("verify", "evidence_dir"));
                    let hint = self.state.tr("evidence_dir_hint");
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.verify_evidence_entry)
                            .hint_text(hint)
                            .desired_width(300.0),
                    );
                    let r = self.help.field_tip(r, "verify", "evidence_dir");
                    if r.lost_focus() {
                        self.commit_verify_evidence_entry();
                    }
                    #[cfg(windows)]
                    if ui.button(self.state.tr("browse")).clicked()
                        && let Some(p) = rfd::FileDialog::new().pick_folder()
                    {
                        self.verify_evidence_entry = p.display().to_string();
                        self.commit_verify_evidence_entry();
                    }
                });
            });
            let mut x = self.state.verify.crosscheck;
            let r = ui.checkbox(&mut x, self.state.tr("crosscheck"));
            if self.help.field_tip(r, "verify", "crosscheck").changed() {
                self.state.verify.set_crosscheck(x);
            }
            ui.horizontal(|ui| {
                ui.label(self.help.field_label("verify", "tsa_ca"));
                let hint = self.state.tr("tsa_ca_hint");
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.tsa_ca_entry)
                        .hint_text(hint)
                        .desired_width(300.0),
                );
                let r = self.help.field_tip(r, "verify", "tsa_ca");
                if !r.has_focus() && !r.lost_focus() {
                    self.tsa_ca_entry = self.state.verify.tsa_ca.clone();
                }
                if r.lost_focus() {
                    let entry = self.tsa_ca_entry.clone();
                    self.state.verify.set_tsa_ca(&entry);
                    self.sync_option_entries();
                }
                #[cfg(windows)]
                if ui.button(self.state.tr("browse")).clicked()
                    && let Some(p) = rfd::FileDialog::new()
                        .add_filter("CA bundle", &["pem", "crt", "cer", "der"])
                        .pick_file()
                {
                    self.state.verify.set_tsa_ca(&p.display().to_string());
                    self.sync_option_entries();
                }
            });
        });
    }

    fn hashing_section(&mut self, ui: &mut egui::Ui, enabled: bool) {
        Self::section_title(ui, self.help.field_label("verify", "hashes"));
        let help = &self.help;
        let v = &mut self.state.verify;
        let mut err = None;
        ui.add_enabled_ui(enabled, |ui| {
            ui.horizontal_wrapped(|ui| {
                for a in HashAlgo::ALL {
                    let mut on = v.selected.contains(&a);
                    let tip = if v.can_toggle(a) {
                        String::new()
                    } else if on {
                        v.tr("hash_tip_one")
                    } else {
                        v.tr("hash_tip_two")
                    };
                    let r = ui.add_enabled(v.can_toggle(a), egui::Checkbox::new(&mut on, a.name()));
                    let r = help.field_tip(r, "verify", "hashes");
                    let r = if tip.is_empty() {
                        r
                    } else {
                        r.on_disabled_hover_text(tip)
                    };
                    if r.changed()
                        && let Err(e) = v.toggle_algo(a)
                    {
                        err = Some(e);
                    }
                }
            });
        });
        if let Some(e) = err {
            self.state.notice = Some(crate::state::Notice {
                tone: Tone::Amber,
                text: e,
            });
        }
    }

    fn report_section(&mut self, ui: &mut egui::Ui, enabled: bool) {
        Self::section_title(ui, self.state.tr("reports"));
        let help = &self.help;
        let v = &mut self.state.verify;
        let tr = |k: &str| v.tr(k);
        let (l_hint, l_all) = (tr("case_hint"), tr("lang_all"));
        let (l_lang, l_exam, l_case, l_broken) = (
            help.field_label("verify", "report_lang"),
            help.field_label("verify", "examiner"),
            help.field_label("verify", "case_id"),
            help.field_label("verify", "out_dir"),
        );
        ui.add_enabled_ui(enabled, |ui| {
            egui::Grid::new("report-grid")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label(l_lang);
                    let choices = [
                        ("en", "English".to_string()),
                        ("es", "Español".to_string()),
                        ("fr", "Français".to_string()),
                        ("all", l_all),
                    ];
                    let current = choices
                        .iter()
                        .find(|(k, _)| *k == v.lang)
                        .map(|(_, t)| t.clone())
                        .unwrap_or_default();
                    let mut chosen = None;
                    let r = egui::ComboBox::from_id_salt("lang")
                        .selected_text(current)
                        .show_ui(ui, |ui| {
                            for (k, t) in &choices {
                                if ui.selectable_label(v.lang == *k, t).clicked() {
                                    chosen = Some(*k);
                                }
                            }
                        });
                    help.field_tip(r.response, "verify", "report_lang");
                    if let Some(k) = chosen {
                        v.set_lang(k);
                    }
                    ui.end_row();
                    ui.label(l_broken);
                    let r = ui.add(egui::TextEdit::singleline(&mut v.out_dir).desired_width(220.0));
                    help.field_tip(r, "verify", "out_dir");
                    ui.end_row();
                    ui.label(l_exam);
                    let r = ui.add(egui::TextEdit::singleline(&mut v.actor).desired_width(220.0));
                    help.field_tip(r, "verify", "examiner");
                    ui.end_row();
                    ui.label(l_case);
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut v.case_id)
                            .hint_text(l_hint)
                            .desired_width(220.0),
                    );
                    help.field_tip(r, "verify", "case_id");
                    ui.end_row();
                });
        });
    }

    fn trust_section(&mut self, ui: &mut egui::Ui, enabled: bool) {
        Self::section_title(ui, self.state.tr("trust"));
        let help = &self.help;
        let v = &mut self.state.verify;
        let tr = |k: &str| v.tr(k);
        let (l_co, l_fr, l_tsa, l_browse) = (tr("jur_co"), tr("jur_fr"), tr("tsa"), tr("browse"));
        let l_tsa_request = tr("tsa_request");
        let (l_jur, l_cert, l_pass) = (
            help.field_label("verify", "jurisdiction"),
            help.field_label("verify", "sign_cert"),
            help.field_label("verify", "sign_pass"),
        );
        ui.add_enabled_ui(enabled, |ui| {
            egui::Grid::new("trust-grid")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label(l_jur);
                    let current = if v.jurisdiction == "fr" {
                        l_fr.clone()
                    } else {
                        l_co.clone()
                    };
                    let mut chosen = None;
                    let r = egui::ComboBox::from_id_salt("jur")
                        .selected_text(current)
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(v.jurisdiction == "co", &l_co).clicked() {
                                chosen = Some("co");
                            }
                            if ui.selectable_label(v.jurisdiction == "fr", &l_fr).clicked() {
                                chosen = Some("fr");
                            }
                        });
                    help.field_tip(r.response, "verify", "jurisdiction");
                    if let Some(j) = chosen {
                        v.set_jurisdiction(j);
                    }
                    ui.end_row();
                    let mut on = v.timestamp;
                    let mut url = v.tsa_url.clone();
                    ui.label(l_tsa);
                    let c = help.field_tip(ui.checkbox(&mut on, l_tsa_request), "verify", "tsa");
                    ui.end_row();
                    ui.label("");
                    ui.horizontal(|ui| {
                        let t = ui.add_enabled(
                            on,
                            egui::TextEdit::singleline(&mut url).desired_width(220.0),
                        );
                        let t = help.field_tip(t, "verify", "tsa");
                        if c.changed() || t.lost_focus() {
                            v.set_timestamp(on, &url);
                        } else {
                            v.tsa_url = url;
                        }
                    });
                    ui.end_row();
                    ui.label(l_cert);
                    ui.horizontal(|ui| {
                        // Typed into a buffer (spaces kept); applied, trimmed and audited once when the field
                        // loses the focus or Enter is pressed (HUB-QA-07).
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut self.sign_cert_entry)
                                .desired_width(220.0),
                        );
                        let r = help.field_tip(r, "verify", "sign_cert");
                        if r.lost_focus() {
                            v.set_sign_cert(&self.sign_cert_entry);
                            self.sign_cert_entry = v.sign_cert.clone();
                        } else if !r.has_focus() {
                            self.sign_cert_entry = v.sign_cert.clone();
                        }
                        #[cfg(windows)]
                        if ui.button(&l_browse).clicked()
                            && let Some(f) = rfd::FileDialog::new()
                                .add_filter("PKCS#12", &["p12", "pfx"])
                                .pick_file()
                        {
                            v.set_sign_cert(&f.display().to_string());
                            self.sign_cert_entry = v.sign_cert.clone();
                        }
                        let _ = &l_browse;
                    });
                    ui.end_row();
                    ui.label(l_pass);
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut v.sign_password)
                            .password(true)
                            .desired_width(220.0),
                    );
                    help.field_tip(r, "verify", "sign_pass");
                    ui.end_row();
                });
        });
    }

    fn run_section(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if self.state.verify.is_running() {
                let r = ui.button(self.state.tr("cancel"));
                if self.help.field_tip(r, "verify", "cancel").clicked() {
                    self.cancel.store(true, Ordering::SeqCst);
                    self.state.cancel_verify_clicked();
                    self.state.notice = Some(crate::state::Notice {
                        tone: Tone::Amber,
                        text: self.state.tr("cancelling"),
                    });
                }
            } else {
                let start = egui::Button::new(
                    egui::RichText::new(self.state.tr("start"))
                        .strong()
                        .color(egui::Color32::WHITE),
                )
                .fill(BLUE)
                .min_size(egui::vec2(160.0, 28.0));
                // A folder still being typed enables Start too: a disabled button would lose the first click.
                let typed = !self.verify_case_entry.trim().is_empty();
                let r = ui.add_enabled(self.state.verify.can_start() || typed, start);
                if self.help.field_tip(r, "verify", "start").clicked() {
                    let ctx = ui.ctx().clone();
                    self.start_verify(&ctx);
                }
            }
            if self.verify_case_entry.trim().is_empty() {
                ui.weak(self.state.tr("need_case_folder"));
            } else if self.state.verify.outcome.is_none() {
                // After a run, the result names the folder it was really written to.
                ui.weak(self.state.verify.out_dir_display());
            }
        });
        ui.add_space(6.0);
        let v = &self.state.verify;
        let help = &self.help;
        ui.add(
            egui::ProgressBar::new(v.fraction())
                .text(v.progress_text())
                .fill(BLUE)
                .animate(v.is_running()),
        );
        let live = self.started.map(|s| s.elapsed().as_millis() as u64);
        ui.label(v.timing_text(live));
        if !v.current_item.is_empty() {
            ui.weak(label_value(&v.ui_lang, &v.tr("now"), &v.current_item));
        }
        let mut open_report = false;
        let mut open_run = false;
        match &v.phase {
            Phase::Failed(e) => {
                ui.colored_label(RED, label_value(&v.ui_lang, &v.tr("failed"), e));
            }
            Phase::Finished | Phase::Cancelled => {
                if let Some(o) = v.outcome.clone() {
                    let title = if v.phase == Phase::Cancelled {
                        v.tr("cancelled")
                    } else {
                        v.tr("done")
                    };
                    ui.label(egui::RichText::new(title).strong());
                    if let Some((verdict, text)) = v.verdict_text() {
                        let color = match verdict {
                            Verdict::Ok => GREEN,
                            Verdict::Incomplete | Verdict::Limited | Verdict::Attention => AMBER,
                            Verdict::Problem => RED,
                        };
                        ui.label(egui::RichText::new(text).color(color).strong().size(16.0));
                    }
                    for line in v.not_checked() {
                        ui.colored_label(AMBER, line);
                    }
                    ui.label(format!(
                        "{} {} · {} {} · {}",
                        o.items,
                        v.tr("files"),
                        o.errors,
                        v.tr("items_not_processed"),
                        label_value(&v.ui_lang, &v.tr("findings"), &v.severity_text(&o))
                    ));
                    let ts = v.tr(match v.run_timestamp.as_str() {
                        "ok" => "ts_obtained",
                        "off" => "ts_off",
                        _ => "ts_pending",
                    });
                    ui.label(label_value(&v.ui_lang, &v.tr("tsa"), &ts));
                    if let Some((folder, in_case)) = v.run_folder() {
                        if !in_case {
                            ui.colored_label(AMBER, v.tr("run_outside_case"));
                        }
                        ui.label(label_value(
                            &v.ui_lang,
                            &v.tr("run_folder"),
                            &folder.display().to_string(),
                        ));
                    }
                    if !v.codes.is_empty() {
                        ui.label(label_value(&v.ui_lang, &v.tr("codes"), &v.codes.join(", ")));
                    }
                    ui.horizontal(|ui| {
                        let r = ui.button(v.tr("open_report"));
                        open_report = help.field_tip(r, "verify", "open_report").clicked();
                        let r = ui.button(v.tr("open_run_folder"));
                        open_run = help.field_tip(r, "verify", "open_run_folder").clicked();
                    });
                }
            }
            _ => {}
        }
        if !v.warnings.is_empty() {
            egui::CollapsingHeader::new(format!("{} ({})", v.tr("warnings"), v.warnings.len()))
                .default_open(true)
                .show(ui, |ui| {
                    for w in &v.warnings {
                        ui.label(w);
                    }
                });
        }
        if open_report && let Some(p) = self.state.report_to_open() {
            open_path(&p);
        }
        if open_run && let Some(p) = self.state.run_folder_to_open() {
            open_path(&p);
        }
    }

    fn results_section(&mut self, ui: &mut egui::Ui) {
        let tr = |k: &str| self.state.tr(k);
        Self::section_title(ui, tr("results_title"));
        let items = &self.state.verify.items;
        if items.is_empty() {
            ui.weak(tr("results_none"));
            return;
        }
        egui::Grid::new("results")
            .striped(true)
            .num_columns(5)
            .spacing([18.0, 4.0])
            .show(ui, |ui| {
                for h in ["#", "col_kind", "col_item", "col_verdict", "findings"] {
                    let t = if h == "#" { "#".to_string() } else { tr(h) };
                    ui.label(egui::RichText::new(t).strong());
                }
                ui.end_row();
                for i in items {
                    ui.weak(i.index.to_string());
                    ui.label(tr(match i.kind {
                        ItemKind::CaseLog => "kind_case_log",
                        ItemKind::Run => "kind_run",
                        ItemKind::Evidence => "kind_evidence",
                    }));
                    ui.label(&i.label);
                    let (k, c) = match i.status.as_str() {
                        "ok" => ("verdict_ok", GREEN),
                        "attention" => ("verdict_attention", AMBER),
                        "problem" => ("verdict_problem", RED),
                        _ => ("verdict_running", GREY),
                    };
                    ui.colored_label(c, tr(k));
                    ui.vertical(|ui| {
                        let cat = rv_hub_core::i18n::catalog(&self.state.ui_lang);
                        for code in &i.findings {
                            let (title, _, _) = cat.finding(code, &Default::default());
                            ui.label(title).on_hover_text(code);
                        }
                    });
                    ui.end_row();
                }
            });
    }

    /// Draws one frame into the root `ui` (what eframe calls every frame).
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if !self.themed {
            apply_theme(&ctx);
            self.themed = true;
        }
        self.release_off = rv_hub_core::update::disabled();
        self.help.set_lang(&self.state.ui_lang);
        self.poll_discovery(&ctx);
        if self.closing.is_none() {
            self.poll_install(&ctx);
            self.drain();
        }
        self.take_dropped_case(&ctx);
        self.state.sync_verify_audit();
        // The case view is re-read when the window regains the focus (a tool may have added a run).
        let focused = ctx.input(|i| i.focused);
        if focused && !self.focused {
            self.state.refresh_case(false);
        }
        self.focused = focused;
        if self.rx.is_some() || self.install_rx.is_some() || self.state.discovering {
            // Keep the elapsed timer moving even when no event arrives (large files).
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        egui::CentralPanel::default().show(ui, |ui| {
            self.header(ui);
            egui::ScrollArea::vertical()
                // Each tab keeps its own scroll position.
                .id_salt(help_screen(self.state.tab))
                .auto_shrink([false, false])
                .show(ui, |ui| match self.state.tab {
                    Tab::Tools => self.tools_tab(ui),
                    Tab::Case => self.case_tab(ui),
                    Tab::Verify => self.verify_tab(ui),
                });
        });
        self.confirm_dialog(&ctx);
        self.install_dialog(&ctx);
        self.help.show(&ctx);
        for (action, details) in self.help.take_events() {
            self.state.audit(&action, details);
        }
    }

    /// The help panel (tests and the screenshot example).
    pub fn help(&self) -> &Help {
        &self.help
    }

    pub fn help_mut(&mut self) -> &mut Help {
        &mut self.help
    }
}

/// The help screen of a tab (`help.<screen>` in i18n, help_fields::SCREENS).
pub fn help_screen(t: Tab) -> &'static str {
    match t {
        Tab::Tools => "tools",
        Tab::Case => "case",
        Tab::Verify => "verify",
    }
}

impl Default for HubApp {
    fn default() -> Self {
        Self::new()
    }
}

/// `<tool> timestamp "<run>/logs"` for each run of a pending-timestamp suggestion.
///
/// The tool and the run folder come from the case log, which someone else may have written, and the command is
/// meant to be pasted into a shell. A command is given only for a Rakvor tool, a run folder of the usual shape and
/// a path that no shell reads as anything but text; otherwise only the hint is shown.
fn timestamp_commands(case_dir: &Path, s: &crate::state::case::SuggestionLine) -> Vec<String> {
    s.run_dirs
        .iter()
        .filter_map(|r| {
            let tool = rv_hub_core::tools::KNOWN_TOOLS
                .iter()
                .copied()
                .chain([rv_hub_core::TOOL_NAME])
                .find(|t| *t == s.tool)?;
            let run_id = r
                .strip_prefix("runs/")?
                .strip_prefix(tool)?
                .strip_prefix('/')?;
            if run_id.is_empty()
                || !run_id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-')
            {
                return None;
            }
            let logs = case_dir.join("runs").join(tool).join(run_id).join("logs");
            let logs = logs.to_str().filter(|p| plain_in_quotes(p))?;
            Some(format!("{tool} timestamp \"{logs}\""))
        })
        .collect()
}

/// `text` between double quotes is only text in cmd, PowerShell (which also ends a string at a typographic quote)
/// and Unix shells.
fn plain_in_quotes(text: &str) -> bool {
    !text.chars().any(|c| {
        c.is_control() || matches!(c, '"' | '\u{201C}'..='\u{201E}' | '`' | '$' | '%' | '!')
    })
}

fn open_path(p: &Path) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(p).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(p).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(p).spawn();
}

impl eframe::App for HubApp {
    // Also called while minimized, when the window is not drawn.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_close(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }

    fn on_exit(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
        // Verification uses an unbounded channel. An installer may be waiting for a reply from this window.
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        self.drain();
        if let Some((tool, version)) = self.installing.take() {
            let _ = self.state.record_step(
                "install_left_running",
                serde_json::json!({"tool": tool, "version": version, "exit_code_recorded": false,
                    "download_dir_cleanup": "deleted by a later install once older than 24 h"}),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rv_hub_core::signature::{SignatureStatus, StaticVerifier};

    #[test]
    fn a_worker_that_vanishes_is_reported_by_every_poll() {
        let d = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut a = app(d.path());

        a.state.verify.start();
        a.started = Some(Instant::now());
        let (tx, rx) = channel();
        a.rx = Some(rx);
        a.drain();
        assert!(a.state.verify.is_running());
        drop(tx);
        a.drain();
        let expected = a.state.tr("worker_interrupted");
        assert!(matches!(&a.state.verify.phase, Phase::Failed(m) if *m == expected));
        assert!(a.rx.is_none() && a.started.is_none());

        let (tx, rx) = channel::<Vec<ToolInfo>>();
        a.state.discovering = true;
        a.discover_rx = Some(rx);
        drop(tx);
        a.poll_discovery(&ctx);
        assert!(!a.state.discovering && a.discover_rx.is_none());
        let expected = a.state.tr("discovery_interrupted");
        assert!(a.state.notice.as_ref().unwrap().text.ends_with(&expected));

        let (tx, rx) = channel();
        a.installing = Some(("rv-hashinv".into(), "9.9.9".into()));
        a.install_rx = Some(rx);
        a.discover_rx = Some(channel().1);
        a.poll_install(&ctx);
        assert!(a.install_rx.is_some());
        drop(tx);
        a.poll_install(&ctx);
        assert!(a.install_rx.is_none() && a.installing.is_none());
        // The tool list is read again, not taken from a search that started before the install ended.
        assert!(a.state.discovering && a.discover_rx.is_none());
        let expected = a.state.trf(
            "install_interrupted",
            &[("tool", "rv-hashinv"), ("version", "9.9.9")],
        );
        let n = a.state.notice.as_ref().unwrap();
        assert!(n.tone == Tone::Red && n.text == expected && n.text.contains("9.9.9"));

        // A search that then dies as well does not hide what happened to the install.
        let (tx, rx) = channel::<Vec<ToolInfo>>();
        a.discover_rx = Some(rx);
        drop(tx);
        a.poll_discovery(&ctx);
        let n = a.state.notice.as_ref().unwrap();
        assert!(n.tone == Tone::Red && n.text.starts_with(&expected));
        // What is installed is unknown now: no install is offered until a search succeeds.
        assert!(a.state.tools_unknown);
        a.state.apply_discovery(vec![]);
        assert!(!a.state.tools_unknown);

        let log = a.state.audited_actions();
        for action in [
            "verify_interrupted",
            "discovery_failed",
            "install_interrupted",
        ] {
            assert!(log.contains(&action), "{action}: {log:?}");
        }
        assert!(!log.contains(&"install_failed"));
    }

    #[test]
    fn a_verification_is_never_shown_under_another_case() {
        let d = tempfile::tempdir().unwrap();
        let (one, two) = (d.path().join("one"), d.path().join("two"));
        std::fs::create_dir_all(&one).unwrap();
        std::fs::create_dir_all(&two).unwrap();
        let mut a = app(d.path());
        assert!(a.state.open_case(&one.display().to_string()));
        a.state.verify.start();
        let (tx, rx) = channel();
        a.rx = Some(rx);
        tx.send(Msg::Event(Event::RunFinished {
            items: 4,
            bytes: 400,
            errors: 0,
            elapsed_ms: 8000,
            high: 0,
            medium: 0,
            low: 0,
            info: 0,
            report_dir: "out/reports/R".into(),
            log_dir: "out/logs/R".into(),
            cancelled: false,
        }))
        .unwrap();
        a.drain();
        // The result is not in yet: still running, and neither the case nor RV Hub itself may change.
        assert!(a.state.verify.is_running() && !a.state.verify.can_start());
        assert_eq!(a.state.hub_update_blocked(), Some("install_hub_busy"));
        assert!(!a.state.open_case(&two.display().to_string()));
        assert_eq!(a.state.verify.case_dir, one.display().to_string());
        let expected = a.state.tr("case_change_running");
        assert_eq!(a.state.notice.as_ref().unwrap().text, expected);

        tx.send(Msg::Done(Box::new(Ok(RunSummary::default()))))
            .unwrap();
        a.drain();
        assert!(!a.state.verify.is_running() && a.state.verify.outcome.is_some());
        a.state.verify.warnings.push("from case one".into());
        assert!(a.state.open_case(&two.display().to_string()));
        assert!(a.state.verify.outcome.is_none() && a.state.verify.warnings.is_empty());
        assert!(matches!(a.state.verify.phase, Phase::Idle));
    }

    #[test]
    fn an_interrupted_install_that_cannot_be_logged_says_so() {
        let d = tempfile::tempdir().unwrap();
        let mut a = app(d.path());
        a.state.session = None;
        let (tx, rx) = channel();
        a.installing = Some(("rv-hashinv".into(), "9.9.9".into()));
        a.install_rx = Some(rx);
        drop(tx);
        a.poll_install(&egui::Context::default());
        let n = a.state.notice.as_ref().unwrap();
        assert!(n.tone == Tone::Red && n.text.ends_with("no hub session log"));
    }

    #[test]
    fn closing_refuses_only_the_step_before_installer_launch() {
        let d = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let (mut a, _run) = running(d.path());
        let (tx, rx) = channel();
        a.install_rx = Some(rx);
        let step = |a: &mut HubApp, action: &str| {
            let (reply, answer) = channel();
            tx.send(InstallMsg::Log(action.into(), serde_json::json!({}), reply))
                .unwrap();
            a.poll_install(&ctx);
            assert_eq!(a.state.audited_actions().last(), Some(&action));
            answer.try_recv().unwrap()
        };
        assert!(step(&mut a, "install_signature_checked").is_ok());
        assert_eq!(pass(&mut a, &ctx, true, true), (true, false));
        assert!(step(&mut a, "install_signature_checked").is_err());
        assert!(step(&mut a, "install_failed").is_ok());
        assert!(step(&mut a, "install_launched").is_ok());
    }

    #[test]
    fn results_sent_before_the_worker_ends_are_kept() {
        let d = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut a = app(d.path());

        let (tx, rx) = channel::<Vec<ToolInfo>>();
        a.state.discovering = true;
        a.discover_rx = Some(rx);
        tx.send(vec![]).unwrap();
        drop(tx);
        a.poll_discovery(&ctx);
        a.poll_discovery(&ctx);
        assert!(!a.state.discovering);

        a.state.verify_started();
        let (_run, run_rx) = channel();
        a.rx = Some(run_rx);
        assert_eq!(pass(&mut a, &ctx, true, true), (true, false));

        // RV Hub's own update: its worker ends on purpose once the installer is running.
        let (tx, rx) = channel();
        a.installing = Some((rv_hub_core::TOOL_NAME.into(), "9.9.9".into()));
        a.install_rx = Some(rx);
        tx.send(InstallMsg::HubInstallerStarted(Box::new(
            rv_hub_core::install::Prepared {
                tool: rv_hub_core::TOOL_NAME.into(),
                version: "9.9.9".into(),
                dir: d.path().into(),
                installer: d.path().join("setup.exe"),
                sha256: String::new(),
                bytes: 0,
                lock: None,
            },
        )))
        .unwrap();
        drop(tx);
        assert_eq!(pass(&mut a, &ctx, false, true), (false, false));
        a.poll_install(&ctx);
        assert!(a.install_rx.is_none() && a.installing.is_none());
        assert!(a.state.notice.is_none());
        let (_, details) = a
            .state
            .audit_trail
            .iter()
            .find(|(action, _)| action == "install_handed_over")
            .unwrap();
        assert_eq!(details["hub_exits"], true);

        let log = a.state.audited_actions();
        assert!(log.contains(&"hub_closing_for_update"));
        assert!(
            !log.iter()
                .any(|x| x.ends_with("_interrupted") || *x == "discovery_failed")
        );
    }

    fn app(root: &Path) -> HubApp {
        let mut state = HubState::new(vec![root.join("hub-data")], "Examiner Test");
        state.apply_discovery(vec![]);
        HubApp::from_parts(
            state,
            Box::new(StaticVerifier::always(SignatureStatus::Unsigned)),
            Box::new(DetachedSpawner),
        )
    }

    const CLOSE_CHILD: &str = "RV_HUB_TEST_CLOSE_CHILD";

    fn sample_app(root: &Path) -> HubApp {
        let case = crate::state::tests::sample_case(root);
        let mut a = app(root);
        a.state.set_tab(Tab::Verify);
        a.state.verify.set_case_dir(&case.display().to_string());
        a.state.verify.set_crosscheck(false);
        a.state.verify.set_timestamp(false, "");
        a.sync_entries();
        a
    }

    // Hold the real run before its first item, even on a machine that checks the sample in a moment.
    fn verification_at_first_item(root: &Path, wait: Option<Receiver<()>>) -> HubApp {
        let mut a = sample_app(root);
        let cfg = a.state.verify_config().unwrap();
        a.state.verify_started();
        let (tx, rx) = channel();
        a.rx = Some(rx);
        let cancel = a.cancel.clone();
        let (started, ready) = channel();
        a.worker = Some(std::thread::spawn(move || {
            let mut sink = |e: &Event| {
                tx.send(Msg::Event(e.clone())).unwrap();
                if matches!(e, Event::RunStarted { .. }) {
                    started.send(()).unwrap();
                    if let Some(wait) = &wait {
                        wait.recv_timeout(Duration::from_secs(120)).unwrap();
                    }
                    while !cancel.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_millis(1));
                    }
                }
            };
            let result = rv_hub_core::run(&cfg, &mut sink, &cancel);
            tx.send(Msg::Done(Box::new(result))).unwrap();
        }));
        ready.recv_timeout(Duration::from_secs(120)).unwrap();
        a
    }

    fn audit_after_close(test: &str) -> Vec<String> {
        let d = tempfile::tempdir().unwrap();
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &format!("app::tests::{test}"), "--nocapture"])
            .env(CLOSE_CHILD, d.path())
            .env("NO_PROXY", "127.0.0.1")
            .env_remove("HTTP_PROXY")
            .env_remove("ALL_PROXY")
            .env_remove("http_proxy")
            .env_remove("all_proxy")
            .env_remove("HTTPS_PROXY")
            .env_remove("https_proxy")
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        let run = std::fs::read_dir(d.path().join("case/runs/rv-hub"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        let audit = run.path().join("logs/audit.jsonl");
        rv_hub_core::audit::verify(&audit).unwrap();
        std::fs::read_to_string(audit)
            .unwrap()
            .lines()
            .map(|line| {
                let entry: serde_json::Value = serde_json::from_str(line).unwrap();
                entry["action"].as_str().unwrap().to_string()
            })
            .collect()
    }

    fn close_child(timestamp: bool) {
        let Some(root) = std::env::var_os(CLOSE_CHILD) else {
            return;
        };
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(120));
            std::process::exit(2);
        });
        let root = Path::new(&root);
        let mut a = if timestamp {
            let tsa = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let mut a = sample_app(root);
            let url = format!("http://{}", tsa.local_addr().unwrap());
            a.state.verify.set_timestamp(true, &url);
            a.start_verify(&egui::Context::default());
            assert!(a.state.verify.is_running());
            let (request, _) = tsa.accept().unwrap();
            let cancel = a.cancel.clone();
            std::thread::spawn(move || {
                while !cancel.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(1));
                }
                drop(request);
            });
            a
        } else {
            verification_at_first_item(root, None)
        };
        eframe::App::on_exit(&mut a);
        assert!(a.rx.is_none() && a.state.verify.outcome.is_some());
        std::process::exit(0)
    }

    #[test]
    fn closing_during_verification_ends_the_audit_log() {
        close_child(false);
        let log = audit_after_close("closing_during_verification_ends_the_audit_log");
        assert!(log.iter().any(|a| a == "run_cancelled"), "{log:?}");
        assert_eq!(log.last().unwrap(), "run_finished", "{log:?}");
    }

    #[test]
    fn closing_during_the_timestamp_request_ends_the_audit_log() {
        close_child(true);
        let log = audit_after_close("closing_during_the_timestamp_request_ends_the_audit_log");
        assert!(log.iter().any(|a| a == "timestamp_pending"), "{log:?}");
        assert_eq!(log.last().unwrap(), "run_finished", "{log:?}");
    }

    #[test]
    fn partial_verification_results_do_not_hold_the_window() {
        let d = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let (finish, wait) = channel();
        let mut a = verification_at_first_item(d.path(), Some(wait));
        assert_eq!(pass(&mut a, &ctx, true, true), (true, false));
        finish.send(()).unwrap();
        a.worker.take().unwrap().join().unwrap();
        assert_eq!(pass(&mut a, &ctx, false, true), (false, true));
        assert_eq!(a.state.verify.phase, Phase::Cancelled);
        assert!(a.state.verify.outcome.is_some());
    }

    fn commands(
        a: &mut HubApp,
        ctx: &egui::Context,
        close: bool,
        minimized: bool,
    ) -> Vec<egui::ViewportCommand> {
        let mut frame = eframe::Frame::_new_kittest();
        let mut raw = egui::RawInput::default();
        if close {
            let root = raw.viewports.entry(egui::ViewportId::ROOT).or_default();
            root.events.push(egui::ViewportEvent::Close);
        }
        if minimized {
            let mut out = ctx.run_logic(&raw, |ctx| eframe::App::logic(a, ctx, &mut frame));
            out.viewport_commands.remove(&egui::ViewportId::ROOT)
        } else {
            let mut out = ctx.run_ui(raw, |ui| {
                eframe::App::logic(a, ui.ctx(), &mut frame);
                eframe::App::ui(a, ui, &mut frame);
            });
            out.textures_delta.clear();
            out.viewport_output
                .remove(&egui::ViewportId::ROOT)
                .map(|v| v.commands)
        }
        .unwrap_or_default()
    }

    fn pass(a: &mut HubApp, ctx: &egui::Context, close: bool, minimized: bool) -> (bool, bool) {
        let asked = commands(a, ctx, close, minimized);
        (
            asked.contains(&egui::ViewportCommand::CancelClose),
            asked.contains(&egui::ViewportCommand::Close),
        )
    }

    fn running(root: &Path) -> (HubApp, std::sync::mpsc::Sender<Msg>) {
        let mut a = app(root);
        a.state.set_tab(Tab::Verify);
        a.state.verify_started();
        let (tx, rx) = channel();
        a.rx = Some(rx);
        (a, tx)
    }

    fn send_finished(tx: &std::sync::mpsc::Sender<Msg>) {
        tx.send(Msg::Event(Event::RunFinished {
            items: 0,
            bytes: 0,
            errors: 0,
            elapsed_ms: 1,
            high: 0,
            medium: 0,
            low: 0,
            info: 0,
            report_dir: "out/reports/R".into(),
            log_dir: "out/logs/R".into(),
            cancelled: false,
        }))
        .unwrap();
    }

    #[test]
    fn starting_verification_resets_error_and_cancel() {
        let d = tempfile::tempdir().unwrap();
        let mut a = sample_app(d.path());
        a.run_error = true;
        a.cancel.store(true, Ordering::SeqCst);
        a.start_verify(&egui::Context::default());
        assert!(!a.run_error);
        assert!(!a.cancel.load(Ordering::SeqCst));
        eframe::App::on_exit(&mut a);
    }

    #[test]
    fn session_log_error_holds_the_window_once() {
        let d = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let (mut a, tx) = running(d.path());
        a.state.session = None;
        let error = a
            .state
            .record_step("install_launched", serde_json::json!({}))
            .unwrap_err();
        assert_eq!(pass(&mut a, &ctx, true, true), (true, false));
        send_finished(&tx);
        tx.send(Msg::Done(Box::new(Ok(RunSummary::default()))))
            .unwrap();
        assert_eq!(pass(&mut a, &ctx, false, true), (false, false));
        let notice = a.state.notice.as_ref().unwrap();
        assert_eq!(notice.tone, Tone::Red);
        assert_eq!(notice.text, error);
        assert_eq!(pass(&mut a, &ctx, true, true), (false, false));
    }

    #[test]
    fn closing_waits_for_the_verification_even_when_minimized() {
        for minimized in [false, true] {
            let d = tempfile::tempdir().unwrap();
            let ctx = egui::Context::default();
            let (mut a, tx) = running(d.path());
            a.state.notice = Some(crate::state::Notice {
                tone: Tone::Red,
                text: "earlier error".into(),
            });
            assert_eq!(pass(&mut a, &ctx, false, minimized), (false, false));
            assert!(!a.cancel.load(Ordering::SeqCst));
            assert_eq!(pass(&mut a, &ctx, true, minimized), (true, false));
            assert!(a.cancel.load(Ordering::SeqCst));
            assert_eq!(a.closing.as_ref().unwrap().text, a.state.tr("closing"));
            assert_eq!(pass(&mut a, &ctx, true, minimized), (true, false));
            assert_eq!(pass(&mut a, &ctx, false, minimized), (false, false));
            assert_eq!(pass(&mut a, &ctx, false, minimized), (false, false));
            assert!(ctx.has_requested_repaint());
            assert_eq!(
                a.state
                    .audited_actions()
                    .into_iter()
                    .filter(|s| *s == "ui_window_close_requested")
                    .count(),
                1
            );
            tx.send(Msg::Event(Event::Error {
                path: Some("item".into()),
                message: "unreadable item".into(),
            }))
            .unwrap();
            send_finished(&tx);
            tx.send(Msg::Done(Box::new(Ok(RunSummary::default()))))
                .unwrap();
            assert_eq!(pass(&mut a, &ctx, false, minimized), (false, true));
            assert_eq!(a.state.notice.as_ref().unwrap().text, "earlier error");
            assert!(a.closing.is_some());
            assert_eq!(pass(&mut a, &ctx, true, minimized), (false, true));
        }
    }

    #[test]
    fn a_problem_while_closing_is_shown_before_the_window_goes() {
        use rv_hub_core::case::{CaseError, CaseErrorKind};

        for problem in ["failure", "panic", "case log"] {
            let d = tempfile::tempdir().unwrap();
            let ctx = egui::Context::default();
            let (mut a, tx) = running(d.path());
            a.state.set_tab(Tab::Tools);
            assert_eq!(pass(&mut a, &ctx, true, true), (true, false));
            match problem {
                "failure" => tx
                    .send(Msg::Done(Box::new(Err(CaseError::new(
                        CaseErrorKind::Io,
                        "disk full",
                    )))))
                    .unwrap(),
                "panic" => {
                    let worker = std::thread::spawn(move || {
                        let _tx = tx;
                        panic!("expected by this test");
                    });
                    assert!(worker.join().is_err());
                }
                _ => {
                    send_finished(&tx);
                    tx.send(Msg::Event(Event::Error {
                        path: None,
                        message: "case log: run_finished not recorded".into(),
                    }))
                    .unwrap();
                    tx.send(Msg::Done(Box::new(Ok(RunSummary::default()))))
                        .unwrap();
                }
            }
            let asked = commands(&mut a, &ctx, false, true);
            assert!(asked.contains(&egui::ViewportCommand::Minimized(false)));
            assert!(asked.contains(&egui::ViewportCommand::Focus));
            assert!(!asked.contains(&egui::ViewportCommand::Close));
            assert!(a.closing.is_none() && a.state.tab == Tab::Verify);
            match problem {
                "failure" => assert_eq!(a.state.verify.phase, Phase::Failed("disk full".into())),
                "panic" => assert_eq!(
                    a.state.verify.phase,
                    Phase::Failed(a.state.tr("worker_interrupted"))
                ),
                _ => assert!(a.state.verify.warnings[0].contains("case log")),
            }
            assert_eq!(pass(&mut a, &ctx, true, false), (false, false));
        }
    }

    #[test]
    fn an_earlier_verification_does_not_hold_the_window() {
        for failed in [false, true] {
            let d = tempfile::tempdir().unwrap();
            let ctx = egui::Context::default();
            let (mut a, tx) = running(d.path());
            if !failed {
                send_finished(&tx);
                tx.send(Msg::Done(Box::new(Ok(RunSummary::default()))))
                    .unwrap();
            }
            drop(tx);
            assert_eq!(pass(&mut a, &ctx, false, false), (false, false));
            assert_eq!(pass(&mut a, &ctx, true, false), (false, false));
            assert!(!a.cancel.load(Ordering::SeqCst));
        }
    }

    #[test]
    fn exit_drains_verification_before_recording_an_install_left_running() {
        let d = tempfile::tempdir().unwrap();
        let (mut a, tx) = running(d.path());
        a.worker = Some(std::thread::spawn(move || drop(tx)));
        a.installing = Some(("rv-report".into(), "1.0".into()));
        let (send, rx) = channel();
        a.install_rx = Some(rx);
        let (reply, answer) = channel();
        send.send(InstallMsg::Log("step".into(), serde_json::json!({}), reply))
            .unwrap();
        eframe::App::on_exit(&mut a);
        assert!(a.worker.is_none() && a.rx.is_none());
        assert!(answer.try_recv().is_err());
        assert!(
            a.state
                .audited_actions()
                .ends_with(&["verify_interrupted", "install_left_running"])
        );
    }

    #[test]
    fn a_folder_still_being_typed_is_used_by_the_first_click_on_start() {
        let tmp = tempfile::tempdir().unwrap();
        let mut a = app(tmp.path());
        let typed = tmp.path().join("CASE-1").display().to_string();
        a.verify_case_entry = format!("\"{typed}\"");
        a.commit_verify_case_entry();
        a.commit_verify_case_entry();
        assert_eq!(a.state.verify.case_dir, typed);
        assert_eq!(verify_actions(&a), ["ui_case_dir_changed"]);
    }

    #[test]
    fn a_pending_timestamp_shows_the_command_of_the_tool_that_made_the_run() {
        let s = crate::state::case::SuggestionLine {
            tool: "rv-pdfauth".into(),
            action: Action::Timestamp,
            reason_key: "timestamp_pending".into(),
            evidence_ids: vec![],
            run_dirs: vec!["runs/rv-pdfauth/R2".into()],
            tool_index: None,
        };
        let case = Path::new("CASE 1");
        let logs = case.join("runs").join("rv-pdfauth").join("R2").join("logs");
        assert_eq!(
            timestamp_commands(case, &s),
            [format!("rv-pdfauth timestamp \"{}\"", logs.display())]
        );
    }

    /// The case log may come from someone else: nothing in it may reach the clipboard as a shell command.
    #[test]
    fn a_hostile_case_log_never_gives_a_command_to_copy() {
        let commands = |case: &str, tool: &str, run_dir: &str| {
            let s = crate::state::case::SuggestionLine {
                tool: tool.into(),
                action: Action::Timestamp,
                reason_key: "timestamp_pending".into(),
                evidence_ids: vec![],
                run_dirs: vec![run_dir.into()],
                tool_index: None,
            };
            timestamp_commands(Path::new(case), &s)
        };
        let good = "runs/rv-pdfauth/20261224T010203Z-ab12";
        assert_eq!(commands("CASE 1", "rv-pdfauth", good).len(), 1);
        assert_eq!(commands("CASE 1", "rv-hub", "runs/rv-hub/R1").len(), 1);
        for tool in [
            "calc.exe & rv-pdfauth",
            "rv-pdfauth\n",
            "RV-PDFAUTH",
            "other",
            "",
        ] {
            assert!(commands("CASE 1", tool, good).is_empty(), "{tool:?}");
        }
        for run_dir in [
            "",
            "runs/rv-pdfauth/",
            "runs/rv-hashinv/R1",
            "runs/rv-pdfauth/R1/x",
            "runs/rv-pdfauth/..",
            "../runs/rv-pdfauth/R1",
            "C:/evil/runs/rv-pdfauth/R1",
            "runs/rv-pdfauth/R1\"; calc; \"",
            "runs/rv-pdfauth/R1\ncalc\n",
            "runs/rv-pdfauth/$(calc)",
            "runs/rv-pdfauth/`calc`",
        ] {
            assert!(
                commands("CASE 1", "rv-pdfauth", run_dir).is_empty(),
                "{run_dir:?}"
            );
        }
        for case in [
            "a$(calc)",
            "a`b",
            "a%PATH%",
            "a\"b",
            "a\u{201D}; calc; \u{201C}",
            "a\nb",
            "a!b",
        ] {
            assert!(commands(case, "rv-pdfauth", good).is_empty(), "{case:?}");
        }
    }

    fn verify_actions(a: &HubApp) -> Vec<String> {
        a.state
            .verify
            .ui_actions
            .iter()
            .map(|(x, _)| x.clone())
            .collect()
    }

    /// A field that is no longer drawn never sees its focus loss: switching tabs (or starting) applies it.
    #[test]
    fn edits_still_in_a_field_are_applied_and_audited_before_the_tab_changes() {
        let d = tempfile::tempdir().unwrap();
        let copies = d.path().join("copies");
        std::fs::create_dir(&copies).unwrap();
        let mut a = app(d.path());

        a.tsa_ca_entry = "C:\\certs\\tsa-roots.pem".into();
        a.commit_entries();
        assert_eq!(a.state.verify.tsa_ca, "C:\\certs\\tsa-roots.pem");
        a.tsa_ca_entry.clear();
        a.commit_entries();
        assert!(
            a.state.verify.tsa_ca.is_empty(),
            "clearing the field is applied too"
        );
        assert_eq!(
            verify_actions(&a)
                .iter()
                .filter(|x| *x == "ui_tsa_ca_changed")
                .count(),
            2,
            "every change of the trust roots is audited"
        );

        a.verify_evidence_entry = format!("\"{}\"", copies.display());
        a.commit_entries();
        assert_eq!(a.state.verify.evidence_dir, copies.display().to_string());
        assert!(verify_actions(&a).contains(&"ui_evidence_dir_changed".to_string()));
        assert_eq!(
            a.case_evidence_entry,
            copies.display().to_string(),
            "the Case tab shows the new value"
        );

        // Nothing pending: committing again changes and records nothing.
        let n = a.state.verify.ui_actions.len();
        a.commit_entries();
        assert_eq!(a.state.verify.ui_actions.len(), n);
    }

    #[test]
    fn start_refuses_an_invalid_verify_evidence_folder_and_keeps_the_edit() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("evidence.txt");
        std::fs::write(&file, "evidence").unwrap();
        let mut a = app(d.path());
        a.state.set_tab(Tab::Verify);
        a.state.verify.set_case_dir(d.path().to_str().unwrap());
        a.state.verify.set_rehash(true);

        for path in [d.path().join("missing"), file] {
            let path = path.to_str().unwrap();
            let typed = format!("\"{path}\"");
            a.verify_evidence_entry.clone_from(&typed);
            a.start_verify(&egui::Context::default());

            assert!(!a.state.verify.is_running());
            assert!(a.rx.is_none());
            assert_eq!(a.verify_evidence_entry, typed);
            assert!(a.state.verify.evidence_dir.is_empty());
            assert_eq!(
                a.state.notice.as_ref().unwrap().text,
                format!("Not a folder: {path}")
            );
            let (action, details) = a.state.audit_trail.last().unwrap();
            assert_eq!(action, "ui_evidence_dir_refused");
            assert_eq!(details["path"], path);
        }
        assert!(!a.state.audited_actions().contains(&"ui_verify_started"));
    }

    #[test]
    fn a_bad_evidence_folder_does_not_block_a_start_without_the_re_hash() {
        // The folder is not a case, so the start stops at the case check: reaching it proves the
        // disabled evidence field no longer blocks the start (no worker runs in this test).
        let d = tempfile::tempdir().unwrap();
        let mut a = app(d.path());
        a.state.set_tab(Tab::Verify);
        a.state.verify.set_case_dir(d.path().to_str().unwrap());
        a.state.verify.set_rehash(true);
        let typed = d.path().join("missing").to_str().unwrap().to_string();
        a.verify_evidence_entry.clone_from(&typed);
        a.state.verify.set_rehash(false);
        a.start_verify(&egui::Context::default());

        let notice = &a.state.notice.as_ref().unwrap().text;
        assert!(
            notice.ends_with("is not a case folder (no case.json)"),
            "{notice}"
        );
        assert!(a.state.verify.evidence_dir.is_empty());
        assert_eq!(a.verify_evidence_entry, typed);
    }

    #[test]
    fn cancelling_the_install_dialog_never_starts_an_install() {
        let d = tempfile::tempdir().unwrap();
        let mut a = app(d.path());
        let ctx = egui::Context::default();
        a.state
            .request_install("rv-timeline", "RV Timeline", "0.3.0", None, "tools");
        a.finish_install_dialog(&ctx, false, true);
        assert!(a.installing.is_none() && a.install_rx.is_none());
        assert!(a.state.pending_install.is_none());
        assert_eq!(
            a.state.audited_actions().last(),
            Some(&"ui_install_cancelled")
        );
        // Install clicked after the dialog was closed: nothing is pending, nothing starts.
        a.finish_install_dialog(&ctx, true, false);
        assert!(a.installing.is_none() && a.install_rx.is_none());
        // A frame with the dialog open and no answer starts nothing either.
        a.finish_install_dialog(&ctx, false, false);
        assert!(a.installing.is_none());
    }

    #[test]
    fn install_is_not_started_when_the_confirmation_cannot_be_logged() {
        let mut state = HubState::new(vec![], "Examiner Test");
        state.apply_discovery(vec![]);
        let mut a = HubApp::from_parts(
            state,
            Box::new(StaticVerifier::always(SignatureStatus::Unsigned)),
            Box::new(DetachedSpawner),
        );
        let ctx = egui::Context::default();
        a.state
            .request_install("rv-timeline", "RV Timeline", "0.3.0", None, "tools");
        a.release_off = false;
        a.finish_install_dialog(&ctx, true, false);
        assert!(a.installing.is_none() && a.install_rx.is_none());
        assert!(!a.state.audited_actions().contains(&"ui_install_confirmed"));
    }

    #[test]
    fn a_blocked_install_keeps_the_dialog_and_starts_nothing() {
        let d = tempfile::tempdir().unwrap();
        let mut a = app(d.path());
        let ctx = egui::Context::default();
        a.state
            .request_install("rv-timeline", "RV Timeline", "0.3.0", None, "tools");
        // Off switch, or another install running: Install does nothing and records no confirmation.
        a.release_off = true;
        a.finish_install_dialog(&ctx, true, false);
        a.release_off = false;
        a.installing = Some(("rv-avauth".into(), "0.2.0".into()));
        a.finish_install_dialog(&ctx, true, false);
        assert!(a.install_rx.is_none());
        assert!(a.state.pending_install.is_some());
        assert!(!a.state.audited_actions().contains(&"ui_install_confirmed"));
    }

    /// HUB-QA-04: when an install ends the tool list is made again, and until it arrives the card of the tool
    /// just installed offers no update (it still shows the old version); a discovery started before the end is
    /// dropped. HUB-QA-08: a release whose files are not published yet is said so, in the interface language.
    #[test]
    fn after_an_install_no_card_offers_an_update_until_the_list_is_refreshed() {
        let d = tempfile::tempdir().unwrap();
        let mut a = app(d.path());
        let mut t =
            crate::state::testing::fake_tool(d.path(), "rv-imgauth", SignatureStatus::SignedRakvor);
        t.version = Some("0.4.2".into());
        a.state.apply_discovery(vec![t]);
        let (_tx, rx) = channel::<Vec<ToolInfo>>();
        a.discover_rx = Some(rx);
        a.installing = Some(("rv-imgauth".into(), "0.4.3".into()));
        a.install_finished(Ok(Some(0)));
        assert!(a.installing.is_none() && a.install_rx.is_none());
        assert!(a.state.discovering && a.discover_rx.is_none());
        assert_eq!(a.state.notice.as_ref().unwrap().tone, Tone::Green);
        let latest = Some(Some(Some(
            [("rv-imgauth".to_string(), Ok("0.4.3".to_string()))]
                .into_iter()
                .collect(),
        )));
        let card = a
            .state
            .cards
            .iter()
            .find(|c| c.tool == "rv-imgauth")
            .unwrap();
        assert_eq!(card.version.as_deref(), Some("0.4.2"), "the old list");
        assert_eq!(
            install_control(card, false, &latest, a.state.discovering),
            InstallButton::Hidden
        );
        // The dialog cannot start an install of a tool while the list is being made.
        a.state
            .request_install("rv-imgauth", "RV ImgAuth", "0.4.3", Some("0.4.2"), "tools");
        let p = a.state.pending_install.clone().unwrap();
        assert_eq!(a.install_blocked(&p), Some("install_wait_discovery"));
        a.state.cancel_install();

        a.state.set_ui_lang("fr");
        a.installing = Some(("rv-imgauth".into(), "0.4.3".into()));
        a.install_finished(Err(rv_hub_core::install::InstallError::NotPublished {
            file: "SHA256SUMS".into(),
        }));
        let n = a.state.notice.clone().unwrap();
        assert_eq!(n.tone, Tone::Red);
        assert!(n.text.contains("pas encore publi"), "{}", n.text);
    }

    /// HUB-QA-07: a signing-certificate path is typed into a buffer (spaces kept while typing) and applied,
    /// trimmed and audited once, when it is committed (focus lost, Enter, tab change, start).
    #[test]
    fn the_signing_certificate_keeps_spaces_and_is_audited_once() {
        let d = tempfile::tempdir().unwrap();
        let mut a = app(d.path());
        for typed in [r"C:\My", r"C:\My ", r"C:\My Certs\a.p12 "] {
            a.sign_cert_entry = typed.to_string();
            assert!(
                a.state.verify.sign_cert.is_empty(),
                "not applied while typing"
            );
        }
        a.commit_entries();
        assert_eq!(a.state.verify.sign_cert, r"C:\My Certs\a.p12");
        assert_eq!(a.sign_cert_entry, r"C:\My Certs\a.p12");
        a.commit_entries();
        assert_eq!(
            verify_actions(&a)
                .iter()
                .filter(|x| *x == "ui_signing_certificate_changed")
                .count(),
            1
        );
    }

    #[test]
    fn tsa_ca_browse_preserves_the_pending_signing_certificate_and_audits_it_once() {
        let d = tempfile::tempdir().unwrap();
        let mut a = app(d.path());
        let cert = r"C:\My Certs\signing.p12";
        a.sign_cert_entry = format!("{cert} ");

        // Apply the picked TSA CA file before the certificate field handles focus loss.
        let tsa_ca = r"C:\Certs\tsa-roots.pem";
        a.state.verify.set_tsa_ca(tsa_ca);
        a.sync_option_entries();
        assert_eq!(a.tsa_ca_entry, tsa_ca);
        assert_eq!(a.sign_cert_entry, format!("{cert} "));
        assert!(a.state.verify.sign_cert.is_empty());

        a.commit_entries();
        assert_eq!(a.state.verify.sign_cert, cert);
        assert_eq!(a.sign_cert_entry, cert);
        a.commit_entries();
        assert_eq!(
            verify_actions(&a)
                .iter()
                .filter(|x| *x == "ui_signing_certificate_changed")
                .count(),
            1
        );
    }

    #[test]
    fn case_tab_evidence_edit_is_applied_and_a_stale_buffer_never_reverts_it() {
        let d = tempfile::tempdir().unwrap();
        let (one, two) = (d.path().join("one"), d.path().join("two"));
        std::fs::create_dir(&one).unwrap();
        std::fs::create_dir(&two).unwrap();
        let mut a = app(d.path());
        a.case_evidence_entry = one.display().to_string();
        a.commit_entries();
        assert_eq!(a.state.verify.evidence_dir, one.display().to_string());
        assert!(
            a.state
                .audit_trail
                .iter()
                .any(|(x, _)| x == "ui_case_evidence_dir_changed")
        );
        // The Verify tab changes it (focus loss there resyncs every buffer) ...
        a.verify_evidence_entry = two.display().to_string();
        a.commit_entries();
        // ... and a later commit does not bring back the Case tab's earlier text.
        a.commit_entries();
        assert_eq!(a.state.verify.evidence_dir, two.display().to_string());
        assert_eq!(a.case_evidence_entry, two.display().to_string());
        // A folder that does not exist is refused and the field shows the current value again.
        a.case_evidence_entry = d.path().join("nowhere").display().to_string();
        a.commit_entries();
        assert_eq!(a.state.verify.evidence_dir, two.display().to_string());
        assert_eq!(a.case_evidence_entry, two.display().to_string());
    }
}
