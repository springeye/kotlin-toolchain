//! CLI diagnostic forwarding (P10-A2 / D4-1 first slice): parse the official
//! diagnostic lines emitted by `kotlin build` / `kotlin show modules` and map
//! them toward editor diagnostics.
//!
//! Format truth source: CLI **0.15.0 (cfb9126, 2026-12-09)** rendering code
//! `_ref_kotlin_toolchain/sources/amper-cli/src/org/jetbrains/amper/cli/
//! RichTerminalProblemReporter.kt` (read at HEAD of the audit checkout),
//! cross-checked against the real-run record
//! `.superpowers/sdd/2026-12-17-p9-audit/ground-truth-cli.md` (show modules
//! prepends a WEAK WARNING + a WARNING diagnostic; `show checks -m
//! nonexistent` prints a global `ERROR:` line). Three printed shapes exist:
//!
//! 1. File problem WITH source range (the boxed snippet form):
//! ```text
//!     ╭─ WARNING: <message>
//!     │ → androidApp\module.yaml:23:14 (<module>)
//!     │
//!  23 │ signing: ...
//!     │     ⌃
//!     ╰─
//! ```
//! 2. File problem WITHOUT a range (no snippet; `renderImpl` span == null):
//! ```text
//!     ╭─ WARNING: <message>
//!     │ → project.yaml
//! ```
//! 3. Global problem (`GlobalBuildProblemSource`, no file):
//! ```text
//! ERROR: Couldn't find module(s) named: nonexistent
//! ```
//!
//! Severity tokens are exactly `ERROR` / `WARNING` / `WEAK WARNING` +
//! `": "` (`severityPrefix`). Printed locations are **1-based** line:col and
//! are converted to 0-based LSP coordinates here. A message may wrap over
//! several `│ `-prefixed continuation lines (PrefixedWidget); they are joined
//! back into one message.
//!
//! Version tolerance (brief requirement): any line that does not match a
//! known shape is dropped and counted, never a crash; the command layer can
//! report the skipped count. This module does NOT spawn any CLI process —
//! the caller (lib.rs, later batch) runs the command and hands over stdout.
//!
//! The command itself is irrelevant to parsing: 0.15.0 uses the same
//! reporter for every command, so [`forward_diagnostics`] takes only the
//! output text. [`forward_for_command`] keeps the "command + output" entry
//! the brief describes, forwarding the command verbatim for future per-
//! command handling without changing the parse.

// Wiring into lib.rs (CLI process invocation + editor publishing) arrives in
// a later batch; until then the public surface is consumed by tests only.
#![allow(dead_code)]

use crate::diagnostics_check::Severity3;

/// One forwarded CLI diagnostic, before (or without) binding to an open file.
///
/// `line`/`column` are 0-based LSP coordinates (already converted from the
/// CLI's 1-based printing); they are `None` when the CLI printed no range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForwardedDiagnostic {
    pub severity: Severity3,
    pub message: String,
    /// Path exactly as the CLI printed it, `\\` normalized to `/`.
    /// `None` for global problems.
    pub file: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
}

/// Parse every recognizable official diagnostic in the CLI output.
pub fn forward_diagnostics(cli_output: &str) -> Vec<ForwardedDiagnostic> {
    forward_diagnostics_with_skipped(cli_output).0
}

