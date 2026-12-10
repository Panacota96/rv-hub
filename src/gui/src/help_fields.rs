//! RV Hub's help registry (R-045): the screens of the window and the fields and controls each one documents, in
//! the order the form shows them. Each entry is `field(id, ui label key)`; its words are in `i18n/<lang>.json`
//! under `help.<screen>.field.<id>` (checked by `help::problems`), and the form draws it with
//! `help.field_tip(.., "<screen>", "<id>")` (checked by `help::source_problems`).

use crate::help::{Screen, field};

pub const SCREENS: &[Screen] = &[
    Screen {
        id: "tools",
        fields: &[
            field("ui_lang", "ui_lang"),
            field("check_releases", "check_releases"),
            field("refresh", "refresh"),
            field("launch", "launch"),
            field("confirm_launch", "confirm_go"),
            field("install", "install_latest"),
            field("retry", "install_retry"),
            field("install_confirm", "install_confirm_go"),
            field("update_hub", "install_hub"),
            field("add_folder", "add_folder"),
            field("remove_folder", "remove"),
        ],
    },
    Screen {
        id: "case",
        fields: &[
            field("case_folder", "case_title"),
            field("recent", "recent"),
            field("refresh_case", "refresh"),
            field("close_case", "case_close"),
            field("create_case", "create_case"),
            field("evidence_dir", "evidence_dir"),
            field("open_suggested", "launch_suggested"),
        ],
    },
    Screen {
        id: "verify",
        fields: &[
            field("case_dir", "case_dir"),
            field("rehash", "rehash"),
            field("evidence_dir", "evidence_dir"),
            field("crosscheck", "crosscheck"),
            field("tsa_ca", "tsa_ca"),
            field("hashes", "hashes"),
            field("report_lang", "report_lang"),
            field("out_dir", "out_dir_broken"),
            field("examiner", "examiner"),
            field("case_id", "case"),
            field("jurisdiction", "jurisdiction"),
            field("tsa", "tsa"),
            field("sign_cert", "sign_cert"),
            field("sign_pass", "sign_pass"),
            field("start", "start"),
            field("cancel", "cancel"),
            field("open_report", "open_report"),
            field("open_run_folder", "open_run_folder"),
        ],
    },
];
