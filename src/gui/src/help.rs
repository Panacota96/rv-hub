//! In-app "How to use" help (R-045). Generic and byte-identical in every Rakvor tool and the forge template: it
//! holds no tool wording. The words are data in `i18n/<lang>.json`, section `help`; the screens and fields a tool
//! documents are its registry ([`Screen`] list, `src/gui/src/help_fields.rs`).
//!
//! ```text
//! help.panel.<key>                       the panel's own words (PANEL_KEYS)
//! help.<screen>.title                    screen name in the panel's switcher
//! help.<screen>.purpose                  what the screen is for (1-2 sentences)
//! help.<screen>.steps[]                  the steps, in order
//! help.<screen>.field.<id>.meaning       what the field means (also its hover text in the form)
//! help.<screen>.field.<id>.input         what to enter: format, example
//! help.<screen>.field.<id>.required      "yes" (marked " *" in the form), "no" or "button"
//! help.<screen>.field.<id>.default       the value used when left alone (needed when required is "no")
//! help.<screen>.field.<id>.validation    what makes it invalid (needed when required is "yes")
//! help.<screen>.outputs[]                files written (and where) and what the screen shows
//! ```
//!
//! The form uses [`Help::field_label`] (label, with " *" when required) and [`Help::field_tip`] (hover text) with
//! literal ids, so [`source_problems`] can check the registry against the GUI source; [`problems`] checks the
//! data in every language; [`markdown`] writes the quick guide's field tables from the same data. Only plain
//! ASCII/Latin-1 marks are drawn (egui's default fonts lack many symbols).

use eframe::egui;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// One documented field (or control) of a screen: its stable id and the `ui` key of the label the form shows.
pub struct Field {
    pub id: &'static str,
    pub label: &'static str,
}

/// A registry entry: `field("case_dir", "case_dir")` (id, `ui` key of its label).
pub const fn field(id: &'static str, label: &'static str) -> Field {
    Field { id, label }
}

/// One screen (tab) of the window and the fields it documents, in the order the form shows them.
pub struct Screen {
    pub id: &'static str,
    pub fields: &'static [Field],
}

/// The whole i18n catalogue of a language (`ui` and `help` sections are read).
pub type Catalog = fn(&str) -> &'static Value;

/// The panel's own words, `help.panel.<key>`.
pub const PANEL_KEYS: &[&str] = &[
    "open",
    "open_tip",
    "title",
    "close",
    "screens",
    "purpose",
    "steps",
    "fields",
    "required_note",
    "col_field",
    "col_meaning",
    "col_required",
    "col_input",
    "col_validation",
    "yes",
    "no",
    "button",
    "default",
    "outputs",
    "read_only",
    "guide",
    "guide_file",
    "guide_open",
    "guide_missing",
    "escape",
];
const SCREEN_KEYS: &[&str] = &["title", "purpose", "steps", "field", "outputs"];
const FIELD_KEYS: &[&str] = &["meaning", "input", "required", "default", "validation"];
const REQUIRED_VALUES: &[&str] = &["yes", "no", "button"];
/// What the form appends to the label of a required field.
pub const REQUIRED_MARK: &str = " *";

/// The help panel's state and the words of the interface language.
pub struct Help {
    catalog: Catalog,
    screens: &'static [Screen],
    lang: String,
    open: bool,
    shown: usize,
    events: Vec<(String, Value)>,
    drawn: RefCell<BTreeSet<(String, String)>>,
}