/// Parse plus count the dropped (unrecognized) lines — the version-tolerance
/// metric. A dropped line never aborts parsing of the rest of the output.
pub fn forward_diagnostics_with_skipped(cli_output: &str) -> (Vec<ForwardedDiagnostic>, usize) {
    let mut out = Vec::new();
    let mut skipped = 0usize;
    let mut lines = cli_output.lines().peekable();
    while let Some(line) = lines.next() {
        // Shape 1/2: a boxed problem starts with `╭─ SEVERITY: message`.
        if let Some(rest) = line.trim_start().strip_prefix("╭─ ") {
            match header(rest) {
                Some((severity, mut message)) => {
                    // Consume the whole box: continuation lines (`│ ...`)
                    // extend the message, `│ → ...` carries the location,
                    // every other line inside the box (gutters, echoed
                    // source, carets) is structural. The box ends at `╰─`
                    // (or at the next box header / end of output for
                    // truncated or shape-2 output).
                    let mut file = None;
                    let mut line_no = None;
                    let mut column = None;
                    let mut located = false;
                    while let Some(next) = lines.peek() {
                        let cont = next.trim_start();
                        if cont.starts_with("╰─") {
                            let _ = lines.next();
                            break;
                        }
                        if cont.starts_with("╭─") {
                            break;
                        }
                        let _ = lines.next();
                        if let Some(loc) = cont.strip_prefix("│ → ") {
                            let (f, l, c) = parse_location(loc);
                            file = f;
                            line_no = l;
                            column = c;
                            located = true;
                        } else if !located
                            && let Some(text) = cont.strip_prefix("│ ")
                        {
                            // Only lines before the location extend the
                            // message; the carets/pointers after it are
                            // snippet decoration.
                            message.push(' ');
                            message.push_str(text.trim_end());
                        }
                    }
                    out.push(ForwardedDiagnostic {
                        severity,
                        message,
                        file,
                        line: line_no,
                        column,
                    });
                    continue;
                }
                None => {
                    skipped += 1;
                    continue;
                }
            }
        }
        // Shape 3: global problem, severity token directly at line start.
        // (`trim_start` would also swallow snippet lines; the official global
        // form is unprefixed, so match without trimming.)
        if let Some((severity, message)) = header(line) {
            out.push(ForwardedDiagnostic {
                severity,
                message,
                file: None,
                line: None,
                column: None,
            });
            continue;
        }
        skipped += 1;
    }
    (out, skipped)
}

/// "Given command + output → diagnostics" entry (brief wording). The command
/// is carried through unchanged: 0.15.0 renders diagnostics identically for
/// every command, so the parse is command-independent today.
pub fn forward_for_command(command: &str, cli_output: &str) -> Vec<ForwardedDiagnostic> {
    let _ = command;
    forward_diagnostics(cli_output)
}

/// `ERROR: msg` / `WARNING: msg` / `WEAK WARNING: msg` → (severity, message).
/// Longest tokens first so `WEAK WARNING` is not read as `WARNING`.
fn header(rest: &str) -> Option<(Severity3, String)> {
    let (severity, msg) = if let Some(m) = rest.strip_prefix("WEAK WARNING: ") {
        (Severity3::WeakWarning, m)
    } else if let Some(m) = rest.strip_prefix("WARNING: ") {
        (Severity3::Warning, m)
    } else {
        (Severity3::Error, rest.strip_prefix("ERROR: ")?)
    };
    Some((severity, msg.trim_end().to_string()))
}

