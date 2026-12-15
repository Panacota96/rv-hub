//! The Tools tab model: one card per discovered tool (plus a dimmed card for each known tool that is not
//! installed) and the signature badge of each.

use rv_hub_core::signature::SignatureStatus;
use rv_hub_core::tools::{DescribeSource, KNOWN_TOOLS, Source, ToolInfo, ToolRole, builtin};

/// The colour family of a badge or a notice (the window maps it to the Rakvor palette).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Green,
    Amber,
    Red,
    Grey,
}

/// The signature badge of a card: one per [`SignatureStatus`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Badge {
    SignedRakvor,
    Unsigned,
    OtherRoot,
    Invalid,
    NotChecked,
}

impl Badge {
    pub fn of(s: &SignatureStatus) -> Badge {
        match s {
            SignatureStatus::SignedRakvor => Badge::SignedRakvor,
            SignatureStatus::Unsigned => Badge::Unsigned,
            SignatureStatus::SignedOtherRoot { .. } => Badge::OtherRoot,
            SignatureStatus::Invalid { .. } => Badge::Invalid,
            SignatureStatus::NotChecked { .. } => Badge::NotChecked,
        }
    }

    /// Green Rakvor-signed, amber unsigned, red other root or invalid, grey not checked.
    pub fn tone(self) -> Tone {
        match self {
            Badge::SignedRakvor => Tone::Green,
            Badge::Unsigned => Tone::Amber,
            Badge::OtherRoot | Badge::Invalid => Tone::Red,
            Badge::NotChecked => Tone::Grey,
        }
    }

    /// i18n `ui` key of the badge text.
    pub fn label_key(self) -> &'static str {
        match self {
            Badge::SignedRakvor => "badge_rakvor",
            Badge::Unsigned => "badge_unsigned",
            Badge::OtherRoot => "badge_other_root",
            Badge::Invalid => "badge_invalid",
            Badge::NotChecked => "badge_not_checked",
        }
    }

    /// i18n `ui` key of the risk stated before an untrusted launch (None: no confirmation needed).
    pub fn risk_key(self) -> Option<&'static str> {
        match self {
            Badge::SignedRakvor => None,
            Badge::Unsigned => Some("risk_unsigned"),
            Badge::OtherRoot => Some("risk_other_root"),
            Badge::Invalid => Some("risk_invalid"),
            Badge::NotChecked => Some("risk_not_checked"),
        }
    }

    /// Anything but Rakvor-signed is confirmed by the user first.
    pub fn needs_confirmation(self) -> bool {
        self != Badge::SignedRakvor
    }
}

/// i18n `ui` key of a discovery source.
pub fn source_key(s: &Source) -> &'static str {
    match s {
        Source::Registry { .. } => "src_registry",
        Source::LocalPrograms => "src_local",
        Source::Path => "src_path",
        Source::UserFolder => "src_user",
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolCard {
    pub tool: String,
    pub title: String,
    pub version: Option<String>,
    /// i18n keys of the sources, in discovery order.
    pub sources: Vec<&'static str>,
    pub badge: Badge,
    /// The status as checked (reason, other root's thumbprint), for the tooltip and the confirmation.
    pub signature: SignatureStatus,
    /// Folder holding the executables ("" when not installed).
    pub path: String,
    pub gui_exe: Option<String>,
    pub installed: bool,
    /// Index into [`super::HubState::tools`]; None for a "not installed" card.
    pub tool_index: Option<usize>,
    /// The description came from the built-in table (no `describe --json`).
    pub builtin_describe: bool,
    pub warnings: Vec<String>,
    /// A collection tool (rv-triage): it runs on the machine being collected, from removable media. The card
    /// says so ([`ToolCard::role_key`]) and its Launch never opens it on the case.
    pub collection: bool,
}

impl ToolCard {
    /// A GUI executable to launch exists.
    pub fn can_launch(&self) -> bool {
        self.installed && self.gui_exe.is_some()
    }

    /// i18n `ui` key of the role label shown on the card (None: no label).
    pub fn role_key(&self) -> Option<&'static str> {
        self.collection.then_some("role_collection")
    }

    /// i18n `ui` key of the Launch button's tooltip: a collection tool always opens without a case.
    pub fn launch_tip_key(&self, case_open: bool) -> &'static str {
        if self.collection {
            "launch_tip_collection"
        } else if case_open {
            "launch_tip_case"
        } else {
            "launch_tip_no_case"
        }
    }
}