fn text_of(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

/// A label as the help shows it: `%{name}` placeholders become `<name>` ("Update to <latest>").
fn plain_label(s: &str) -> String {
    s.replace("%{", "<").replace('}', ">")
}

impl Help {
    pub fn new(catalog: Catalog, screens: &'static [Screen]) -> Self {
        Help {
            catalog,
            screens,
            lang: "en".into(),
            open: false,
            shown: 0,
            events: vec![],
            drawn: RefCell::new(BTreeSet::new()),
        }
    }

    /// The interface language (called every frame by the window).
    pub fn set_lang(&mut self, lang: &str) {
        if self.lang != lang {
            self.lang = lang.to_string();
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The screen the panel shows.
    pub fn shown_screen(&self) -> &'static str {
        self.screens.get(self.shown).map_or("", |s| s.id)
    }

    fn index(&self, screen: &str) -> usize {
        self.screens
            .iter()
            .position(|s| s.id == screen)
            .unwrap_or(0)
    }

    /// Opens the panel on `screen` (the current tab); recorded as `ui_help_opened`.
    pub fn open(&mut self, screen: &str) {
        self.shown = self.index(screen);
        self.open = true;
        let s = self.shown_screen();
        self.events
            .push(("ui_help_opened".into(), json!({"screen": s})));
    }

    /// Closes the panel; recorded as `ui_help_closed`.
    pub fn close(&mut self) {
        if self.open {
            self.open = false;
            self.events.push((
                "ui_help_closed".into(),
                json!({"screen": self.shown_screen()}),
            ));
        }
    }

    /// The user actions of the panel since the last call, for the tool's audit log.
    pub fn take_events(&mut self) -> Vec<(String, Value)> {
        std::mem::take(&mut self.events)
    }

    fn root(&self) -> &'static Value {
        (self.catalog)(&self.lang)
    }

    fn panel(&self, key: &str) -> String {
        text_of(&self.root()["help"]["panel"][key])
    }

    fn entry(&self, screen: &str, id: &str) -> &'static Value {
        &self.root()["help"][screen]["field"][id]
    }

    fn registered(&self, screen: &str, id: &str) -> Option<&'static Field> {
        self.screens
            .iter()
            .find(|s| s.id == screen)?
            .fields
            .iter()
            .find(|f| f.id == id)
    }

    /// True when the field is required (`required` is "yes").
    pub fn required(&self, screen: &str, id: &str) -> bool {
        self.entry(screen, id)["required"] == "yes"
    }

    /// The field's label as the form shows it: its `ui` text, with " *" when it is required.
    pub fn field_label(&self, screen: &str, id: &str) -> String {
        let key = self.registered(screen, id).map_or(id, |f| f.label);
        let label = text_of(&self.root()["ui"][key]);
        let label = if label.is_empty() {
            key.to_string()
        } else {
            label
        };
        if self.required(screen, id) {
            format!("{label}{REQUIRED_MARK}")
        } else {
            label
        }
    }

    /// The field's meaning, as hover text on the input (also when it is disabled). Records that the GUI drew it.
    pub fn field_tip(&self, r: egui::Response, screen: &str, id: &str) -> egui::Response {
        self.drawn
            .borrow_mut()
            .insert((screen.to_string(), id.to_string()));
        let tip = text_of(&self.entry(screen, id)["meaning"]);
        if tip.is_empty() {
            r
        } else {
            r.on_hover_text(tip.clone()).on_disabled_hover_text(tip)
        }
    }

    /// The (screen, field) pairs the GUI drew with [`Help::field_tip`] so far (tests).
    pub fn drawn(&self) -> Vec<(String, String)> {
        self.drawn.borrow().iter().cloned().collect()
    }

    /// The "How to use" button for the top bar; opens the panel on `screen`.
    pub fn how_to_use(&mut self, ui: &mut egui::Ui, screen: &str) {
        let b = egui::Button::new(egui::RichText::new(self.panel("open")).strong())
            .stroke(egui::Stroke::new(1.5, ui.visuals().hyperlink_color))
            .min_size(egui::vec2(110.0, 28.0));
        if ui.add(b).on_hover_text(self.panel("open_tip")).clicked() {
            if self.open && self.shown_screen() == screen {
                self.close();
            } else {
                self.open(screen);
            }
        }
    }

    /// Where the full guide of the interface language is: `<install folder>/docs/<guide_file>`.
    fn guide_path(&self) -> PathBuf {
        let dir = std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(|p| p.to_path_buf()))
            .unwrap_or_default();
        dir.join("docs").join(self.panel("guide_file"))
    }

    /// Draws the panel (a window over the form) when it is open. **Close** or Escape closes it.
    pub fn show(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.close();
            return;
        }
        let area = ctx.content_rect();
        let width = (area.width() - 80.0).clamp(320.0, 980.0);
        let height = (area.height() - 120.0).max(240.0);
        let mut close = false;
        let mut chosen = None;
        let mut guide = None;
        let title = self.panel("title");
        egui::Window::new(title)
            .id(egui::Id::unique("rakvor-help-panel"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .fixed_size([width, height])
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(self.panel("screens")).strong());
                    for (i, s) in self.screens.iter().enumerate() {
                        let t = text_of(&self.root()["help"][s.id]["title"]);
                        if ui.selectable_label(i == self.shown, t).clicked() && i != self.shown {
                            chosen = Some(i);
                        }
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(height - 70.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| guide = self.body(ui, width - 40.0));
                ui.separator();
                ui.horizontal(|ui| {
                    close = ui
                        .add(egui::Button::new(
                            egui::RichText::new(self.panel("close")).strong(),
                        ))
                        .clicked();
                    ui.weak(self.panel("escape"));
                });
            });
        if let Some(i) = chosen {
            self.shown = i;
            self.events.push((
                "ui_help_screen_selected".into(),
                json!({"screen": self.shown_screen()}),
            ));
        }
        if let Some(p) = guide {
            self.events.push((
                "ui_help_guide_opened".into(),
                json!({"path": p.display().to_string()}),
            ));
            open_path(&p);
        }
        if close {
            self.close();
        }
    }

    /// The shown screen's purpose, steps, field table, outputs and guide. Returns the guide to open, if clicked.
    fn body(&self, ui: &mut egui::Ui, width: f32) -> Option<PathBuf> {
        let screen = self.screens.get(self.shown)?;
        let h = &self.root()["help"][screen.id];
        let heading = |ui: &mut egui::Ui, t: String| {
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(t)
                    .strong()
                    .size(15.0)
                    .color(ui.visuals().hyperlink_color),
            );
        };
        ui.label(
            egui::RichText::new(text_of(&h["title"]))
                .strong()
                .size(18.0),
        );
        heading(ui, self.panel("purpose"));
        ui.add(egui::Label::new(text_of(&h["purpose"])).wrap());
        heading(ui, self.panel("steps"));
        for (n, s) in h["steps"].as_array().into_iter().flatten().enumerate() {
            ui.add(egui::Label::new(format!("{}. {}", n + 1, text_of(s))).wrap());
        }
        heading(ui, self.panel("fields"));
        ui.weak(self.panel("required_note"));
        let col = ((width - 4.0 * 12.0) / 5.0).max(60.0);
        egui::Grid::new(("rakvor-help-fields", screen.id))
            .striped(true)
            .num_columns(5)
            .spacing([12.0, 6.0])
            .min_col_width(col)
            .max_col_width(col)
            .show(ui, |ui| {
                for k in [
                    "col_field",
                    "col_meaning",
                    "col_required",
                    "col_input",
                    "col_validation",
                ] {
                    ui.add(egui::Label::new(egui::RichText::new(self.panel(k)).strong()).wrap());
                }
                ui.end_row();
                for f in screen.fields {
                    let e = self.entry(screen.id, f.id);
                    let label = plain_label(&self.field_label(screen.id, f.id));
                    ui.add(egui::Label::new(egui::RichText::new(label).strong()).wrap());
                    ui.add(egui::Label::new(text_of(&e["meaning"])).wrap());
                    ui.add(egui::Label::new(self.required_text(e)).wrap());
                    ui.add(egui::Label::new(text_of(&e["input"])).wrap());
                    let v = text_of(&e["validation"]);
                    ui.add(egui::Label::new(if v.is_empty() { "-".into() } else { v }).wrap());
                    ui.end_row();
                }
            });
        heading(ui, self.panel("outputs"));
        for o in h["outputs"].as_array().into_iter().flatten() {
            ui.add(egui::Label::new(format!("- {}", text_of(o))).wrap());
        }
        ui.add_space(4.0);
        ui.add(egui::Label::new(egui::RichText::new(self.panel("read_only")).italics()).wrap());
        heading(ui, self.panel("guide"));
        let path = self.guide_path();
        ui.add(
            egui::Label::new(egui::RichText::new(path.display().to_string()).monospace()).wrap(),
        );
        if path.is_file() {
            if ui.button(self.panel("guide_open")).clicked() {
                return Some(path);
            }
        } else {
            ui.weak(self.panel("guide_missing"));
        }
        None
    }

    /// "Required", "Optional (default: ...)" or "Button".
    fn required_text(&self, e: &Value) -> String {
        match e["required"].as_str().unwrap_or("no") {
            "yes" => self.panel("yes"),
            "button" => self.panel("button"),
            _ => {
                let d = text_of(&e["default"]);
                format!(
                    "{} ({})",
                    self.panel("no"),
                    self.panel("default").replace("%{value}", &d)
                )
            }
        }
    }
}

