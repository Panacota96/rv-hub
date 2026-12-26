//! Every character the hub window can draw from its own texts is in the fonts egui bundles (HUB-QA-01/02).
//!
//! The window uses egui's default fonts only (eframe `default_fonts`, no system fonts): Ubuntu-Light and the egui
//! icons for proportional text, Hack first for monospace. A character none of them has is drawn as an empty box
//! (U+2715 on the notice's dismiss button, U+2192 in a launch error were). This test reads every text the window
//! can show:
//!
//! - every value of `i18n/{en,es,fr}.json` (the `ui` section and the rest: suggestions, brand line, findings);
//! - every string and character literal of the GUI crate (`src/gui/src`) and of the core files whose texts reach
//!   the window (launch and install errors, discovery warnings, case view, verification messages); `trust.rs`
//!   is left out (its only non-ASCII literals are test inputs) and so is `report/` (PDF and HTML, not egui); of
//!   `casepath.rs` the messages are read, not its tests nor the single characters it names to replace them;
//!
//! and checks each character against the fonts of a headless egui context, for both font families.
//! User data (paths, file names in other scripts) is not covered: it may still need system fonts.

use eframe::egui;
use egui::{FontFamily, FontId};
use serde_json::Value;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A context whose fonts are loaded (one empty frame), as the window's are.
fn context() -> egui::Context {
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
    // No renderer here: the font atlas upload is dropped on purpose.
    out.textures_delta.clear();
    ctx
}

/// The characters of `text` that a family lacks (control characters are never drawn).
fn missing(ctx: &egui::Context, family: FontFamily, text: &str) -> Vec<char> {
    let font = FontId::new(14.0, family);
    ctx.fonts_mut(|f| {
        text.chars()
            .filter(|c| !c.is_control())
            .filter(|c| !f.has_glyph(&font, *c))
            .collect()
    })
}

fn json_strings(v: &Value, path: &str, out: &mut Vec<(String, String)>) {
    match v {
        Value::String(s) => out.push((path.to_string(), s.clone())),
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                json_strings(x, &format!("{path}[{i}]"), out);
            }
        }
        Value::Object(o) => {
            for (k, x) in o {
                json_strings(x, &format!("{path}.{k}"), out);
            }
        }
        _ => {}
    }
}

