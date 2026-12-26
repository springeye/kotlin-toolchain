//! Before-commit check (`[[contributes.commitChecks]]`, host API 1.3).
//!
//! The host lists the declared check in Commit Options (on by default) and
//! calls the plugin's `commit-checker` export when the user commits. This
//! check runs the Kotlin Toolchain CLI `kotlin check` for the whole project in
//! the project root and reports the CLI's errors as commit problems (with
//! `file:line:col` locations when the output carries them).
//!
//! Host contract (crates/ide-plugin/src/commit.rs, crates/ide-host/src/plugins/
//! ui_points.rs:2291, mod.rs:2772):
//! - the manifest declaration needs `wasm` and the `vcs.read` capability;
//! - problems (and a check that fails, times out or is cancelled) stop the
//!   commit until the user changes it or chooses **Commit Anyway** — there is
//!   no warning-only severity for plugin checks, and no per-file trigger filter;
//! - the call starts with the normal 5 s budget, and `host::begin_task` raises
//!   it to 60 s; `Task::report` / `is_cancelled` renew that 60 s window, so
//!   the check streams output, reports progress and checks cancellation in a
//!   loop instead of one blocking `run_command` call.
//!
//! Non-Kotlin-Toolchain projects (no `project.yaml` and no root `module.yaml`)
//! pass without running the CLI, so installing the plugin elsewhere does not
//! make every unrelated commit fail.

use openidea_plugin::commit::{CommitChecks, CommitProblem};
use openidea_plugin::host;
use openidea_plugin::{CommitDraft, Error, Invocation, Location, Position, Range, Severity};
use std::time::{Duration, Instant};

/// Declared `[[contributes.commitChecks]]` id (must match `plugin.toml`).
pub const CHECK_ID: &str = "kotlin-check";
/// Task title shown in the IDE's background tasks while the CLI runs.
pub const TASK_TITLE: &str = "Kotlin Toolchain: running kotlin check";

/// Wait between output reads; each report / cancellation check also renews
/// the host's 60 s background budget.
const POLL_MS: u32 = 500;
/// Overall wall-clock limit of one check. The task keeps renewing the host's
/// 60 s window while the CLI runs, so this is the bound that stops a stuck
/// check instead of waiting forever.
const CHECK_TIMEOUT: Duration = Duration::from_secs(600);
const CHECK_TIMEOUT_LABEL: &str = "10 minutes";
/// Cap for the captured stdout and stderr (each) fed to the parser.
const MAX_OUTPUT_BYTES: usize = 1 << 20;
/// The host keeps at most 50 problems per check.
const MAX_PROBLEMS: usize = 50;
/// Longest problem text kept; the host clips at 4096 bytes.
const MAX_MESSAGE_CHARS: usize = 2000;

impl CommitChecks for crate::Main {
    fn check(
        &mut self,
        check: &str,
        _draft: &CommitDraft,
        ctx: &Invocation,
    ) -> Result<Vec<CommitProblem>, Error> {
        run(check, ctx)
    }
}

/// One before-commit check run, before it is turned into problems.
#[derive(Debug, PartialEq, Eq)]
enum CheckOutcome {
    Passed,
    Failed {
        code: i32,
        stdout: String,
        stderr: String,
    },
    Cancelled,
    TimedOut,
    SpawnFailed(String),
    OutputFailed(String),
}