fn open_path(p: &std::path::Path) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(p).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(p).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(p).spawn();
}

fn nonempty(v: &Value) -> bool {
    v.as_str().is_some_and(|s| !s.trim().is_empty())
}

fn list(v: &Value) -> Option<usize> {
    let a = v.as_array()?;
    (!a.is_empty() && a.iter().all(nonempty)).then_some(a.len())
}

/// What is missing or orphaned in the help data, one line per problem (empty when complete): the panel words,
/// every screen's title, purpose, steps and outputs, and every registered field's meaning, input and required
/// flag (equal in every language; a default when optional, a validation when required) in every language; the
/// label key of each field in `ui`; and no `help` entry that the registry does not list.
pub fn problems(catalog: Catalog, screens: &[Screen], langs: &[&str]) -> Vec<String> {
    let mut out = vec![];
    let mut seen = BTreeSet::new();
    for s in screens {
        if s.id == "panel" || !seen.insert(s.id) {
            out.push(format!("screen id `{}` is reserved or repeated", s.id));
        }
        let mut ids = BTreeSet::new();
        for f in s.fields {
            if !ids.insert(f.id) {
                out.push(format!("{}: field `{}` is registered twice", s.id, f.id));
            }
        }
    }
    let first = langs.first().copied().unwrap_or("en");
    for lang in langs {
        let root = catalog(lang);
        let help = &root["help"];
        for k in PANEL_KEYS {
            if !nonempty(&help["panel"][k]) {
                out.push(format!("{lang}: help.panel.{k} is missing"));
            }
        }
        for s in screens {
            let h = &help[s.id];
            for k in ["title", "purpose"] {
                if !nonempty(&h[k]) {
                    out.push(format!("{lang}: help.{}.{k} is missing", s.id));
                }
            }
            for k in ["steps", "outputs"] {
                match (list(&h[k]), list(&catalog(first)["help"][s.id][k])) {
                    (None, _) => {
                        out.push(format!("{lang}: help.{}.{k} must be a list of texts", s.id))
                    }
                    (Some(n), Some(m)) if n != m => out.push(format!(
                        "{lang}: help.{}.{k} has {n} items, {first} has {m}",
                        s.id
                    )),
                    _ => {}
                }
            }
            for f in s.fields {
                let e = &h["field"][f.id];
                let at = format!("{lang}: help.{}.field.{}", s.id, f.id);
                for k in ["meaning", "input"] {
                    if !nonempty(&e[k]) {
                        out.push(format!("{at}.{k} is missing"));
                    }
                }
                let req = e["required"].as_str().unwrap_or_default();
                if !REQUIRED_VALUES.contains(&req) {
                    out.push(format!("{at}.required must be yes, no or button"));
                } else if catalog(first)["help"][s.id]["field"][f.id]["required"] != req {
                    out.push(format!("{at}.required differs from {first}"));
                }
                if req == "no" && !nonempty(&e["default"]) {
                    out.push(format!("{at}.default is missing (optional field)"));
                }
                if req == "yes" && !nonempty(&e["validation"]) {
                    out.push(format!("{at}.validation is missing (required field)"));
                }
                for k in e.as_object().map(|o| o.keys()).into_iter().flatten() {
                    if !FIELD_KEYS.contains(&k.as_str()) {
                        out.push(format!("{at}.{k} is not a help key"));
                    }
                }
                if !nonempty(&root["ui"][f.label]) {
                    out.push(format!("{at}: its label ui.{} is missing", f.label));
                }
            }
            for k in h.as_object().map(|o| o.keys()).into_iter().flatten() {
                if !SCREEN_KEYS.contains(&k.as_str()) {
                    out.push(format!("{lang}: help.{}.{k} is not a help key", s.id));
                }
            }
            for id in h["field"]
                .as_object()
                .map(|o| o.keys())
                .into_iter()
                .flatten()
            {
                if !s.fields.iter().any(|f| f.id == id) {
                    out.push(format!(
                        "{lang}: help.{}.field.{id} is orphaned (not in the registry)",
                        s.id
                    ));
                }
            }
        }
        for k in help.as_object().map(|o| o.keys()).into_iter().flatten() {
            if k != "panel" && !screens.iter().any(|s| s.id == k) {
                out.push(format!(
                    "{lang}: help.{k} is orphaned (not a registered screen)"
                ));
            }
        }
    }
    out
}