/// `project.yaml:2:3 (shared)` or `project.yaml` (no range) →
/// (file, 0-based line, 0-based column). The optional ` (<module>)` suffix is
/// dropped. `\\` in paths is normalized to `/`.
fn parse_location(loc: &str) -> (Option<String>, Option<u32>, Option<u32>) {
    let body = loc.split(" (").next().unwrap_or(loc).trim_end();
    if body.is_empty() {
        return (None, None, None);
    }
    let path_part = match body.rsplit_once(':') {
        // `path:line:col` — but a path that itself contains a colon (absolute
        // Windows path) must survive: split from the right and require both
        // trailing numbers, otherwise treat the whole body as a bare path.
        Some((head, tail))
            if let Some((mid, line_str)) = head.rsplit_once(':')
            && let (Ok(line_no), Ok(col)) = (line_str.parse::<u32>(), tail.parse::<u32>()) =>
        {
            return (
                Some(mid.replace('\\', "/")),
                Some(line_no.saturating_sub(1)),
                Some(col.saturating_sub(1)),
            );
        }
        _ => body,
    };
    // Path without a range (FileBuildProblemSource without span).
    (Some(path_part.replace('\\', "/")), None, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- fixtures copied from ground-truth-cli.md (0.15.0 real output on
    // dsm_mobile) + the exact renderer format of RichTerminalProblemReporter
    // (boxed shape, 1-based locations, `│` gutters) ----

    /// show modules on dsm_mobile: a WEAK WARNING pointing at project.yaml:2:3
    /// (message text = official, ProjectFileTest.kt:96).
    fn fixture_show_modules() -> String {
        [
            "    ╭─ WEAK WARNING: It is recommended to sort the `modules` list alphabetically.",
            "    │ This reduces the chance of Git conflicts and makes it easier to visually",
            "    │ locate a module in the list.",
            "    │ → project.yaml:2:3",
            "    │",
            "  2 │   - //androidApp",
            "    │    ⌄",
            "    ╰─",
            "    ╭─ WARNING: Signing is enabled but the `keystore.properties` file doesn't exist",
            "    │ → androidApp\\module.yaml:23:14 (androidApp)",
            "    │",
            " 23 │ signing:",
            "    │     ⌃",
            "    ╰─",
            "Name            Type         Short description",
            "androidApp      android/app  ",
            "shared          kmp/lib      ",
        ]
        .join("\n")
    }

    /// `kotlin show checks -m nonexistent` (exit 1): a global ERROR line.
    fn fixture_global_error() -> String {
        "ERROR: Couldn't find module(s) named: nonexistent\n".to_string()
    }

    #[test]
    fn parses_weak_warning_with_range_and_wrapped_message() {
        let (out, skipped) = forward_diagnostics_with_skipped(&fixture_show_modules());
        assert_eq!(out.len(), 2);
        let w = &out[0];
        assert_eq!(w.severity, Severity3::WeakWarning);
        assert_eq!(
            w.message,
            "It is recommended to sort the `modules` list alphabetically. This reduces the chance of Git conflicts and makes it easier to visually locate a module in the list."
        );
        assert_eq!(w.file.as_deref(), Some("project.yaml"));
        // CLI 1-based 2:3 → 0-based (1, 2).
        assert_eq!(w.line, Some(1));
        assert_eq!(w.column, Some(2));
        // Table rows after the boxes are not diagnostics; box-internal
        // structural lines (echoed source, carets, gutters) are consumed
        // with their box and never counted.
        assert_eq!(skipped, 3, "the three trailing table rows");
    }

    #[test]
    fn parses_warning_with_module_suffix_and_windows_path() {
        let (out, _) = forward_diagnostics_with_skipped(&fixture_show_modules());
        let w = &out[1];
        assert_eq!(w.severity, Severity3::Warning);
        assert_eq!(w.file.as_deref(), Some("androidApp/module.yaml"));
        assert_eq!(w.line, Some(22));
        assert_eq!(w.column, Some(13));
    }

    #[test]
    fn parses_global_error_without_file() {
        let out = forward_diagnostics(&fixture_global_error());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].severity, Severity3::Error);
        assert_eq!(out[0].message, "Couldn't find module(s) named: nonexistent");
        assert_eq!(out[0].file, None);
        assert_eq!(out[0].line, None);
    }

    #[test]
    fn file_problem_without_range_has_no_line() {
        let text = concat!(
            "    ╭─ WARNING: Glob pattern doesn't match any Kotlin module directory\n",
            "    │ → project.yaml\n",
        );
        let out = forward_diagnostics(text);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].file.as_deref(), Some("project.yaml"));
        assert_eq!(out[0].line, None);
        assert_eq!(out[0].column, None);
    }

    #[test]
    fn unknown_format_is_dropped_and_counted_not_crash() {
        let text = "just some random text\n[WARN] alien future format\nName Type\n";
        let (out, skipped) = forward_diagnostics_with_skipped(text);
        assert!(out.is_empty());
        assert_eq!(skipped, 3);
        assert!(forward_diagnostics("").is_empty());
    }

    #[test]
    fn recognized_diagnostic_amid_unknown_noise_still_parses() {
        let text = "┌ build output noise ┐\nERROR: Couldn't find module(s) named: x\nmore noise\n";
        let (out, skipped) = forward_diagnostics_with_skipped(text);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].message, "Couldn't find module(s) named: x");
        assert_eq!(skipped, 2);
    }

    #[test]
    fn forward_for_command_matches_command_independent_parse() {
        let f = fixture_global_error();
        assert_eq!(forward_for_command("show checks", &f), forward_diagnostics(&f));
        assert_eq!(forward_for_command("build", &f).len(), 1);
    }
}