/// The string and character literals of a Rust source (comments skipped, escapes decoded, raw strings read as
/// written). Enough of Rust's lexical rules for this crate's sources; a lexing mistake makes the test fail loudly
/// (an unterminated literal), never pass silently on a whole file.
fn literals(src: &str) -> Vec<(usize, String)> {
    let c: Vec<char> = src.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    let mut line = 1;
    let ident = |ch: char| ch.is_alphanumeric() || ch == '_';
    while i < c.len() {
        let ch = c[i];
        if ch == '\n' {
            line += 1;
            i += 1;
        } else if ch == '/' && c.get(i + 1) == Some(&'/') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
        } else if ch == '/' && c.get(i + 1) == Some(&'*') {
            let mut depth = 0;
            while i < c.len() {
                if c[i] == '/' && c.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if c[i] == '*' && c.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    if c[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
            }
        } else if ch == 'r'
            // Also after the `b` of a byte string (br"...").
            && (i == 0 || !ident(c[i - 1]) || (c[i - 1] == 'b' && (i == 1 || !ident(c[i - 2]))))
            && matches!(c.get(i + 1), Some('"') | Some('#'))
        {
            // r"..." or r#"..."#
            let mut j = i + 1;
            let mut hashes = 0;
            while c.get(j) == Some(&'#') {
                hashes += 1;
                j += 1;
            }
            if c.get(j) != Some(&'"') {
                i += 1;
                continue;
            }
            j += 1;
            let start_line = line;
            let mut s = String::new();
            loop {
                assert!(j < c.len(), "unterminated raw string at line {start_line}");
                if c[j] == '"' && (0..hashes).all(|k| c.get(j + 1 + k) == Some(&'#')) {
                    j += 1 + hashes;
                    break;
                }
                if c[j] == '\n' {
                    line += 1;
                }
                s.push(c[j]);
                j += 1;
            }
            out.push((start_line, s));
            i = j;
        } else if ch == '"' {
            let start_line = line;
            let mut s = String::new();
            let mut j = i + 1;
            loop {
                assert!(j < c.len(), "unterminated string at line {start_line}");
                match c[j] {
                    '"' => {
                        j += 1;
                        break;
                    }
                    '\\' => {
                        let (decoded, next) = escape(&c, j, &mut line);
                        s.extend(decoded);
                        j = next;
                    }
                    x => {
                        if x == '\n' {
                            line += 1;
                        }
                        s.push(x);
                        j += 1;
                    }
                }
            }
            out.push((start_line, s));
            i = j;
        } else if ch == '\'' {
            // A character literal ('x', '\n', '\u{2715}') or a lifetime ('a, 'static).
            if c.get(i + 1) == Some(&'\\') {
                let (decoded, next) = escape(&c, i + 1, &mut line);
                assert_eq!(c.get(next), Some(&'\''), "bad char literal at line {line}");
                out.push((line, decoded.into_iter().collect()));
                i = next + 1;
            } else if c.get(i + 2) == Some(&'\'') {
                out.push((line, c[i + 1].to_string()));
                i += 3;
            } else {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Decodes the escape at `c[at] == '\\'`; returns the characters and the index after it.
fn escape(c: &[char], at: usize, line: &mut usize) -> (Vec<char>, usize) {
    match c.get(at + 1) {
        Some('n') | Some('t') | Some('r') | Some('0') => (vec![], at + 2),
        Some('\\') => (vec!['\\'], at + 2),
        Some('"') => (vec!['"'], at + 2),
        Some('\'') => (vec!['\''], at + 2),
        Some('x') => {
            let hex: String = c[at + 2..at + 4].iter().collect();
            let v = u32::from_str_radix(&hex, 16).expect("\\x escape");
            (vec![char::from_u32(v).unwrap()], at + 4)
        }
        Some('u') => {
            let close = (at..c.len()).find(|&k| c[k] == '}').expect("\\u{..}");
            let hex: String = c[at + 3..close].iter().filter(|h| **h != '_').collect();
            let v = u32::from_str_radix(&hex, 16).expect("\\u escape");
            (vec![char::from_u32(v).expect("scalar")], close + 1)
        }
        Some('\n') | Some('\r') => {
            // Line continuation: the newline and the next line's leading whitespace are dropped.
            let mut k = at + 1;
            while k < c.len() && c[k].is_whitespace() {
                if c[k] == '\n' {
                    *line += 1;
                }
                k += 1;
            }
            (vec![], k)
        }
        other => panic!("unknown escape {other:?} at line {line}"),
    }
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n == "report") {
                continue;
            }
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs")
            && p.file_name().is_some_and(|n| n != "trust.rs")
        {
            out.push(p);
        }
    }
}

/// Every text the window can show from i18n and from the source: (where, text).
fn shown_texts() -> Vec<(String, String)> {
    let mut texts = vec![];
    for lang in ["en", "es", "fr"] {
        let p = root().join(format!("i18n/{lang}.json"));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        json_strings(&v, &format!("i18n/{lang}.json"), &mut texts);
    }
    let mut files = vec![];
    rust_files(&root().join("src/gui/src"), &mut files);
    rust_files(&root().join("src/core/src"), &mut files);
    assert!(files.len() > 20, "sources found: {files:?}");
    for f in files {
        let src = std::fs::read_to_string(&f).unwrap();
        let rel = f.strip_prefix(root()).unwrap_or(&f).display().to_string();
        let casepath = f.file_name().is_some_and(|n| n == "casepath.rs");
        let shown = match src.split_once("#[cfg(test)]") {
            Some((code, _)) if casepath => code,
            _ => &src,
        };
        for (line, s) in literals(shown) {
            if casepath && s.chars().count() == 1 {
                continue;
            }
            texts.push((format!("{rel}:{line}"), s));
        }
    }
    texts
}

#[test]
fn every_text_the_window_shows_is_in_the_bundled_fonts() {
    let ctx = context();
    let mut bad = vec![];
    let texts = shown_texts();
    assert!(texts.len() > 1000, "{} texts", texts.len());
    for (at, text) in &texts {
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            let m = missing(&ctx, family.clone(), text);
            if !m.is_empty() {
                let codes: Vec<String> = m.iter().map(|c| format!("U+{:04X}", *c as u32)).collect();
                bad.push(format!(
                    "{at} ({family:?}): {} in {text:?}",
                    codes.join(" ")
                ));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "characters the bundled fonts do not have (drawn as a box):\n{}",
        bad.join("\n")
    );
}

/// The check itself sees the two characters QA found as boxes, and the usual accented letters as present: the
/// fonts are the ones the window has (not a set that has everything).
#[test]
fn the_font_check_tells_boxes_from_letters() {
    let ctx = context();
    for c in ['\u{2715}', '\u{2192}'] {
        assert_eq!(
            missing(&ctx, FontFamily::Proportional, &c.to_string()),
            vec![c]
        );
    }
    assert!(missing(&ctx, FontFamily::Proportional, "é ñ ç « » … · — ’ ×").is_empty());
}

#[test]
fn the_literal_reader_reads_rust_literals() {
    let src = r####"
// "in a comment ✕"
/* "block ✕" /* nested */ */
let a = "plain \u{2192} \"q\" \
         next";
let b = r#"raw "x" ✕"#;
let c = '\u{2715}';
let d = '"';
fn f<'a>(x: &'a str) {}
"####;
    let l: Vec<String> = literals(src).into_iter().map(|(_, s)| s).collect();
    assert_eq!(
        l,
        vec![
            "plain \u{2192} \"q\" next".to_string(),
            "raw \"x\" \u{2715}".to_string(),
            "\u{2715}".to_string(),
            "\"".to_string(),
        ]
    );
}