/// The (screen, id) pairs of every `field_tip(..., "screen", "id")` and `field_label("screen", "id")` call in a
/// piece of source (whitespace ignored).
pub fn source_fields(src: &str) -> Vec<(String, String)> {
    let s: String = src.chars().filter(|c| !c.is_whitespace()).collect();
    let mut out = vec![];
    for call in [".field_tip(", ".field_label("] {
        for (i, _) in s.match_indices(call) {
            let rest = &s[i + call.len()..];
            let mut depth = 0;
            let mut end = rest.len();
            for (j, c) in rest.char_indices() {
                match c {
                    '(' => depth += 1,
                    ')' if depth == 0 => {
                        end = j;
                        break;
                    }
                    ')' => depth -= 1,
                    _ => {}
                }
            }
            let lits: Vec<&str> = rest[..end].split('"').skip(1).step_by(2).collect();
            if lits.len() >= 2 {
                let n = lits.len();
                out.push((lits[n - 2].to_string(), lits[n - 1].to_string()));
            }
        }
    }
    out
}

/// The registry against the GUI source: every registered field is drawn with `field_tip` somewhere, and every
/// `field_tip` / `field_label` call names a registered field. One line per problem.
pub fn source_problems(screens: &[Screen], sources: &[&str]) -> Vec<String> {
    let used: Vec<(String, String)> = sources.iter().flat_map(|s| source_fields(s)).collect();
    let tips: BTreeSet<(String, String)> = sources
        .iter()
        .flat_map(|s| {
            let only_tips = s.replace(".field_label(", ".field_label_(");
            source_fields(&only_tips)
        })
        .collect();
    let mut out = vec![];
    for (s, id) in &used {
        let known = screens
            .iter()
            .any(|x| x.id == s && x.fields.iter().any(|f| f.id == id));
        if !known {
            out.push(format!(
                "the GUI uses help field {s}.{id}, which is not in the registry"
            ));
        }
    }
    for s in screens {
        for f in s.fields {
            if !tips.contains(&(s.id.to_string(), f.id.to_string())) {
                out.push(format!(
                    "{}.{} is registered but no input is drawn with field_tip",
                    s.id, f.id
                ));
            }
        }
    }
    out
}