/// i18n `ui` key of what a card that is not installed says: before the first discovery has finished the hub
/// does not know yet whether the tool is installed, so it says it is still looking (HUB-QA-03).
pub fn status_key(card: &ToolCard, discovered: bool) -> &'static str {
    if !card.installed && !discovered {
        "discovering_installed"
    } else {
        "not_installed"
    }
}

/// The signature that matters for the card: the GUI executable's (what Launch starts), else the CLI's.
pub fn card_signature(t: &ToolInfo) -> &SignatureStatus {
    if t.gui_exe.is_some() {
        &t.gui_signature
    } else {
        &t.cli_signature
    }
}

/// Cards for a discovery result: every discovered tool (sorted as discovered), then a dimmed card for each known
/// tool that was not found.
pub fn cards(tools: &[ToolInfo]) -> Vec<ToolCard> {
    let mut out: Vec<ToolCard> = tools
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let signature = card_signature(t).clone();
            ToolCard {
                tool: t.tool.clone(),
                title: t.title.clone(),
                version: t.version.clone(),
                sources: t.sources.iter().map(source_key).collect(),
                badge: Badge::of(&signature),
                signature,
                path: t.dir.display().to_string(),
                gui_exe: t.gui_exe.as_ref().map(|p| p.display().to_string()),
                installed: true,
                tool_index: Some(i),
                builtin_describe: t.describe_source == DescribeSource::Builtin,
                warnings: t.warnings.clone(),
                collection: t.describe.role == ToolRole::Collection,
            }
        })
        .collect();
    for k in KNOWN_TOOLS {
        if !tools.iter().any(|t| t.tool == k) {
            let d = builtin(k);
            let collection = d.as_ref().is_some_and(|d| d.role == ToolRole::Collection);
            let title = d.map(|d| d.title).unwrap_or_else(|| k.to_string());
            out.push(ToolCard {
                tool: k.into(),
                title,
                version: None,
                sources: vec![],
                badge: Badge::NotChecked,
                signature: SignatureStatus::NotChecked {
                    reason: "not installed".into(),
                },
                path: String::new(),
                gui_exe: None,
                installed: false,
                tool_index: None,
                builtin_describe: true,
                warnings: vec![],
                collection,
            });
        }
    }
    out
}

/// The desktop app's release check of every tool as `rv_hub_core::releases::all_result` returns it: None when it
/// was never started; `Some(None)` while it runs; `Some(Some(None))` when it found the check turned off;
/// `Some(Some(Some(latest)))` once finished.
pub type ReleaseCheck = Option<Option<Option<rv_hub_core::releases::Latest>>>;

/// What a tool card shows for installing or updating the tool from the hub.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallButton {
    /// Nothing: the tool is installed and up to date (or its installed version is unknown, or the check found
    /// no newer release), the check was never started (tests, screenshots), or the tool list is being
    /// refreshed while the card is installed.
    Hidden,
    /// Not installed as far as the last tool list knows, and the tool list is being made (start-up) or
    /// refreshed (after an install, Refresh, a folder added): no button until it is known whether the tool is
    /// installed and at which version, only "Looking for installed tools...".
    Discovering,
    /// Not installed, the release check still runs: **Install latest** drawn disabled, with a hint.
    Checking,
    /// Not installed, the release check could not get the latest release (why): the reason and **Retry**.
    Failed(String),
    /// Not installed, the release check is turned off: a note saying how to turn it back on.
    Off,
    /// **Install latest** (not installed) or **Update to X.Y.Z** (a newer release): the version it installs.
    Available(String),
}

