//! Project-root Kotlin wrapper detection (`kotlin.bat` / `kotlin`).
//!
//! Every Kotlin Toolchain CLI product layout (scaffold, `kotlin init`, the
//! template flow) writes two self-bootstrapping scripts to the project root
//! that pin the exact CLI version + sha256 and download the dist into a
//! per-user cache on first run. The official JetBrains plugin assumes this
//! layout: without the scripts it reports "Kotlin Toolchain is not
//! configured" and nothing runs.
//!
//! This module wires the plugin to that model:
//! - run/test configurations drive the project wrapper (absolute path into
//!   the project root — the host resolves multi-component relative programs
//!   against the config cwd, which is the module directory, so a relative
//!   `./kotlin.bat` would miss), falling back to a global `kotlin` from PATH
//!   when the scripts are absent. The global install ships in the same
//!   wrapper form, so both paths end up version-pinned;
//! - the pinned version is parsed straight from the script text — zero
//!   spawn — before any `kotlin --version` probe;
//! - diagnostics report missing scripts and a wrapper/CLI version mismatch;
//!   a file action adds the missing scripts.
//!
//! Command-channel deviation (documented, by design): `host::run_command`
//! resolves bare program names against the host PATH only and cannot run
//! per-project wrappers, so the plugin command channel (build/test/problems)
//! stays on the global `kotlin`.

use crate::completion;
use openidea_plugin::file_actions::{FileAction, FileOperation};

/// Wrapper script names exactly as the CLI writes them at the project root.
pub const WRAPPER_BAT_PATH: &str = "kotlin.bat";
pub const WRAPPER_SH_PATH: &str = "kotlin";

/// The wrapper templates from the CLI 0.15.0 product layout with the
/// **stable** pin (`kotlin_cli_version=0.15.0` + the Maven dist SHA). `.bat`
/// is CRLF (a cmd requirement — pinned via .gitattributes so CI checkouts
/// keep it), the sh script is LF.
pub const WRAPPER_BAT_TEXT: &str = include_str!("wrapper/kotlin.bat");
pub const WRAPPER_SH_TEXT: &str = include_str!("wrapper/kotlin.sh");

/// Marker for the add-wrapper action's data-mode payload (the host calls
/// [`openidea_plugin::file_actions::FileActions::resolve_file_action`] to
/// materialize the operations under the command budget).
const ADD_WRAPPER_DATA: &str = "add-wrapper";

pub const ADD_WRAPPER_TITLE: &str = "Add Kotlin wrapper scripts";

/// What the project root tells us about its wrapper setup.
pub struct Detection {
    /// UNC (`\\…`) or drive-letter (`C:…`) root → Windows-shaped resolution.
    pub looks_windows: bool,
    /// `kotlin.bat` text when present **and** a wrapper script.
    pub bat: Option<String>,
    /// `kotlin` text when present **and** a wrapper script.
    pub sh: Option<String>,
}

/// UNC or drive-letter roots resolve like Windows. The path may arrive in
/// IPC form (`C:/…`, `/` separators) or native form (`C:\…`): normalize
/// before inspecting. Unix roots never have a drive-letter second byte.
pub fn root_looks_windows(root: &str) -> bool {
    let norm = root.replace('/', "\\");
    if norm.starts_with("\\\\") {
        return true;
    }
    let b = norm.as_bytes();
    b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic()
}

/// A wrapper is recognized by its version-pin line, not by any file name —
/// an unrelated user script called `kotlin.bat` must not be mistaken for
/// the CLI bootstrap.
pub fn is_wrapper_text(text: &str) -> bool {
    text.contains("kotlin_cli_version")
}

/// Extract the pinned `(major, minor, patch)` from a wrapper script: the
/// `.bat` form is `set kotlin_cli_version=0.15.0-dev-4679`, the sh form is
/// `kotlin_cli_version=0.15.0-dev-4679`. Pre-release suffixes are dropped
/// (`0.15.0-dev-4679` → `(0, 15, 0)`), matching the three-segment semantics
/// of the `--version` probe.
pub fn wrapper_pin_version(text: &str) -> Option<(u32, u32, u32)> {
    for line in text.lines() {
        let t = line.trim();
        let value = if let Some(v) = t.strip_prefix("set kotlin_cli_version=") {
            v
        } else if let Some(v) = t.strip_prefix("kotlin_cli_version=") {
            v
        } else {
            continue;
        };
        let value = value.trim().trim_matches('"').trim_matches('\'');
        if let Some(v) = completion::parse_cli_version(value) {
            return Some(v);
        }
    }
    None
}