fn md(s: &str) -> String {
    s.replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('|', "\\|")
        .replace('*', "\\*")
}

/// The quick guide's field reference in `lang`, from the same data as the panel: for each screen its title (a
/// `###` heading), purpose, numbered steps, field table and outputs, then the read-only note.
pub fn markdown(catalog: Catalog, screens: &[Screen], lang: &str) -> String {
    let mut h = Help::new(catalog, &[]);
    h.set_lang(lang);
    let root = catalog(lang);
    let p = |k: &str| text_of(&root["help"]["panel"][k]);
    let mut o = String::new();
    for s in screens {
        let x = &root["help"][s.id];
        o.push_str(&format!(
            "### {}\n\n{}\n\n",
            md(&text_of(&x["title"])),
            md(&text_of(&x["purpose"]))
        ));
        for (n, step) in x["steps"].as_array().into_iter().flatten().enumerate() {
            o.push_str(&format!("{}. {}\n", n + 1, md(&text_of(step))));
        }
        o.push_str(&format!(
            "\n| {} | {} | {} | {} | {} |\n| --- | --- | --- | --- | --- |\n",
            md(&p("col_field")),
            md(&p("col_meaning")),
            md(&p("col_required")),
            md(&p("col_input")),
            md(&p("col_validation"))
        ));
        for f in s.fields {
            let e = &x["field"][f.id];
            let label = plain_label(&text_of(&root["ui"][f.label]));
            let v = text_of(&e["validation"]);
            o.push_str(&format!(
                "| **{}** | {} | {} | {} | {} |\n",
                md(&label),
                md(&text_of(&e["meaning"])),
                md(&h.required_text(e)),
                md(&text_of(&e["input"])),
                if v.is_empty() { "-".into() } else { md(&v) }
            ));
        }
        o.push_str(&format!("\n{}:\n\n", md(&p("outputs"))));
        for out in x["outputs"].as_array().into_iter().flatten() {
            o.push_str(&format!("- {}\n", md(&text_of(out))));
        }
        o.push('\n');
    }
    o.push_str(&format!("{}\n", md(&p("read_only"))));
    o
}

/// The generated block of a guide: the text between `<!-- help:begin -->` and `<!-- help:end -->`.
pub const BEGIN: &str = "<!-- help:begin (generated from i18n help data: do not edit by hand) -->";
pub const END: &str = "<!-- help:end -->";

/// `doc` with its generated block replaced by `block`; None when the markers are missing.
pub fn replace_block(doc: &str, block: &str) -> Option<String> {
    let b = doc.find(BEGIN)?;
    let e = doc[b..].find(END)? + b;
    Some(format!("{}{}\n\n{}{}", &doc[..b], BEGIN, block, &doc[e..]))
}