/// Runs the declared check `check` in the invoking window's project.
fn run(check: &str, ctx: &Invocation) -> Result<Vec<CommitProblem>, Error> {
    if check != CHECK_ID {
        return Err(Error::NotFound(format!("unknown commit check: {check}")));
    }
    let project = ctx
        .project()
        .ok_or_else(|| Error::Failed("kotlin check needs an open project window".into()))?;
    if !crate::projectstructure::is_toolchain_project(&project) {
        return Ok(Vec::new());
    }
    let root = project
        .root()
        .map_err(|e| Error::Failed(format!("reading the project root: {e}")))?;

    let task = host::begin_task(TASK_TITLE, true);
    task.report(0, None, Some("Running kotlin check"));

    let cmd = crate::cli::kotlin_host_command(&["check"]);
    let child = match host::start_stream(&cmd, Some(&project), None) {
        Ok(child) => child,
        Err(e) => {
            task.report(1, Some(1), Some("failed"));
            return outcome_problems(CheckOutcome::SpawnFailed(e.to_string()), &root);
        }
    };

    let started = Instant::now();
    let mut stdout = String::new();
    let mut stderr = String::new();
    let mut exit_code: Option<i32> = None;
    let mut cancelled = false;
    let mut timed_out = false;
    let mut output_error: Option<String> = None;

    loop {
        if task.is_cancelled() {
            let _ = child.kill();
            cancelled = true;
            break;
        }
        if started.elapsed() >= CHECK_TIMEOUT {
            let _ = child.kill();
            timed_out = true;
            break;
        }
        match child.wait(POLL_MS) {
            Ok(chunk) => {
                append_capped(&mut stdout, &chunk.stdout);
                append_capped(&mut stderr, &chunk.stderr);
                if let Some(code) = chunk.status {
                    exit_code = Some(code);
                    break;
                }
            }
            Err(e) => {
                if task.is_cancelled() || matches!(e, Error::Cancelled) {
                    let _ = child.kill();
                    cancelled = true;
                } else {
                    let _ = child.kill();
                    output_error = Some(e.to_string());
                }
                break;
            }
        }
        // Reporting also renews the host's background budget for this call.
        task.report(0, None, Some("Running kotlin check"));
    }

    let outcome = if cancelled {
        CheckOutcome::Cancelled
    } else if timed_out {
        CheckOutcome::TimedOut
    } else if let Some(reason) = output_error {
        CheckOutcome::OutputFailed(reason)
    } else if let Some(code) = exit_code {
        if code == 0 {
            CheckOutcome::Passed
        } else {
            CheckOutcome::Failed {
                code,
                stdout,
                stderr,
            }
        }
    } else {
        CheckOutcome::OutputFailed("the process ended without an exit status".into())
    };

    let status = match &outcome {
        CheckOutcome::Passed => "done",
        CheckOutcome::Cancelled => "cancelled",
        CheckOutcome::TimedOut => "timed out",
        CheckOutcome::Failed { .. }
        | CheckOutcome::SpawnFailed(_)
        | CheckOutcome::OutputFailed(_) => "failed",
    };
    task.report(1, Some(1), Some(status));

    outcome_problems(outcome, &root)
}

/// Maps a finished run to commit problems (or an error the host shows as
/// "The check could not run: …").
fn outcome_problems(outcome: CheckOutcome, root: &str) -> Result<Vec<CommitProblem>, Error> {
    match outcome {
        CheckOutcome::Passed => Ok(Vec::new()),
        CheckOutcome::Cancelled => Ok(vec![CommitProblem::new(
            "kotlin check was cancelled before it finished; the commit was not checked.",
        )]),
        CheckOutcome::TimedOut => Ok(vec![CommitProblem::new(format!(
            "kotlin check was still running after {CHECK_TIMEOUT_LABEL} and was stopped; \
             the commit was not checked."
        ))]),
        CheckOutcome::SpawnFailed(reason) => Err(Error::Failed(format!(
            "could not start `kotlin check`: {reason}"
        ))),
        CheckOutcome::OutputFailed(reason) => Err(Error::Failed(format!(
            "could not read `kotlin check` output: {reason}"
        ))),
        CheckOutcome::Failed {
            code,
            stdout,
            stderr,
        } => Ok(failure_problems(code, &stdout, &stderr, root)),
    }
}