impl Detection {
    /// Pinned version parsed from the script text (no process spawned).
    pub fn pinned_version(&self) -> Option<(u32, u32, u32)> {
        self.bat
            .as_deref()
            .and_then(wrapper_pin_version)
            .or_else(|| self.sh.as_deref().and_then(wrapper_pin_version))
    }

    /// Program for run/test configurations: the project wrapper as an
    /// **absolute** path (the host resolves multi-component relative
    /// programs against the config cwd — the module directory — which would
    /// miss a root-level wrapper), else the global `kotlin` from PATH.
    pub fn command(&self, root: &str) -> String {
        let root = root.trim_end_matches(['/', '\\']);
        if self.looks_windows {
            if self.bat.is_some() {
                format!("{root}/{}", WRAPPER_BAT_PATH)
            } else {
                crate::cli::KOTLIN_PROGRAM.into()
            }
        } else if self.sh.is_some() {
            format!("{root}/{}", WRAPPER_SH_PATH)
        } else {
            crate::cli::KOTLIN_PROGRAM.into()
        }
    }

    /// Wrapper scripts missing for this root's OS shape (the Windows-shaped
    /// root wants the `.bat`, the others the sh script — the CLI writes
    /// both, but a hand-rolled project may carry only one).
    pub fn missing_scripts(&self) -> Vec<&'static str> {
        let mut missing = Vec::new();
        if self.looks_windows && self.bat.is_none() {
            missing.push(WRAPPER_BAT_PATH);
        }
        if !self.looks_windows && self.sh.is_none() {
            missing.push(WRAPPER_SH_PATH);
        }
        missing
    }

    /// Scripts an add-wrapper action should create: **both** when none exist
    /// (the CLI always writes the pair, and a cross-platform project wants
    /// both), else only the ones missing for this root's OS shape.
    pub fn scripts_to_create(&self) -> Vec<&'static str> {
        if self.bat.is_none() && self.sh.is_none() {
            vec![WRAPPER_BAT_PATH, WRAPPER_SH_PATH]
        } else {
            self.missing_scripts()
        }
    }
}

/// Reads both wrapper candidates from `root` and classifies them.
pub fn detect(root: &str, read: &dyn Fn(&str) -> Option<String>) -> Detection {
    let read_at_root = |rel: &str| -> Option<String> {
        let path = format!("{}/{}", root.trim_end_matches(['/', '\\']), rel);
        read(&path).filter(|t| is_wrapper_text(t))
    };
    Detection {
        looks_windows: root_looks_windows(root),
        bat: read_at_root(WRAPPER_BAT_PATH),
        sh: read_at_root(WRAPPER_SH_PATH),
    }
}

/// The file action that adds the missing wrapper scripts (data mode: the
/// listing carries only the title/data; [`add_wrapper_operations`]
/// materializes the create operations when the user picks it).
pub fn add_wrapper_action() -> FileAction {
    FileAction {
        title: ADD_WRAPPER_TITLE.into(),
        kind: Some("quickfix".into()),
        preferred: true,
        operations: Vec::new(),
        edits: Vec::new(),
        open: None,
        data: Some(ADD_WRAPPER_DATA.into()),
    }
}

/// The create operations for [`add_wrapper_action`], one per script in
/// `missing` — never touching an existing file (`FileOperation::Create`
/// fails instead, and one failed step rolls back the whole action).
pub fn add_wrapper_operations(missing: &[&str]) -> Vec<FileOperation> {
    missing
        .iter()
        .map(|rel| FileOperation::Create {
            path: (*rel).into(),
            text: if *rel == WRAPPER_BAT_PATH {
                WRAPPER_BAT_TEXT
            } else {
                WRAPPER_SH_TEXT
            }
            .into(),
            overwrite: false,
        })
        .collect()
}

