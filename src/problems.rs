//! `kotlin build` diagnostic output → editor diagnostics (Task 7).
//!
//! Format anchor: **CLI 0.14.1, captured on this machine** (2026-12-15, real
//! runs against a deliberately broken fixture project). The 0.14.1 CLI has NO
//! `kotlin show problems` subcommand (`kotlin show problems` prints
//! "Error: no such subcommand problems"); the real diagnostics source is the
//! `kotlin build` console output, so the `show-problems` command runs `kotlin
//! build` and parses that. Boxed diagnostic shape:
//!
//! ```text
//!     ╭─ ERROR: <message>
//!     │ → <rel\path>:<line>:<col> (<module>)
//!     │
//!   N │ <echoed source line>
//!     │    <caret>
//!     ╰─
//! ```
//!
//! The trailing summary line `ERROR: Task ':…:compileJvm' failed: …` is NOT a
//! diagnostic (it does not start with `╭─ `) and must never be parsed as one.
//! Unknown output (future CLI versions, other tools) → empty vector; the
//! command layer then notifies instead of publishing garbage.

use openidea_plugin::{Diagnostic, Position, Range, Severity};

/// One parsed problem: the file path exactly as the CLI printed it (relative
/// to the project root, `\\` normalized to `/`) plus its editor diagnostic.
pub struct Problem {
    pub path: String,
    pub diagnostic: Diagnostic,
}

/// True when `text` looks like 0.14.1 build output we know how to interpret.
/// Guards the version-drift review focus: an unrecognized format is reported
/// as "unparseable" rather than silently producing no diagnostics.
pub fn output_recognized(text: &str) -> bool {
    text.contains("╭─ ERROR: ")
        || text.contains("╭─ WARNING: ")
        || text.contains("Build successful")
        || text.contains("Kotlin compilation failed")
}

/// Parses every boxed problem in the CLI output into (path, Diagnostic).
///
/// Ranges are 0-based LSP coordinates: the CLI prints 1-based `line:col`, and
/// the range extends to the end of the echoed source line (UTF-16 length).
pub fn parse_problems_output(text: &str) -> Vec<(String, Diagnostic)> {
    parse_problems(text)
        .into_iter()
        .map(|p| (p.path, p.diagnostic))
        .collect()
}

/// Full parse retaining the separate path field (used by the command layer).
pub fn parse_problems(text: &str) -> Vec<Problem> {
    let mut out = Vec::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let Some((severity, message)) = boxed_header(line) else {
            continue;
        };
        let Some(loc_line) = lines.next() else { break };
        let Some((path, start)) = location_line(loc_line) else {
            continue;
        };
        // `    │` separator, then `  N │ <echoed source line>`; the echoed
        // text gives the diagnostic's end column. Fall back to 1 character.
        let _ = lines.next();
        let echoed_len = lines.next().and_then(echoed_line_len);
        let end_col = start.character + echoed_len.unwrap_or(1);
        out.push(Problem {
            path,
            diagnostic: Diagnostic::new(
                Range {
                    start,
                    end: Position::new(start.line, end_col),
                },
                severity,
                message,
            )
            .code("kotlin-build"),
        });
    }
    out
}

/// `  5 │     old()` → the UTF-16 length of `    old()` (text after `│ `).
fn echoed_line_len(line: &str) -> Option<u32> {
    let text = line.split_once("│ ")?.1;
    Some(text.encode_utf16().count() as u32)
}

/// `    ╭─ ERROR: msg` / `    ╭─ WARNING: msg` → (Severity, message).
fn boxed_header(line: &str) -> Option<(Severity, String)> {
    let rest = line.trim_start().strip_prefix("╭─ ")?;
    match rest.strip_prefix("ERROR: ") {
        Some(msg) => Some((Severity::Error, msg.trim_end().to_string())),
        None => rest
            .strip_prefix("WARNING: ")
            .map(|msg| (Severity::Warning, msg.trim_end().to_string())),
    }
}

/// `    │ → src\main.kt:5:5 (probe)` → (path, 0-based start position).
fn location_line(line: &str) -> Option<(String, Position)> {
    let body = line.trim_start().strip_prefix("│ → ")?;
    let (loc, _module) = body.rsplit_once(" (")?;
    // Path first, then 1-based line:col — split from the right so a path
    // that itself contains a colon (absolute Windows path) survives.
    let mut parts = loc.rsplitn(3, ':');
    let col: u32 = parts.next()?.parse().ok()?;
    let line_no: u32 = parts.next()?.parse().ok()?;
    let path_part = parts.next()?;
    let path = path_part.replace('\\', "/");
    if path.is_empty() {
        return None;
    }
    Some((
        path,
        Position::new(line_no.saturating_sub(1), col.saturating_sub(1)),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CLI 0.14.1 real output: one warning run + one two-error run, captured
    /// verbatim on this machine (see module docs; fixture = real CLI bytes).
    fn fixture() -> String {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/problems-output-0.14.1.txt"
        );
        std::fs::read_to_string(path).expect("fixture readable")
    }

    #[test]
    fn parses_error_and_warning_lines() {
        let problems = parse_problems(&fixture());
        assert_eq!(problems.len(), 3, "1 warning + 2 errors");

        let (w, e1, e2) = (&problems[0], &problems[1], &problems[2]);

        assert_eq!(w.path, "src/main.kt");
        assert_eq!(w.diagnostic.severity, Severity::Warning);
        assert!(w.diagnostic.message.contains("is deprecated"));
        // CLI 1-based 5:5 → 0-based line 4, col 4.
        assert_eq!(w.diagnostic.range.start.line, 4);
        assert_eq!(w.diagnostic.range.start.character, 4);

        assert_eq!(e1.path, "src/main.kt");
        assert_eq!(e1.diagnostic.severity, Severity::Error);
        assert!(e1.diagnostic.message.contains("Initializer type mismatch"));
        assert_eq!(e1.diagnostic.range.start.line, 1);
        assert_eq!(e1.diagnostic.range.start.character, 15);

        assert_eq!(e2.path, "src/main.kt");
        assert_eq!(e2.diagnostic.severity, Severity::Error);
        assert!(e2.diagnostic.message.contains("Unresolved reference"));
        assert_eq!(e2.diagnostic.range.start.line, 2);
        assert_eq!(e2.diagnostic.range.start.character, 4);

        // End extends over the echoed source line (`val x: Int = …` etc.).
        assert!(e1.diagnostic.range.end.character > e1.diagnostic.range.start.character);
        for p in problems.iter() {
            assert_eq!(p.diagnostic.code.as_deref(), Some("kotlin-build"));
        }
    }

    #[test]
    fn summary_line_is_not_a_diagnostic() {
        // Only the summary line: the parser must not treat it as a problem.
        let text = "ERROR: Task ':probe:compileJvm' failed: Kotlin compilation failed with 2 errors (see above)\n";
        assert!(parse_problems(text).is_empty());
    }

    #[test]
    fn unknown_format_yields_empty() {
        assert!(parse_problems_output("just some random text\nno boxes here\n").is_empty());
        assert!(parse_problems_output("").is_empty());
        assert!(!output_recognized("just some random text"));
        assert!(output_recognized(&fixture()));
    }

    #[test]
    fn recognized_clean_build() {
        assert!(output_recognized(
            "✓ Compilation successful for 'probe' [jvm]\nBuild successful\n"
        ));
    }
}