/// Turns a nonzero `kotlin check` exit into problems: boxed CLI diagnostics
/// first (their messages and exact locations), then plain `path:line:col`
/// error lines, and finally a summary carrying the tail of the output so a
/// failure is never silent.
fn failure_problems(code: i32, stdout: &str, stderr: &str, root: &str) -> Vec<CommitProblem> {
    let mut combined = String::new();
    if !stdout.trim().is_empty() {
        combined.push_str(stdout);
    }
    if !stderr.trim().is_empty() {
        if !combined.is_empty() && !combined.ends_with('\n') {
            combined.push('\n');
        }
        combined.push_str(stderr);
    }

    let mut out: Vec<CommitProblem> = crate::problems::parse_problems(&combined)
        .into_iter()
        .filter(|p| p.diagnostic.severity == Severity::Error)
        .map(|p| {
            let start = p.diagnostic.range.start;
            let at = Position::new(start.line, start.character);
            let location = Location {
                path: resolve_problem_path(root, &p.path),
                range: Range::new(at, p.diagnostic.range.end),
            };
            CommitProblem::new(clip_chars(p.diagnostic.message.trim(), MAX_MESSAGE_CHARS))
                .at(location)
        })
        .take(MAX_PROBLEMS)
        .collect();

    if out.is_empty() {
        for line in combined.lines() {
            if let Some(problem) = line_problem(line, root) {
                out.push(problem);
                if out.len() >= MAX_PROBLEMS {
                    break;
                }
            }
        }
    }

    if out.is_empty() {
        out.push(CommitProblem::new(failure_summary(code, &combined)));
    }
    out
}

/// One `path:line:col` line (the console link shape) as a problem with a
/// clickable location. Box-drawing lines of boxed diagnostics are skipped here
/// so a warning box's location line is not reported as a plain error line.
fn line_problem(line: &str, root: &str) -> Option<CommitProblem> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.contains(['│', '╭', '╰', '├', '└', '┌']) {
        return None;
    }
    for raw in trimmed.split_whitespace() {
        let tok = raw
            .trim_start_matches(['(', '[', '{', '<', '"', '\''])
            .trim_end_matches([')', ']', '}', '>', '"', '\'', ',', ';', '.', ':']);
        if tok.contains("://") {
            continue;
        }
        let Some(loc) = crate::console_view::parse_location_arg(tok) else {
            continue;
        };
        if loc.line == 0 || loc.column == 0 {
            continue;
        }
        let at = Position::new(loc.line - 1, loc.column - 1);
        let location = Location {
            path: resolve_problem_path(root, &loc.path),
            range: Range::new(at, at),
        };
        return Some(CommitProblem::new(clip_chars(trimmed, MAX_MESSAGE_CHARS)).at(location));
    }
    None
}

/// Summary fallback when the failure output has no recognizable diagnostic or
/// location line: the exit code plus the last few non-empty output lines.
fn failure_summary(code: i32, output: &str) -> String {
    const TAIL_LINES: usize = 12;
    let lines: Vec<&str> = output
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty())
        .collect();
    let mut msg = format!("kotlin check failed (exit code {code})");
    if lines.is_empty() {
        msg.push_str(" with no output.");
    } else {
        msg.push_str(":\n");
        msg.push_str(&lines[lines.len().saturating_sub(TAIL_LINES)..].join("\n"));
    }
    clip_chars(&msg, MAX_MESSAGE_CHARS)
}

/// Joins CLI-printed relative paths with the project root; absolute paths
/// (POSIX or Windows drive) are kept as printed with `/` separators.
fn resolve_problem_path(root: &str, path: &str) -> String {
    let p = path.replace('\\', "/");
    if p.starts_with('/') || p.as_bytes().get(1) == Some(&b':') {
        return p;
    }
    let root = root.replace('\\', "/");
    format!(
        "{}/{}",
        root.trim_end_matches('/'),
        p.trim_start_matches("./")
    )
}

/// Appends `src` until `dst` reaches [`MAX_OUTPUT_BYTES`], keeping UTF-8
/// character boundaries.
fn append_capped(dst: &mut String, src: &str) {
    let remaining = MAX_OUTPUT_BYTES.saturating_sub(dst.len());
    if remaining == 0 {
        return;
    }
    if src.len() <= remaining {
        dst.push_str(src);
        return;
    }
    let mut cut = remaining;
    while cut > 0 && !src.is_char_boundary(cut) {
        cut -= 1;
    }
    dst.push_str(&src[..cut]);
}