/// The install or update control of a card, from the off switch, the release check and the tool list. An
/// installed tool only ever shows **Update to X.Y.Z** (when a newer release exists); a tool that is not installed
/// always shows something once the check was started, so that the user sees why it cannot be installed yet.
/// While the tool list is being made or refreshed (`discovering`), no card offers an install or an update: the
/// card may be out of date (start-up: every tool looks not installed; after an install: the old version).
pub fn install_control(
    card: &ToolCard,
    release_off: bool,
    check: &ReleaseCheck,
    discovering: bool,
) -> InstallButton {
    let not_installed = !card.installed;
    if discovering && !release_off {
        return if not_installed {
            InstallButton::Discovering
        } else {
            InstallButton::Hidden
        };
    }
    if release_off {
        return if not_installed {
            InstallButton::Off
        } else {
            InstallButton::Hidden
        };
    }
    let latest = match check {
        None => return InstallButton::Hidden,
        Some(None) if not_installed => return InstallButton::Checking,
        Some(Some(None)) if not_installed => return InstallButton::Off,
        Some(Some(Some(l))) => l,
        _ => return InstallButton::Hidden,
    };
    if not_installed {
        return match latest.get(&card.tool) {
            Some(Ok(v)) => InstallButton::Available(v.clone()),
            Some(Err(reason)) => InstallButton::Failed(reason.clone()),
            None => InstallButton::Failed("not checked".to_string()),
        };
    }
    match rv_hub_core::releases::status(&card.tool, card.version.as_deref(), latest) {
        Some(rv_hub_core::update::Check::Available { latest, .. }) => {
            InstallButton::Available(latest)
        }
        _ => InstallButton::Hidden,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::testing::fake_tool;

    fn latest_of(entries: &[(&str, Result<&str, &str>)]) -> rv_hub_core::releases::Latest {
        entries
            .iter()
            .map(|(t, r)| (t.to_string(), r.map(str::to_string).map_err(str::to_string)))
            .collect()
    }

    #[test]
    fn install_button_states_of_a_card_that_is_not_installed() {
        let card = cards(&[])
            .into_iter()
            .find(|c| c.tool == "rv-timeline")
            .unwrap();
        assert!(!card.installed);
        // Still checking: a disabled button and a hint (not nothing).
        assert_eq!(
            install_control(&card, false, &Some(None), false),
            InstallButton::Checking
        );
        // Finished: the latest release, or why it could not be read (with Retry).
        let done = Some(Some(Some(latest_of(&[
            ("rv-timeline", Ok("0.3.0")),
            ("rv-avauth", Err("cannot reach github.com: timeout")),
        ]))));
        assert_eq!(
            install_control(&card, false, &done, false),
            InstallButton::Available("0.3.0".into())
        );
        let av = cards(&[])
            .into_iter()
            .find(|c| c.tool == "rv-avauth")
            .unwrap();
        assert_eq!(
            install_control(&av, false, &done, false),
            InstallButton::Failed("cannot reach github.com: timeout".into())
        );
        let missing = Some(Some(Some(latest_of(&[]))));
        assert!(matches!(
            install_control(&card, false, &missing, false),
            InstallButton::Failed(_)
        ));
        // Turned off (the setting, or found off by the check): a note instead of nothing.
        assert_eq!(
            install_control(&card, true, &done, false),
            InstallButton::Off
        );
        assert_eq!(
            install_control(&card, true, &Some(None), false),
            InstallButton::Off
        );
        assert_eq!(
            install_control(&card, false, &Some(Some(None)), false),
            InstallButton::Off
        );
        // Never started (tests, screenshots): nothing.
        assert_eq!(
            install_control(&card, false, &None, false),
            InstallButton::Hidden
        );
    }

    #[test]
    fn install_button_states_of_an_installed_card() {
        let d = tempfile::tempdir().unwrap();
        let mut t = fake_tool(d.path(), "rv-timeline", SignatureStatus::SignedRakvor);
        t.version = Some("0.2.3".into());
        let card = cards(&[t.clone()]).remove(0);
        assert!(card.installed);
        let newer = Some(Some(Some(latest_of(&[("rv-timeline", Ok("0.3.0"))]))));
        assert_eq!(
            install_control(&card, false, &newer, false),
            InstallButton::Available("0.3.0".into())
        );
        // Up to date, failed, running, off: an installed tool shows no install control.
        let same = Some(Some(Some(latest_of(&[("rv-timeline", Ok("0.2.3"))]))));
        assert_eq!(
            install_control(&card, false, &same, false),
            InstallButton::Hidden
        );
        let failed = Some(Some(Some(latest_of(&[("rv-timeline", Err("timeout"))]))));
        assert_eq!(
            install_control(&card, false, &failed, false),
            InstallButton::Hidden
        );
        assert_eq!(
            install_control(&card, false, &Some(None), false),
            InstallButton::Hidden
        );
        assert_eq!(
            install_control(&card, true, &newer, false),
            InstallButton::Hidden
        );
        // Installed version unknown: not compared, no button.
        t.version = None;
        let unknown = cards(&[t]).remove(0);
        assert_eq!(
            install_control(&unknown, false, &newer, false),
            InstallButton::Hidden
        );
    }

    /// HUB-QA-03 and HUB-QA-04: while the tool list is being made (start-up) or refreshed (after an install), no
    /// card offers an install or an update, whatever the release check says; a card not (yet) known as installed
    /// says the hub is still looking. Once the list is known, the buttons come back.
    #[test]
    fn no_install_or_update_while_the_tool_list_is_being_made() {
        let latest = Some(Some(Some(latest_of(&[
            ("rv-timeline", Ok("0.3.0")),
            ("rv-imgauth", Ok("0.4.3")),
        ]))));
        // Start-up: the cards are built from an empty list, every tool looks "not installed".
        let startup = cards(&[]);
        for c in &startup {
            assert_eq!(
                install_control(c, false, &latest, true),
                InstallButton::Discovering,
                "{}",
                c.tool
            );
            assert_eq!(
                install_control(c, false, &Some(None), true),
                InstallButton::Discovering
            );
            assert_eq!(status_key(c, false), "discovering_installed");
            assert_eq!(status_key(c, true), "not_installed");
        }
        let timeline = startup.iter().find(|c| c.tool == "rv-timeline").unwrap();
        assert_eq!(
            install_control(timeline, false, &latest, false),
            InstallButton::Available("0.3.0".into())
        );
        // After an install: the card still holds the old version until the refreshed list arrives.
        let d = tempfile::tempdir().unwrap();
        let mut t = fake_tool(d.path(), "rv-imgauth", SignatureStatus::SignedRakvor);
        t.version = Some("0.4.2".into());
        let stale = cards(&[t]).remove(0);
        assert_eq!(status_key(&stale, true), "not_installed");
        assert_eq!(
            install_control(&stale, false, &latest, true),
            InstallButton::Hidden
        );
        assert_eq!(
            install_control(&stale, false, &latest, false),
            InstallButton::Available("0.4.3".into())
        );
        // Turned off: the note stays (it does not depend on the tool list).
        assert_eq!(
            install_control(timeline, true, &latest, true),
            InstallButton::Off
        );
    }

    #[test]
    fn badge_mapping_for_all_five_statuses() {
        let cases = [
            (
                SignatureStatus::SignedRakvor,
                Badge::SignedRakvor,
                Tone::Green,
                false,
            ),
            (
                SignatureStatus::Unsigned,
                Badge::Unsigned,
                Tone::Amber,
                true,
            ),
            (
                SignatureStatus::SignedOtherRoot {
                    root_sha256: "ab".into(),
                },
                Badge::OtherRoot,
                Tone::Red,
                true,
            ),
            (
                SignatureStatus::Invalid {
                    reason: "tampered".into(),
                },
                Badge::Invalid,
                Tone::Red,
                true,
            ),
            (
                SignatureStatus::NotChecked {
                    reason: "not Windows".into(),
                },
                Badge::NotChecked,
                Tone::Grey,
                true,
            ),
        ];
        let mut keys = vec![];
        for (status, badge, tone, confirm) in cases {
            let b = Badge::of(&status);
            assert_eq!(b, badge, "{status:?}");
            assert_eq!(b.tone(), tone);
            assert_eq!(b.needs_confirmation(), confirm);
            assert_eq!(b.risk_key().is_some(), confirm);
            keys.push(b.label_key());
        }
        keys.dedup();
        assert_eq!(keys.len(), 5, "one label per status");
    }

    /// The preview workstation has the six released tools; rv-timeline (not released) is a dimmed card.
    #[test]
    fn unreleased_timeline_is_shown_not_installed() {
        let c = cards(&crate::state::testing::known_tools(r"C:\Programs\Rakvor"));
        assert_eq!(c.len(), KNOWN_TOOLS.len());
        let t = c.iter().find(|c| c.tool == "rv-timeline").unwrap();
        assert_eq!(t.title, "RV Timeline");
        assert!(!t.installed && !t.can_launch() && t.version.is_none());
        assert_eq!(c.iter().filter(|c| c.installed).count(), 6);
    }

    /// rv-triage (collection, not released on the preview workstation): a dimmed card labelled as running on
    /// the suspect machine, whose Launch tip never mentions the case. Installed, it is still labelled.
    #[test]
    fn triage_card_is_labelled_collection() {
        let c = cards(&crate::state::testing::known_tools(r"C:\Programs\Rakvor"));
        let t = c.iter().find(|c| c.tool == "rv-triage").unwrap();
        assert_eq!(t.title, "RV Triage");
        assert!(t.collection && !t.installed && !t.can_launch());
        assert_eq!(t.role_key(), Some("role_collection"));
        assert_eq!(t.launch_tip_key(true), "launch_tip_collection");
        assert_eq!(t.launch_tip_key(false), "launch_tip_collection");
        let p = c.iter().find(|c| c.tool == "rv-pdfauth").unwrap();
        assert!(!p.collection && p.role_key().is_none());
        assert_eq!(p.launch_tip_key(true), "launch_tip_case");
        assert_eq!(p.launch_tip_key(false), "launch_tip_no_case");
        let d = tempfile::tempdir().unwrap();
        let installed = cards(&[fake_tool(
            d.path(),
            "rv-triage",
            SignatureStatus::SignedRakvor,
        )]);
        assert!(installed[0].collection && installed[0].can_launch());
    }

    #[test]
    fn tool_cards_from_a_fake_discovery() {
        let d = tempfile::tempdir().unwrap();
        let tools = vec![
            fake_tool(d.path(), "rv-certcheck", SignatureStatus::SignedRakvor),
            fake_tool(d.path(), "rv-hashinv", SignatureStatus::SignedRakvor),
            fake_tool(d.path(), "rv-pdfauth", SignatureStatus::Unsigned),
        ];
        let c = cards(&tools);
        // Every discovered tool, then every other known tool (not hard-coded: the core's table).
        assert!(KNOWN_TOOLS.contains(&"rv-certcheck"));
        assert_eq!(c.len(), KNOWN_TOOLS.len());
        assert_eq!(c[0].tool, "rv-certcheck");
        assert_eq!(c[0].title, "RV CertCheck");
        assert!(c[0].can_launch());
        let c: Vec<ToolCard> = c[1..].to_vec();
        assert_eq!(c[0].tool, "rv-hashinv");
        assert_eq!(c[0].badge, Badge::SignedRakvor);
        assert_eq!(c[0].version.as_deref(), Some("1.0.0"));
        assert_eq!(c[0].sources, vec!["src_user"]);
        assert_eq!(c[0].tool_index, Some(1));
        assert!(c[0].can_launch() && c[0].path.starts_with(&d.path().display().to_string()));
        assert_eq!(c[1].badge, Badge::Unsigned);
        let missing: Vec<&str> = c[2..].iter().map(|c| c.tool.as_str()).collect();
        assert!(
            missing.starts_with(&["rv-triage", "rv-imgauth", "rv-rsmf"]),
            "{missing:?}"
        );
        assert!(c[2..].iter().all(|c| !c.installed && !c.can_launch()));
        assert_eq!(c[2].title, "RV Triage");
        assert_eq!(c[3].title, "RV ImgAuth");
        // Nothing found: every card dimmed.
        assert!(cards(&[]).iter().all(|c| !c.installed));
    }
}