/// True when the action is ours (resolve_file_action dispatch).
pub fn is_add_wrapper_action(data: Option<&str>) -> bool {
    data == Some(ADD_WRAPPER_DATA)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Stable-line pin (CLI stable 0.15.0, Maven dist SHA) and dev-line pin
    // (0.15.0-dev-4679): both shapes must parse to the same triple.
    const BAT: &str =
        "@echo off\r\nset kotlin_cli_version=0.15.0-dev-4679\r\nset kotlin_cli_sha256=abc\r\n";
    const SH: &str = "#!/bin/bash\nkotlin_cli_version=0.15.0-dev-4679\nkotlin_cli_sha256=abc\n";
    const STABLE_BAT: &str =
        "@echo off\r\nset kotlin_cli_version=0.15.0\r\nset kotlin_cli_sha256=b1bbd3fa\r\n";
    const STABLE_SH: &str = "#!/bin/bash\nkotlin_cli_version=0.15.0\nkotlin_cli_sha256=b1bbd3fa\n";

    #[test]
    fn pin_version_parses_bat_and_sh_lines() {
        // Dev-line pins (0.15.0-dev-4679) and stable-line pins (0.15.0):
        // both shapes occur in the wild and must parse to the same triple.
        assert_eq!(wrapper_pin_version(BAT), Some((0, 15, 0)));
        assert_eq!(wrapper_pin_version(SH), Some((0, 15, 0)));
        assert_eq!(wrapper_pin_version(STABLE_BAT), Some((0, 15, 0)));
        assert_eq!(wrapper_pin_version(STABLE_SH), Some((0, 15, 0)));
        // Quoted / spaced values and pre-release suffixes.
        assert_eq!(
            wrapper_pin_version("kotlin_cli_version=\"0.16.1\"\n"),
            Some((0, 16, 1))
        );
        assert_eq!(
            wrapper_pin_version("  set kotlin_cli_version=0.15.0-dev-4679  \r\n"),
            Some((0, 15, 0))
        );
        // Wrong variable name / no pin line / non-numeric → None.
        assert_eq!(wrapper_pin_version("set other_var=0.15.0\n"), None);
        assert_eq!(wrapper_pin_version("kotlin_cli_version=\n"), None);
        assert_eq!(wrapper_pin_version("@echo off\r\n"), None);
    }

    #[test]
    fn templates_carry_a_parseable_pin() {
        // The shipped templates are real CLI products (stable 0.15.0 line,
        // Maven dist SHA): the pin must be extractable from both scripts and
        // resolve to the 0.15.0 triple.
        assert!(is_wrapper_text(WRAPPER_BAT_TEXT));
        assert!(is_wrapper_text(WRAPPER_SH_TEXT));
        assert_eq!(wrapper_pin_version(WRAPPER_BAT_TEXT), Some((0, 15, 0)));
        assert_eq!(wrapper_pin_version(WRAPPER_SH_TEXT), Some((0, 15, 0)));
        // The templates pin the stable dist SHA (Maven channel), not the dev line.
        assert!(WRAPPER_BAT_TEXT.contains("b1bbd3fa495771d4c0f1f35ad45d2457"));
        assert!(WRAPPER_SH_TEXT.contains("b1bbd3fa495771d4c0f1f35ad45d2457"));
    }

    #[test]
    fn bat_template_keeps_crlf_and_sh_stays_lf() {
        assert!(
            WRAPPER_BAT_TEXT.contains("\r\n"),
            ".bat must be CRLF for cmd"
        );
        assert!(
            !WRAPPER_SH_TEXT.contains('\r'),
            "the sh script must stay LF"
        );
    }

    #[test]
    fn root_shape_detects_windows_ipc_and_native_forms() {
        assert!(root_looks_windows("C:\\Users\\me\\proj"));
        assert!(root_looks_windows("C:/Users/me/proj"));
        assert!(root_looks_windows("\\\\server\\share\\proj"));
        assert!(root_looks_windows("//server/share/proj"));
        assert!(!root_looks_windows("/home/me/proj"));
        assert!(!root_looks_windows("proj"));
        assert!(!root_looks_windows(""));
    }

    #[test]
    fn unrelated_same_name_files_are_not_wrappers() {
        let read = |p: &str| {
            let norm = p.replace('\\', "/");
            if norm.ends_with("kotlin.bat") {
                Some("user script, not a wrapper".to_string())
            } else {
                None
            }
        };
        let det = detect("C:/proj", &read);
        assert!(det.bat.is_none());
        assert!(det.sh.is_none());
    }

    #[test]
    fn missing_scripts_match_the_root_shape() {
        let none = |_: &str| -> Option<String> { None };
        let win = detect("C:/proj", &none);
        assert_eq!(win.missing_scripts(), vec!["kotlin.bat"]);
        let unix = detect("/home/me/proj", &none);
        assert_eq!(unix.missing_scripts(), vec!["kotlin"]);
        // Both present → nothing missing.
        let read = |p: &str| {
            let norm = p.replace('\\', "/");
            if norm.ends_with("kotlin.bat") {
                Some(BAT.to_string())
            } else if norm.ends_with("/kotlin") {
                Some(SH.to_string())
            } else {
                None
            }
        };
        let full = detect("C:/proj", &read);
        assert!(full.missing_scripts().is_empty());
    }

    #[test]
    fn command_prefers_the_absolute_wrapper_path() {
        let none = |_: &str| -> Option<String> { None };
        // No wrapper → global fallback (PATH).
        assert_eq!(detect("C:/proj", &none).command("C:/proj"), "kotlin");
        assert_eq!(
            detect("/home/me/proj", &none).command("/home/me/proj"),
            "kotlin"
        );
        // Wrapper present → absolute path into the project root (the host
        // joins multi-component relative programs against the config cwd,
        // the module directory, which would miss a root-level wrapper).
        let both = |p: &str| {
            let norm = p.replace('\\', "/");
            if norm.ends_with("kotlin.bat") {
                Some(BAT.to_string())
            } else if norm.ends_with("/kotlin") {
                Some(SH.to_string())
            } else {
                None
            }
        };
        assert_eq!(
            detect("C:/proj", &both).command("C:/proj"),
            "C:/proj/kotlin.bat"
        );
        assert_eq!(
            detect("/home/me/proj", &both).command("/home/me/proj"),
            "/home/me/proj/kotlin"
        );
        // Windows root without the .bat (sh only) → global fallback.
        let sh_only = |p: &str| {
            let norm = p.replace('\\', "/");
            if norm.ends_with("/kotlin") {
                Some(SH.to_string())
            } else {
                None
            }
        };
        assert_eq!(detect("C:/proj", &sh_only).command("C:/proj"), "kotlin");
    }

    #[test]
    fn pinned_version_reads_both_scripts() {
        let det = Detection {
            looks_windows: true,
            bat: Some(BAT.into()),
            sh: None,
        };
        assert_eq!(det.pinned_version(), Some((0, 15, 0)));
        let det = Detection {
            looks_windows: false,
            bat: None,
            sh: Some(SH.into()),
        };
        assert_eq!(det.pinned_version(), Some((0, 15, 0)));
    }

    #[test]
    fn add_wrapper_action_is_data_mode_with_create_operations() {
        let action = add_wrapper_action();
        assert_eq!(action.title, ADD_WRAPPER_TITLE);
        assert_eq!(action.kind.as_deref(), Some("quickfix"));
        assert!(action.preferred);
        assert!(action.operations.is_empty(), "data mode: resolved on pick");
        assert!(is_add_wrapper_action(action.data.as_deref()));

        let ops = add_wrapper_operations(&[WRAPPER_BAT_PATH, WRAPPER_SH_PATH]);
        assert_eq!(ops.len(), 2);
        for (op, path) in ops.iter().zip([WRAPPER_BAT_PATH, WRAPPER_SH_PATH]) {
            match op {
                FileOperation::Create {
                    path: p, overwrite, ..
                } => {
                    assert_eq!(p, path);
                    assert!(!overwrite, "never clobber an existing file");
                }
                _ => panic!("expected Create, got {op:?}"),
            }
        }
        // Partial fill: only the requested scripts.
        assert_eq!(add_wrapper_operations(&[WRAPPER_SH_PATH]).len(), 1);
        assert_eq!(add_wrapper_operations(&[]).len(), 0);
    }

    #[test]
    fn scripts_to_create_covers_both_when_none_exist() {
        let det = Detection {
            looks_windows: true,
            bat: None,
            sh: None,
        };
        assert_eq!(
            det.scripts_to_create(),
            vec![WRAPPER_BAT_PATH, WRAPPER_SH_PATH],
            "the CLI always writes the pair"
        );
        // Partial: Windows root with the sh only → create the .bat.
        let det = Detection {
            looks_windows: true,
            bat: None,
            sh: Some(SH.into()),
        };
        assert_eq!(det.scripts_to_create(), vec![WRAPPER_BAT_PATH]);
        // Nothing missing.
        let det = Detection {
            looks_windows: false,
            bat: Some(BAT.into()),
            sh: Some(SH.into()),
        };
        assert!(det.scripts_to_create().is_empty());
    }
}