fn clip_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Main;
    use openidea_plugin::mock::MockHost;

    fn draft() -> CommitDraft {
        CommitDraft {
            revision: 1,
            message: "feat: test".into(),
            amend: false,
            changes: Vec::new(),
        }
    }

    #[test]
    fn passed_outcome_reports_no_problems() {
        let problems = outcome_problems(CheckOutcome::Passed, "/proj").unwrap();
        assert!(problems.is_empty());
    }

    #[test]
    fn cancelled_and_timed_out_outcomes_are_visible() {
        let cancelled = outcome_problems(CheckOutcome::Cancelled, "/proj").unwrap();
        assert_eq!(cancelled.len(), 1);
        assert!(cancelled[0].message.contains("cancelled"));
        assert!(cancelled[0].location.is_none());

        let timed_out = outcome_problems(CheckOutcome::TimedOut, "/proj").unwrap();
        assert_eq!(timed_out.len(), 1);
        assert!(timed_out[0].message.contains(CHECK_TIMEOUT_LABEL));
        assert!(timed_out[0].message.contains("was stopped"));
        assert!(timed_out[0].message.contains("was not checked"));
        assert!(timed_out[0].location.is_none());
    }

    #[test]
    fn spawn_and_read_errors_explain_why_the_check_could_not_run() {
        let spawn = outcome_problems(CheckOutcome::SpawnFailed("denied".into()), "/proj")
            .unwrap_err()
            .to_string();
        assert!(spawn.contains("could not start `kotlin check`"));
        assert!(spawn.contains("denied"));

        let read = outcome_problems(CheckOutcome::OutputFailed("broken pipe".into()), "/proj")
            .unwrap_err()
            .to_string();
        assert!(read.contains("could not read `kotlin check` output"));
        assert!(read.contains("broken pipe"));
    }

    #[test]
    fn boxed_cli_diagnostics_become_located_problems() {
        let fixture = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/problems-output-0.14.1.txt"
        ))
        .unwrap();
        let problems = failure_problems(1, &fixture, "", "/proj");
        assert_eq!(
            problems.len(),
            2,
            "the warning box is not a failure problem"
        );
        let first = &problems[0];
        assert!(first.message.contains("Initializer type mismatch"));
        let loc = first.location.as_ref().expect("boxed location");
        assert_eq!(loc.path, "/proj/src/main.kt");
        assert_eq!(loc.range.start.line, 1, "CLI 1-based line 2 -> 0-based 1");
        assert_eq!(loc.range.start.character, 15);
        let second = &problems[1];
        assert!(second.message.contains("Unresolved reference"));
        let loc = second.location.as_ref().unwrap();
        assert_eq!(loc.range.start.line, 2);
        assert_eq!(loc.range.start.character, 4);
    }

    #[test]
    fn plain_file_line_col_lines_become_located_problems() {
        let stderr = "src/main.kt:12:5: error: unresolved reference 'x'\n\
                      warning: something without a location\n\
                      C:\\proj\\lib\\Util.kt:3:1: error: cannot compile\n";
        let problems = failure_problems(1, "", stderr, "/proj");
        assert_eq!(problems.len(), 2);

        assert!(problems[0].message.contains("src/main.kt:12:5"));
        assert!(problems[0].message.contains("unresolved reference"));
        let loc = problems[0].location.as_ref().unwrap();
        assert_eq!(loc.path, "/proj/src/main.kt");
        assert_eq!(loc.range.start.line, 11);
        assert_eq!(loc.range.start.character, 4);

        // Windows absolute paths stay absolute; backslashes become `/`.
        let loc = problems[1].location.as_ref().unwrap();
        assert_eq!(loc.path, "C:/proj/lib/Util.kt");
        assert_eq!(loc.range.start.line, 2);
        assert_eq!(loc.range.start.character, 0);
    }

    #[test]
    fn unparseable_failure_falls_back_to_exit_code_and_output_tail() {
        let problems = failure_fail(2, "step 1\nFAILURE: something broke\n\n");
        assert_eq!(problems.len(), 1);
        assert!(problems[0].message.contains("exit code 2"));
        assert!(problems[0].message.contains("FAILURE: something broke"));
        assert!(problems[0].location.is_none());

        let empty = failure_fail(3, "");
        assert!(empty[0].message.contains("exit code 3"));
        assert!(empty[0].message.contains("no output"));
    }

    fn failure_fail(code: i32, stdout: &str) -> Vec<CommitProblem> {
        failure_problems(code, stdout, "", "/proj")
    }

    #[test]
    fn box_location_lines_are_not_reported_as_plain_lines() {
        // Exit nonzero with only a warning box: the box's location line must
        // not be picked up by the plain path:line:col scanner.
        let warning = "    ╭─ WARNING: deprecated\n    │ → src\\main.kt:5:5 (app)\n    ╰─\n";
        let problems = failure_problems(1, warning, "", "/proj");
        assert_eq!(problems.len(), 1);
        assert!(problems[0].message.contains("exit code 1"));
        assert!(problems[0].location.is_none());
    }

    #[test]
    fn check_runs_kotlin_check_in_a_toolchain_project() {
        let mock =
            MockHost::install().with_capabilities(&["project.read", "process:kotlin", "vcs.read"]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        let mut m = Main::default();
        let problems = m.check(CHECK_ID, &draft(), &mock.invocation()).unwrap();
        assert!(problems.is_empty());

        let tasks = mock.tasks();
        assert_eq!(tasks.len(), 1, "one cancellable background task");
        assert_eq!(tasks[0].title, TASK_TITLE);
        assert!(tasks[0].ended, "task handle dropped when the check ends");
        assert!(tasks[0].reports.len() >= 2, "progress and final report");
        assert_eq!(
            tasks[0].reports[0].2.as_deref(),
            Some("Running kotlin check")
        );
        let last = tasks[0].reports.last().unwrap();
        assert_eq!((last.0, last.1), (1, Some(1)));
        assert_eq!(last.2.as_deref(), Some("done"));
    }

    #[test]
    fn check_is_skipped_outside_kotlin_toolchain_projects() {
        let mock =
            MockHost::install().with_capabilities(&["project.read", "process:kotlin", "vcs.read"]);
        mock.set_project_root(Some("/other"));
        let mut m = Main::default();
        let problems = m.check(CHECK_ID, &draft(), &mock.invocation()).unwrap();
        assert!(problems.is_empty());
        assert!(mock.tasks().is_empty(), "the CLI is not started");
    }

    #[test]
    fn unknown_check_id_and_missing_project_are_errors() {
        let mock =
            MockHost::install().with_capabilities(&["project.read", "process:kotlin", "vcs.read"]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        let mut m = Main::default();
        let err = m
            .check("other", &draft(), &mock.invocation())
            .unwrap_err()
            .to_string();
        assert!(err.contains("unknown commit check"), "{err}");

        mock.set_project_root(None);
        let err = m
            .check(CHECK_ID, &draft(), &mock.invocation())
            .unwrap_err()
            .to_string();
        assert!(err.contains("project"), "{err}");
    }

    #[test]
    fn manifest_declares_commit_check_and_vcs_read() {
        let manifest = include_str!("../plugin.toml");
        let start = manifest
            .find("[[contributes.commitChecks]]")
            .expect("plugin.toml declares the commitChecks contribution");
        let block = &manifest[start..];
        assert!(block.contains(&format!("id = \"{CHECK_ID}\"")));
        assert!(block.contains("title = \"Kotlin Toolchain: kotlin check\""));
        let required_line = manifest
            .lines()
            .find(|l| l.trim_start().starts_with("required = ["))
            .expect("plugin.toml declares required capabilities");
        assert!(
            required_line.contains("\"vcs.read\""),
            "commitChecks needs the vcs.read capability: {required_line}"
        );
    }
}
