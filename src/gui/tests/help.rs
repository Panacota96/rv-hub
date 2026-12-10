//! The "How to use" panel (R-045): every field the GUI draws has its help in English, Spanish and French, no help
//! entry is orphaned, the registry matches the GUI source, the panel opens on the current tab and closes with
//! Escape, and the quick guides' field reference is generated from the same data.
//!
//! Regenerate the guides' blocks after changing the help data: `RAKVOR_BLESS_DOCS=1 cargo test -p rv-hub-gui --test help`.

use eframe::egui;
use rv_hub_core::signature::{SignatureStatus, StaticVerifier};
use rv_hub_gui::app::{HubApp, help_screen};
use rv_hub_gui::help::{self, Catalog};
use rv_hub_gui::help_fields::SCREENS;
use rv_hub_gui::state::{HubState, Tab, testing::fake_tool};
use std::path::{Path, PathBuf};

const LANGS: &[&str] = &["en", "es", "fr"];
const CATALOG: Catalog = |l| rv_hub_core::i18n::catalog(l).root();

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn frame(app: &mut HubApp, ctx: &egui::Context, events: Vec<egui::Event>) {
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 900.0),
        )),
        focused: true,
        events,
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw, |ui| app.draw(ui));
    // Nothing is rendered: drop the font textures on purpose.
    out.textures_delta.clear();
}

/// A hub with two tools, a case open (so the case-only buttons are drawn) and a recent case.
fn app(dir: &Path) -> HubApp {
    let mut s = HubState::new(vec![dir.join("hub-data")], "Examiner Test");
    s.apply_discovery(vec![
        fake_tool(
            &dir.join("tools"),
            "rv-hashinv",
            SignatureStatus::SignedRakvor,
        ),
        fake_tool(&dir.join("tools"), "rv-pdfauth", SignatureStatus::Unsigned),
    ]);
    s.settings.user_folders = vec![dir.join("portable")];
    let case = root().join("examples/sample/case");
    s.open_case(&case.display().to_string());
    HubApp::from_parts(
        s,
        Box::new(StaticVerifier::always(SignatureStatus::SignedRakvor)),
        Box::new(rv_hub_core::launch::DetachedSpawner),
    )
}

#[test]
fn help_data_is_complete_in_every_language_and_nothing_is_orphaned() {
    let problems = help::problems(CATALOG, SCREENS, LANGS);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    // The check finds what it should: a field missing from the data, an orphaned entry.
    const EXTRA: &[help::Screen] = &[help::Screen {
        id: "tools",
        fields: &[help::field("no_such_field", "refresh")],
    }];
    let p = help::problems(CATALOG, EXTRA, LANGS);
    assert!(
        p.iter()
            .any(|l| l.contains("no_such_field.meaning is missing"))
    );
    assert!(p.iter().any(|l| l.contains("help.case is orphaned")));
    assert!(p.iter().any(|l| l.contains("field.refresh is orphaned")));
}

#[test]
fn registry_matches_the_gui_source() {
    let app = std::fs::read_to_string(root().join("src/gui/src/app.rs")).unwrap();
    let problems = help::source_problems(SCREENS, &[&app]);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    let bad = "x.field_tip(r, \"verify\", \"nope\")";
    assert!(!help::source_problems(SCREENS, &[&app, bad]).is_empty());
}

#[test]
fn every_input_drawn_on_every_tab_has_help() {
    let d = tempfile::tempdir().unwrap();
    let mut a = app(d.path());
    let ctx = egui::Context::default();
    for t in Tab::ALL {
        a.state_mut().set_tab(t);
        for _ in 0..2 {
            frame(&mut a, &ctx, vec![]);
        }
    }
    let drawn = a.help().drawn();
    for (s, id) in &drawn {
        assert!(
            SCREENS
                .iter()
                .any(|x| x.id == s && x.fields.iter().any(|f| f.id == id)),
            "drawn but not registered: {s}.{id}"
        );
    }
    for must in [
        ("tools", "refresh"),
        ("tools", "launch"),
        ("tools", "add_folder"),
        ("case", "case_folder"),
        ("case", "close_case"),
        ("verify", "case_dir"),
        ("verify", "hashes"),
        ("verify", "sign_pass"),
        ("verify", "start"),
    ] {
        assert!(
            drawn.contains(&(must.0.to_string(), must.1.to_string())),
            "{must:?} not drawn: {drawn:?}"
        );
    }
}

#[test]
fn required_fields_are_marked_in_the_form() {
    for lang in LANGS {
        let mut h = help::Help::new(CATALOG, SCREENS);
        h.set_lang(lang);
        let ui = &rv_hub_core::i18n::catalog(lang).root()["ui"];
        assert_eq!(
            h.field_label("verify", "case_dir"),
            format!(
                "{}{}",
                ui["case_dir"].as_str().unwrap(),
                help::REQUIRED_MARK
            )
        );
        assert_eq!(
            h.field_label("verify", "examiner"),
            ui["examiner"].as_str().unwrap()
        );
        assert_eq!(
            h.field_label("tools", "refresh"),
            ui["refresh"].as_str().unwrap()
        );
    }
}

#[test]
fn the_button_opens_the_current_tab_and_escape_closes_it_audited() {
    let d = tempfile::tempdir().unwrap();
    let mut a = app(d.path());
    let ctx = egui::Context::default();
    a.state_mut().set_tab(Tab::Verify);
    frame(&mut a, &ctx, vec![]);
    a.help_mut().open(help_screen(Tab::Verify));
    frame(&mut a, &ctx, vec![]);
    assert!(a.help().is_open());
    assert_eq!(a.help().shown_screen(), "verify");
    frame(
        &mut a,
        &ctx,
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }],
    );
    assert!(!a.help().is_open());
    let actions = a.state().audited_actions();
    assert!(actions.contains(&"ui_help_opened") && actions.contains(&"ui_help_closed"));
}

fn guide_path(lang: &str) -> PathBuf {
    match lang {
        "en" => root().join("docs/quick-guide.md"),
        l => root().join(format!("docs/quick-guide.{l}.md")),
    }
}

#[test]
fn quick_guides_field_reference_is_generated_from_the_help_data() {
    let bless = std::env::var_os("RAKVOR_BLESS_DOCS").is_some();
    for lang in LANGS {
        let p = guide_path(lang);
        // A Windows checkout may hold CRLF copies: compare the text, not the line endings.
        let doc = std::fs::read_to_string(&p).unwrap().replace("\r\n", "\n");
        let block = help::markdown(CATALOG, SCREENS, lang);
        let want = help::replace_block(&doc, &block).unwrap_or_else(|| {
            panic!(
                "{}: no {} ... {} block",
                p.display(),
                help::BEGIN,
                help::END
            )
        });
        if bless {
            std::fs::write(&p, &want).unwrap();
        } else {
            assert!(
                doc == want,
                "{} is out of date: run RAKVOR_BLESS_DOCS=1 cargo test -p rv-hub-gui --test help",
                p.display()
            );
        }
    }
}

/// The panel's own controls are drawn in help.rs (not scanned by the docs test): the guides name them.
#[test]
fn quick_guides_name_the_help_button_and_close() {
    for lang in LANGS {
        let doc = std::fs::read_to_string(guide_path(lang)).unwrap();
        for k in ["open", "close", "guide_open"] {
            let label = CATALOG(lang)["help"]["panel"][k].as_str().unwrap();
            assert!(
                doc.contains(&format!("**{label}**")),
                "{lang} quick guide lacks **{label}**"
            );
        }
    }
}
