//! `kotlin test` output parsing into incremental test-tree events (Task 6).
//!
//! Anchored to Kotlin Toolchain CLI 0.14.1 output (real samples in
//! `docs/fixtures/kotlin-test/`). Two input formats are recognised:
//!
//! - **teamcity** (preferred; the test configuration appends
//!   `--format=teamcity` so the CLI streams machine-readable
//!   `##teamcity[...]` events): `testSuiteStarted`, `testStarted`,
//!   `testFailed` (arrives *before* `testFinished`), `testFinished`
//!   (carries `duration`). Non-ASCII text is `|0x6b64`-style escaped and
//!   `|[` `|]` `|'` `|"` `|n` `|r` are TeamCity escapes.
//!
//! - **pretty** (default human format, kept as a fallback so the parser
//!   also works when the format flag is dropped): `Started <Suite>` /
//!   `Started <test>()` / `Passed|Failed <test>()` / `=> Exception: ...`
//!   detail block / `Completed <Suite>`.
//!
//! Malformed or drifted lines never fail the whole tree: recognised events
//! are salvaged where possible, missing parent suites / test starts are
//! synthesised so every emitted event is valid for the host, and a visible
//! warning node ("Test output parsing warning - results may be incomplete")
//! carries the details of what could not be parsed. Pure unknown output
//! (build noise before the test stream) still yields no events and no warning.
//!
//! `feed` keeps an unterminated trailing line in the buffer and replays it
//! with the next chunk (cross-chunk residual lines).
//!
//! **Format-drift risk:** the parser is anchored to the captured fixtures in
//! `docs/fixtures/kotlin-test/` (CLI 0.14.1: default pretty output and
//! `--format=teamcity`). Both the TeamCity attribute names
//! (`testSuiteStarted`/`testStarted`/`testFailed`/`testFinished`,
//! `locationHint`, `message`, `duration`) and the pretty wording
//! (`Started`/`Passed`/`Failed`/`Completed`, `=> Exception:` blocks) are the
//! CLI's current output contract. If a future CLI changes that formatting,
//! update the fixtures and re-anchor these matches; drift now degrades to a
//! visible partial tree plus warning node instead of a silent empty tree.

use openidea_plugin::{
    Location, PluginTestEvent, Position, Range, TestFailed, TestOutput, TestPassed, TestSkipped,
    TestStart,
};
use std::collections::{HashMap, HashSet};

/// Reserved id/name of the synthetic test-tree node that surfaces parsing
/// problems (malformed lines, repaired/orphaned events).
const WARNING_ID: &str = "kotlin-toolchain:testparse-warning";
const WARNING_NAME: &str = "Test output parsing warning - results may be incomplete";
const WARNING_REASON: &str =
    "Some test output could not be parsed. Tests shown below may be incomplete or inaccurate.";
/// Maximum detail lines under the warning node (keeps the tree small).
const MAX_WARNING_LINES: usize = 10;
/// Maximum characters of one warning detail line.
const MAX_WARNING_TEXT: usize = 200;

/// Standard TeamCity messages the test-tree builder does not consume.
/// They are expected in normal output and must not raise a warning.
const TC_IGNORED: &[&str] = &[
    "flowStarted",
    "flowFinished",
    "testSuiteFinished",
    "testStdOut",
    "testStdErr",
    "testIgnored",
    "progressMessage",
    "message",
    "blockOpened",
    "blockClosed",
    "compilationStarted",
    "compilationFinished",
    "buildProblem",
    "buildStatus",
    "buildNumber",
    "buildStatisticValue",
    "testMetadata",
    "publishArtifacts",
];

/// Incremental parser for one test configuration's stdout stream.
pub struct TestOutputParser {
    /// Unterminated trailing line carried over between `feed` calls.
    buf: String,
    /// teamcity puts locationHint on testStarted; keep it for testFinished.
    tc_locations: HashMap<String, Location>,
    /// Current pretty-format suite name (`Started <Suite>` … `Completed`).
    suite: Option<String>,
    /// teamcity: `testFailed` seen but `testFinished` not yet (name → message).
    tc_failures: HashMap<String, String>,
    /// teamcity suites already announced (avoids duplicate synthetic suite
    /// starts while guaranteeing every test's parent exists).
    tc_suites: HashSet<String>,
    /// teamcity tests already started.
    tc_started: HashSet<String>,
    /// teamcity tests already finished (detects late `testFailed`).
    tc_finished: HashSet<String>,
    /// pretty: `Failed name()` seen but the detail block not yet ended
    /// (name → message, derived location, parent suite).
    pretty_failures: HashMap<String, (String, Option<Location>, Option<String>)>,
    /// pretty tests already started (so orphan results get a synthetic start).
    pretty_started: HashSet<String>,
    /// 1-based line counter used in warning details.
    line_no: usize,
    /// Whether the synthetic warning node has been emitted.
    warning_emitted: bool,
    /// Detail lines already attached to the warning node.
    warning_lines: usize,
    /// Whether the "more issues omitted" line was emitted.
    warning_overflow: bool,
    /// Total parsing issues seen.
    issues: usize,
}

impl Default for TestOutputParser {
    fn default() -> Self {
        Self::new()
    }
}

/// Builds a 0-based single-line range at `line0`.
fn range_at(line0: u32) -> Range {
    Range {
        start: Position::new(line0, 0),
        end: Position::new(line0, 0),
    }
}

/// Location from a TeamCity `locationHint` (kept verbatim as the path so the
/// host can resolve or display it; range is empty).
fn hint_location(hint: &str) -> Location {
    Location {
        path: hint.to_string(),
        range: range_at(0),
    }
}

/// Location derived from a pretty stack-frame line
/// `at <fqcn>.<method>(<file>:<line>)` — 0-based line, first column.
fn frame_location(frame: &str) -> Option<Location> {
    let open = frame.rfind('(')?;
    let inner = &frame[open + 1..frame.len().saturating_sub(1)];
    let (file, line) = inner.rsplit_once(':')?;
    let line: u32 = line.trim().parse().ok()?;
    Some(Location {
        path: file.trim().to_string(),
        range: range_at(line.saturating_sub(1)),
    })
}

/// TeamCity escape decoding: `|'` `|"` `|[` `|]` `|n` `|r` and
/// `|uXXXX` / `|0xXXXX` code-point escapes (`|0x6b64` → 一, per 0.14.1).
fn tc_unescape(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '|'
            && let Some(&c) = chars.get(i + 1)
        {
            match c {
                '\'' | '"' | '[' | ']' | 'r' | 'n' => {
                    out.push(match c {
                        'n' => '\n',
                        'r' => '\r',
                        other => other,
                    });
                    i += 2;
                    continue;
                }
                'u' | '0' if chars.get(i + 2) == Some(&'x') || c == 'u' => {
                    // |uXXXX or |0xXXXX → code point
                    let (start, len) = if c == 'u' { (i + 2, 4) } else { (i + 3, 4) };
                    let hex: String = chars
                        .get(start..start + len)
                        .map(|cs| cs.iter().collect())
                        .unwrap_or_default();
                    if let Ok(cp) = u32::from_str_radix(&hex, 16)
                        && let Some(ch) = char::from_u32(cp)
                    {
                        out.push(ch);
                        i = start + len;
                        continue;
                    }
                }
                _ => {}
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Parses `name='value' key='value' ...` attribute pairs after the message
/// keyword, honouring `|`-escapes inside quoted values. Tolerates single or
/// double quotes, unquoted values, unterminated values and stray tokens;
/// returns `(attributes, malformed)` so callers can salvage the line and
/// still surface the format problem. Malformed tokens are skipped instead of
/// dropping every later attribute.
fn tc_attrs(rest: &str) -> (HashMap<String, String>, bool) {
    let mut map = HashMap::new();
    let mut malformed = false;
    let b: Vec<char> = rest.chars().collect();
    let mut i = 0;
    while i < b.len() {
        while i < b.len() && b[i].is_whitespace() {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        let key_start = i;
        while i < b.len() && b[i] != '=' && !b[i].is_whitespace() {
            i += 1;
        }
        if i >= b.len() || b[i] != '=' {
            // Stray token without `=` (truncated or drifted output): skip it
            // and keep parsing the remaining pairs.
            malformed = true;
            while i < b.len() && !b[i].is_whitespace() {
                i += 1;
            }
            continue;
        }
        let key: String = b[key_start..i].iter().collect();
        i += 1; // '='
        if i >= b.len() {
            malformed = true;
            if !key.is_empty() {
                map.insert(key.trim().to_string(), String::new());
            }
            break;
        }
        let quote = b[i];
        if quote != '\'' && quote != '"' {
            malformed = true;
            let value_start = i;
            while i < b.len() && !b[i].is_whitespace() {
                i += 1;
            }
            let value: String = b[value_start..i].iter().collect();
            if !key.is_empty() {
                map.insert(key.trim().to_string(), value);
            }
            continue;
        }
        i += 1; // opening quote
        let mut value = String::new();
        let mut closed = false;
        while i < b.len() {
            if b[i] == '|' && i + 1 < b.len() {
                value.push(b[i]);
                value.push(b[i + 1]);
                i += 2;
                continue;
            }
            if b[i] == quote {
                i += 1;
                closed = true;
                break;
            }
            value.push(b[i]);
            i += 1;
        }
        if !closed {
            malformed = true;
        }
        if !key.is_empty() {
            map.insert(key.trim().to_string(), value);
        }
    }
    (map, malformed)
}

/// Splits a `##teamcity[...]` line into its message keyword, attributes and a
/// malformed flag. A missing closing `]` still parses the salvageable prefix.
fn tc_message(line: &str) -> Option<(&str, HashMap<String, String>, bool)> {
    let body = line.strip_prefix("##teamcity[")?;
    let (body, missing_close) = match body.strip_suffix(']') {
        Some(body) => (body, false),
        None => (body, true),
    };
    let (keyword, rest) = match body.find(char::is_whitespace) {
        Some(pos) => (&body[..pos], &body[pos..]),
        None => (body, ""),
    };
    let (attrs, attrs_bad) = tc_attrs(rest);
    Some((keyword, attrs, missing_close || attrs_bad))
}

/// Truncates one warning detail line to a bounded length.
fn truncate_warning_text(text: &str) -> String {
    if text.chars().count() <= MAX_WARNING_TEXT {
        return text.to_string();
    }
    let mut out: String = text.chars().take(MAX_WARNING_TEXT).collect();
    out.push_str("...");
    out
}

impl TestOutputParser {
    pub fn new() -> Self {
        Self {
            buf: String::new(),
            tc_locations: HashMap::new(),
            suite: None,
            tc_failures: HashMap::new(),
            tc_suites: HashSet::new(),
            tc_started: HashSet::new(),
            tc_finished: HashSet::new(),
            pretty_failures: HashMap::new(),
            pretty_started: HashSet::new(),
            line_no: 0,
            warning_emitted: false,
            warning_lines: 0,
            warning_overflow: false,
            issues: 0,
        }
    }

    /// Feeds one output chunk and returns the complete test events it ends.
    /// Unknown formats produce an empty vec; malformed test output additionally
    /// emits a synthetic warning node with bounded detail lines.
    pub fn feed(&mut self, chunk: &str) -> Vec<PluginTestEvent> {
        self.buf.push_str(chunk);
        let mut events = Vec::new();
        while let Some(pos) = self.buf.find('\n') {
            let line: String = self.buf.drain(..pos + 1).collect();
            let line = line.trim_end_matches(['\n', '\r']);
            self.line_no += 1;
            if line.starts_with("##teamcity[") {
                self.line_teamcity(line, &mut events);
            } else {
                self.line_pretty(line, &mut events);
            }
        }
        events
    }

    /// Full replacement argv for a test-tree selection: one
    /// `--include-classes=<FQN>` per selected class. An empty selection runs
    /// everything; a selection without any dotted class name is unsupported
    /// (`None` → the host keeps its own filtering).
    pub fn select_args(&self, tests: &[Vec<String>]) -> Option<Vec<String>> {
        let mut args = vec!["test".to_string()];
        if tests.is_empty() {
            return Some(args);
        }
        let mut classes: Vec<String> = Vec::new();
        for path in tests {
            if let Some(first) = path.first()
                && first.contains('.')
                && !classes.contains(first)
            {
                classes.push(first.clone());
            }
        }
        if classes.is_empty() {
            return None;
        }
        for class in classes {
            args.push(format!("--include-classes={class}"));
        }
        Some(args)
    }

    /// Emits the warning node once and attaches bounded detail lines for each
    /// parsing issue. The node is a settled skipped suite so it is visible in
    /// the tree without hanging as "running".
    fn report_issue(&mut self, message: impl AsRef<str>, events: &mut Vec<PluginTestEvent>) {
        self.issues += 1;
        let message = message.as_ref();
        if !self.warning_emitted {
            self.warning_emitted = true;
            events.push(PluginTestEvent::SuiteStarted(TestStart {
                id: WARNING_ID.to_string(),
                parent: None,
                name: WARNING_NAME.to_string(),
                location: None,
            }));
            events.push(PluginTestEvent::Skipped(TestSkipped {
                id: WARNING_ID.to_string(),
                reason: Some(WARNING_REASON.to_string()),
            }));
        }
        if self.warning_lines < MAX_WARNING_LINES {
            self.warning_lines += 1;
            let text = format!(
                "line {}: {}",
                self.line_no,
                truncate_warning_text(message.trim())
            );
            events.push(PluginTestEvent::Output(TestOutput {
                id: WARNING_ID.to_string(),
                text,
            }));
        } else if !self.warning_overflow {
            self.warning_overflow = true;
            events.push(PluginTestEvent::Output(TestOutput {
                id: WARNING_ID.to_string(),
                text: format!(
                    "... more parsing issues omitted ({} seen so far)",
                    self.issues
                ),
            }));
        }
    }

    /// Makes sure a parent suite exists before a child test references it.
    fn ensure_suite(&mut self, suite: &str, events: &mut Vec<PluginTestEvent>) {
        if !self.tc_suites.insert(suite.to_string()) {
            return;
        }
        let display = suite
            .rsplit('.')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(suite)
            .to_string();
        events.push(PluginTestEvent::SuiteStarted(TestStart {
            id: suite.to_string(),
            parent: None,
            name: display,
            location: None,
        }));
        self.report_issue(
            format!("parent suite '{suite}' was not announced; added it automatically"),
            events,
        );
    }

    fn line_teamcity(&mut self, line: &str, events: &mut Vec<PluginTestEvent>) {
        let Some((keyword, attrs, malformed)) = tc_message(line) else {
            self.report_issue(
                "line starts like a teamcity message but cannot be parsed",
                events,
            );
            return;
        };
        if keyword.is_empty() {
            self.report_issue("teamcity message has an empty keyword", events);
            return;
        }
        let handled = matches!(
            keyword,
            "testSuiteStarted" | "testStarted" | "testFailed" | "testFinished"
        );
        if !handled {
            if !TC_IGNORED.contains(&keyword) {
                self.report_issue(format!("unrecognized teamcity message '{keyword}'"), events);
            } else if malformed {
                self.report_issue(format!("malformed teamcity message '{keyword}'"), events);
            }
            return;
        }
        if malformed {
            self.report_issue(format!("malformed teamcity message '{keyword}'"), events);
        }
        let Some(raw_name) = attrs.get("name").filter(|n| !n.is_empty()) else {
            self.report_issue(
                format!("teamcity message '{keyword}' is missing its name attribute"),
                events,
            );
            return;
        };
        let name = tc_unescape(raw_name);
        let location = attrs
            .get("locationHint")
            .filter(|h| !h.is_empty())
            .map(|h| hint_location(&tc_unescape(h)));
        let display = attrs
            .get("displayName")
            .filter(|d| !d.is_empty())
            .map(|d| tc_unescape(d));
        match keyword {
            "testSuiteStarted" => {
                self.tc_suites.insert(name.clone());
                let display = display.unwrap_or_else(|| name.clone());
                events.push(PluginTestEvent::SuiteStarted(TestStart {
                    id: name,
                    parent: None,
                    name: display,
                    location,
                }));
            }
            "testStarted" => {
                // `name` is `<suite>: <test>`; the suite part is the parent.
                let parent = name.split_once(": ").map(|(s, _)| s.to_string());
                if let Some(parent) = &parent {
                    self.ensure_suite(parent, events);
                }
                if let Some(loc) = &location {
                    self.tc_locations.insert(name.clone(), loc.clone());
                }
                self.tc_started.insert(name.clone());
                let display = display.unwrap_or_else(|| name.clone());
                events.push(PluginTestEvent::TestStarted(TestStart {
                    id: name,
                    parent,
                    name: display,
                    location,
                }));
            }
            "testFailed" => {
                // teamcity emits the failure before testFinished; hold the
                // message so the Failed event can carry testFinished's duration.
                let message = attrs
                    .get("message")
                    .filter(|m| !m.is_empty())
                    .map(|m| tc_unescape(m))
                    .unwrap_or_else(|| "failed".into());
                if self.tc_finished.contains(&name) {
                    // Out-of-order failure: report it anyway (the host treats a
                    // failure as sticky) instead of silently dropping it.
                    let location = location.or_else(|| self.tc_locations.get(&name).cloned());
                    self.report_issue(
                        format!("testFailed arrived after testFinished for '{name}'"),
                        events,
                    );
                    events.push(PluginTestEvent::Failed(TestFailed {
                        id: name,
                        duration_ms: None,
                        message,
                        expected: None,
                        actual: None,
                        location,
                    }));
                } else {
                    self.tc_failures.insert(name, message);
                }
            }
            "testFinished" => {
                let duration = match attrs.get("duration") {
                    Some(raw) => match raw.trim().parse::<u32>() {
                        Ok(d) => Some(d),
                        Err(_) => {
                            self.report_issue(
                                format!("unparsable duration '{raw}' for test '{name}'"),
                                events,
                            );
                            None
                        }
                    },
                    None => None,
                };
                // locationHint is on testStarted; fall back to the stored one.
                let stored = self.tc_locations.remove(&name);
                let location = location.or(stored);
                if !self.tc_started.contains(&name) {
                    let parent = name.split_once(": ").map(|(s, _)| s.to_string());
                    if let Some(parent) = &parent {
                        self.ensure_suite(parent, events);
                    }
                    self.tc_started.insert(name.clone());
                    let shown = display.clone().unwrap_or_else(|| name.clone());
                    events.push(PluginTestEvent::TestStarted(TestStart {
                        id: name.clone(),
                        parent,
                        name: shown,
                        location: location.clone(),
                    }));
                    self.report_issue(
                        format!(
                            "result arrived for test '{name}' without a start event; added its start automatically"
                        ),
                        events,
                    );
                }
                if let Some(message) = self.tc_failures.remove(&name) {
                    events.push(PluginTestEvent::Failed(TestFailed {
                        id: name.clone(),
                        duration_ms: duration,
                        message,
                        expected: None,
                        actual: None,
                        location,
                    }));
                } else {
                    events.push(PluginTestEvent::Passed(TestPassed {
                        id: name.clone(),
                        duration_ms: duration,
                    }));
                }
                self.tc_finished.insert(name);
            }
            _ => {}
        }
    }

    /// Flushes held pretty-format failures, synthesising a test start when the
    /// `Started <test>()` line was missing so the host accepts the result.
    fn flush_pretty_failures(&mut self, events: &mut Vec<PluginTestEvent>) {
        let keys: Vec<String> = self.pretty_failures.keys().cloned().collect();
        for key in keys {
            let Some((message, location, parent)) = self.pretty_failures.remove(&key) else {
                continue;
            };
            if !self.pretty_started.contains(&key) {
                self.pretty_started.insert(key.clone());
                events.push(PluginTestEvent::TestStarted(TestStart {
                    id: key.clone(),
                    parent,
                    name: key.clone(),
                    location: None,
                }));
                self.report_issue(
                    format!(
                        "failure arrived for test '{key}' without a start line; added its start automatically"
                    ),
                    events,
                );
            }
            events.push(PluginTestEvent::Failed(TestFailed {
                id: key,
                duration_ms: None,
                message,
                expected: None,
                actual: None,
                location,
            }));
        }
    }

    fn line_pretty(&mut self, line: &str, events: &mut Vec<PluginTestEvent>) {
        let trimmed = line.trim_start();
        // Continuation of a pretty failure detail block (stack frames and the
        // `=>` exception line) is folded into the pending failure's message.
        if !self.pretty_failures.is_empty() {
            let inside_block =
                trimmed.starts_with("=> ") || line.starts_with("                at ");
            if inside_block {
                let keys: Vec<String> = self.pretty_failures.keys().cloned().collect();
                let key = keys[keys.len() - 1].clone();
                let entry = self.pretty_failures.get_mut(&key).unwrap();
                if trimmed.starts_with("=> ") {
                    entry.0 = trimmed.trim_start_matches("=> ").to_string();
                } else {
                    entry.0.push('\n');
                    entry.0.push_str(trimmed);
                    // Stack frames go top (library) → bottom (user test);
                    // the last parseable frame is the user test site.
                    if let Some(loc) = frame_location(trimmed) {
                        entry.1 = Some(loc);
                    }
                }
                return;
            }
            // The block ended: emit the held Failed events in order.
            self.flush_pretty_failures(events);
        }
        if let Some(rest) = trimmed.strip_prefix("Started ") {
            if rest.trim().is_empty() {
                self.report_issue("pretty 'Started' line has no name", events);
            } else if rest.ends_with("()") {
                let name = rest.to_string();
                self.pretty_started.insert(name.clone());
                events.push(PluginTestEvent::TestStarted(TestStart {
                    id: name.clone(),
                    parent: self.suite.clone(),
                    name,
                    location: None,
                }));
            } else {
                // `Started <Suite>` opens a suite.
                let name = rest.to_string();
                self.suite = Some(name.clone());
                self.pretty_started.clear();
                events.push(PluginTestEvent::SuiteStarted(TestStart {
                    id: name.clone(),
                    parent: None,
                    name,
                    location: None,
                }));
            }
        } else if let Some(name) = trimmed.strip_prefix("Passed ") {
            if name.ends_with("()") {
                let name = name.to_string();
                if !self.pretty_started.contains(&name) {
                    self.pretty_started.insert(name.clone());
                    events.push(PluginTestEvent::TestStarted(TestStart {
                        id: name.clone(),
                        parent: self.suite.clone(),
                        name: name.clone(),
                        location: None,
                    }));
                    self.report_issue(
                        format!(
                            "pass arrived for test '{name}' without a start line; added its start automatically"
                        ),
                        events,
                    );
                }
                events.push(PluginTestEvent::Passed(TestPassed {
                    id: name,
                    duration_ms: None,
                }));
            } else {
                self.report_issue(
                    format!(
                        "unrecognized pretty result line '{}'",
                        truncate_warning_text(trimmed)
                    ),
                    events,
                );
            }
        } else if let Some(name) = trimmed.strip_prefix("Failed ") {
            if name.ends_with("()") {
                let name = name.to_string();
                self.pretty_failures
                    .insert(name, (String::new(), None, self.suite.clone()));
            } else {
                self.report_issue(
                    format!(
                        "unrecognized pretty result line '{}'",
                        truncate_warning_text(trimmed)
                    ),
                    events,
                );
            }
        } else if trimmed.starts_with("Completed ") {
            self.suite = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use PluginTestEvent::*;

    const TC_FAIL: &str = include_str!("../docs/fixtures/kotlin-test/sample-fail-teamcity.txt");
    const PRETTY_FAIL: &str = include_str!("../docs/fixtures/kotlin-test/sample-fail.txt");
    const PRETTY_PASS: &str = include_str!("../docs/fixtures/kotlin-test/sample-pass.txt");

    /// Extracts the STDOUT segment of a captured sample (the fixture headers
    /// and STDERR segment are not parser input).
    fn stdout_of(sample: &str) -> String {
        // The fixture header comment mentions both markers too, so anchor on
        // markers preceded by a line start (works for both \n and \r\n files).
        let start = sample.find("\n=== STDOUT ===").unwrap() + 1;
        let end = sample.find("\n=== STDERR ===").unwrap();
        sample[start..end].to_string()
    }

    fn names(events: &[PluginTestEvent]) -> Vec<String> {
        events
            .iter()
            .map(|e| match e {
                SuiteStarted(v) | TestStarted(v) => v.name.clone(),
                Passed(v) => v.id.clone(),
                Failed(v) => v.id.clone(),
                Skipped(v) => v.id.clone(),
                Output(v) => v.id.clone(),
                Other { kind, .. } => kind.clone(),
            })
            .collect()
    }

    fn warning_outputs(events: &[PluginTestEvent]) -> Vec<String> {
        events
            .iter()
            .filter_map(|e| match e {
                Output(v) if v.id == WARNING_ID => Some(v.text.clone()),
                _ => None,
            })
            .collect()
    }

    fn has_warning_node(events: &[PluginTestEvent]) -> bool {
        events
            .iter()
            .any(|e| matches!(e, SuiteStarted(v) if v.id == WARNING_ID && v.name == WARNING_NAME))
            && events
                .iter()
                .any(|e| matches!(e, Skipped(v) if v.id == WARNING_ID && v.reason.is_some()))
    }

    /// Minimal re-implementation of the host's event validation: every child
    /// test's parent must exist and every result/output id must have a path.
    fn assert_host_accepts(events: &[PluginTestEvent]) {
        let mut paths: HashSet<String> = HashSet::new();
        for e in events {
            match e {
                SuiteStarted(v) | TestStarted(v) => {
                    assert!(!v.id.is_empty() && !v.name.is_empty());
                    if let Some(parent) = &v.parent {
                        assert!(
                            paths.contains(parent),
                            "unknown parent '{}' for '{}'",
                            parent,
                            v.id
                        );
                    }
                    assert!(paths.insert(v.id.clone()), "duplicate path id '{}'", v.id);
                }
                Passed(v) => assert!(paths.contains(&v.id), "unknown test id '{}'", v.id),
                Failed(v) => assert!(paths.contains(&v.id), "unknown test id '{}'", v.id),
                Skipped(v) => assert!(paths.contains(&v.id), "unknown test id '{}'", v.id),
                Output(v) => assert!(paths.contains(&v.id), "unknown test id '{}'", v.id),
                Other { .. } => {}
            }
        }
    }

    #[test]
    fn teamcity_sample_yields_full_tree() {
        let mut p = TestOutputParser::new();
        let events = p.feed(&stdout_of(TC_FAIL));
        let n = names(&events);
        assert_eq!(
            n,
            vec![
                "AdderTest",
                "intentionallyFailing()",
                "com.example.fixture.AdderTest: com.example.fixture.AdderTest.intentionallyFailing()",
                "assertionFailure()",
                "com.example.fixture.AdderTest: com.example.fixture.AdderTest.assertionFailure()",
                "addWithNegative()",
                "com.example.fixture.AdderTest: com.example.fixture.AdderTest.addWithNegative()",
                "addReturnsSum()",
                "com.example.fixture.AdderTest: com.example.fixture.AdderTest.addReturnsSum()",
            ]
        );
        assert!(matches!(events[0], SuiteStarted(_)));
        assert!(
            !has_warning_node(&events),
            "well-formed sample must not warn"
        );
        assert_host_accepts(&events);
        // 2 failures with messages and durations; 2 passes with durations.
        let failed: Vec<&TestFailed> = events
            .iter()
            .filter_map(|e| match e {
                Failed(v) => Some(v),
                _ => None,
            })
            .collect();
        assert_eq!(failed.len(), 2);
        assert!(
            failed[0]
                .message
                .contains("org.opentest4j.AssertionFailedError")
        );
        assert!(
            failed[0].message.contains("此用例故意失败"),
            "unicode escapes must decode: {}",
            failed[0].message
        );
        assert_eq!(failed[0].duration_ms, Some(32));
        assert!(failed[0].location.is_some(), "locationHint must be kept");
        let passed: Vec<&TestPassed> = events
            .iter()
            .filter_map(|e| match e {
                Passed(v) => Some(v),
                _ => None,
            })
            .collect();
        assert_eq!(passed.len(), 2);
        assert_eq!(passed[0].duration_ms, Some(2));
        // TestStarted carries the suite as parent.
        if let TestStarted(v) = &events[1] {
            assert_eq!(v.parent.as_deref(), Some("com.example.fixture.AdderTest"));
            assert_eq!(v.name, "intentionallyFailing()");
        } else {
            panic!("expected TestStarted");
        }
    }

    #[test]
    fn teamcity_chunk_split_at_any_point() {
        let text = stdout_of(TC_FAIL);
        let mut p = TestOutputParser::new();
        let mut all = Vec::new();
        // Feed one byte at a time: residual lines must be merged.
        for b in text.chars() {
            let mut s = String::new();
            s.push(b);
            all.extend(p.feed(&s));
        }
        assert_eq!(names(&all).len(), 9);
        assert!(!has_warning_node(&all));
    }

    #[test]
    fn pretty_fail_sample_yields_tree_with_locations() {
        let mut p = TestOutputParser::new();
        let events = p.feed(&stdout_of(PRETTY_FAIL));
        let n = names(&events);
        assert_eq!(
            n,
            vec![
                "AdderTest",
                "intentionallyFailing()",
                "intentionallyFailing()",
                "assertionFailure()",
                "assertionFailure()",
                "addWithNegative()",
                "addWithNegative()",
                "addReturnsSum()",
                "addReturnsSum()",
            ]
        );
        assert!(
            !has_warning_node(&events),
            "well-formed sample must not warn"
        );
        assert_host_accepts(&events);
        let failed: Vec<&TestFailed> = events
            .iter()
            .filter_map(|e| match e {
                Failed(v) => Some(v),
                _ => None,
            })
            .collect();
        assert_eq!(failed.len(), 2);
        assert!(failed[0].message.contains("AssertionFailedError"));
        assert!(
            failed[0]
                .message
                .contains("at com.example.fixture.AdderTest.intentionallyFailing")
        );
        // Location derived from `at ... (AdderTest.kt:21)` → line 20 (0-based).
        let loc = failed[0].location.as_ref().unwrap();
        assert!(
            loc.path.ends_with("AdderTest.kt"),
            "location path: {}",
            loc.path
        );
        assert_eq!(loc.range.start.line, 20);
    }

    #[test]
    fn pretty_pass_sample_yields_only_passes() {
        let mut p = TestOutputParser::new();
        let events = p.feed(&stdout_of(PRETTY_PASS));
        assert!(
            events
                .iter()
                .all(|e| !matches!(e, Failed(_) | SuiteStarted(_)))
                || events.iter().any(|e| matches!(e, SuiteStarted(_)))
        );
        let passed: Vec<&TestPassed> = events
            .iter()
            .filter_map(|e| match e {
                Passed(v) => Some(v),
                _ => None,
            })
            .collect();
        assert_eq!(passed.len(), 4);
        assert!(
            events.iter().all(|e| !matches!(e, Failed(_))),
            "a passing run must produce no Failed events"
        );
        assert!(!has_warning_node(&events));
    }

    #[test]
    fn unknown_format_yields_no_events() {
        let mut p = TestOutputParser::new();
        let events = p.feed("random build output\nERROR: something\nFAIL: pytest style\n");
        assert!(
            events.is_empty(),
            "unknown formats must yield empty, never errors"
        );
    }

    #[test]
    fn wrapper_warning_and_stderr_noise_are_ignored() {
        let mut p = TestOutputParser::new();
        let events = p.feed(
            "WARNING: Found a project.yaml in 'C:\\x', but the wrapper script is missing; using Kotlin Toolchain v0.14.1.\n\
             ERROR: JVM tests failed for module 'app' with exit code 1 (see errors above)\n",
        );
        assert!(events.is_empty());
    }

    #[test]
    fn select_args_maps_classes() {
        let p = TestOutputParser::new();
        let args = p.select_args(&[
            vec!["com.example.A".into(), "m1()".into()],
            vec!["com.example.B".into(), "m2()".into()],
        ]);
        assert_eq!(
            args,
            Some(vec![
                "test".to_string(),
                "--include-classes=com.example.A".into(),
                "--include-classes=com.example.B".into()
            ])
        );
        assert_eq!(p.select_args(&[]), Some(vec!["test".to_string()]));
        assert_eq!(
            p.select_args(&[vec!["leaf".into()]]),
            None,
            "no dotted class name → unsupported"
        );
    }

    #[test]
    fn tc_unescape_handles_all_escapes() {
        assert_eq!(tc_unescape("|'|\"|[|]|n|r"), "'\"[]\n\r");
        assert_eq!(tc_unescape("|0x6b64|0x7528"), "此用");
        assert_eq!(tc_unescape("|u4e00"), "一");
        assert_eq!(tc_unescape("plain"), "plain");
        assert_eq!(tc_unescape("a|b"), "a|b");
    }

    #[test]
    fn malformed_teamcity_line_is_salvaged_and_visible() {
        let mut p = TestOutputParser::new();
        // The testStarted line is truncated (unclosed quote and no `]`), but
        // its name attribute is still usable.
        let events = p.feed(
            "##teamcity[testSuiteStarted name='com.example.A' displayName='A']\n\
             ##teamcity[testStarted name='com.example.A: com.example.A.t()' locationHint='java:test://A/t\n\
             ##teamcity[testFinished name='com.example.A: com.example.A.t()' duration='5']\n",
        );
        assert!(has_warning_node(&events));
        assert_host_accepts(&events);
        assert!(
            events.iter().any(
                |e| matches!(e, Passed(v) if v.id.contains("A.t()") && v.duration_ms == Some(5))
            ),
            "salvaged test should still pass"
        );
        let details = warning_outputs(&events);
        assert!(!details.is_empty());
        assert!(
            details
                .iter()
                .any(|d| d.contains("malformed teamcity message")),
            "details: {details:?}"
        );
    }

    #[test]
    fn teamcity_format_drift_is_tolerated_with_warning() {
        let mut p = TestOutputParser::new();
        // Renamed/unknown message keyword and missing `name` attribute: these
        // lines cannot produce tests, but the valid rest of the stream must
        // still parse and the problem must be visible.
        let events = p.feed(
            "##teamcity[testCaseStarted testName='A: t()']\n\
             ##teamcity[testStarted flowId='x']\n\
             ##teamcity[testSuiteStarted name='A' displayName='A']\n\
             ##teamcity[testStarted name='A: A.ok()' displayName='ok()']\n\
             ##teamcity[testFinished name='A: A.ok()' duration='1']\n",
        );
        assert!(has_warning_node(&events));
        assert_host_accepts(&events);
        let details = warning_outputs(&events);
        assert!(
            details
                .iter()
                .any(|d| d.contains("unrecognized teamcity message")),
            "details: {details:?}"
        );
        assert!(
            details
                .iter()
                .any(|d| d.contains("missing its name attribute")),
            "details: {details:?}"
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Passed(v) if v.id == "A: A.ok()"))
        );
        // Unknown attributes are ignored without breaking the known ones.
        let mut p2 = TestOutputParser::new();
        let events2 = p2.feed(
            "##teamcity[testSuiteStarted name='B' displayName='B' newAttr='x']\n\
             ##teamcity[testStarted name='B: B.t()' displayName='t()' newAttr='y']\n\
             ##teamcity[testFinished name='B: B.t()' displayName='t()' duration='2']\n",
        );
        assert!(!has_warning_node(&events2));
        assert!(
            events2
                .iter()
                .any(|e| matches!(e, Passed(v) if v.id == "B: B.t()"))
        );
    }

    #[test]
    fn partial_teamcity_results_get_synthetic_parents_and_starts() {
        let mut p = TestOutputParser::new();
        let events = p.feed(
            "##teamcity[testStarted name='com.example.A: com.example.A.t()']\n\
             ##teamcity[testFinished name='com.example.A: com.example.A.t()' duration='3']\n\
             ##teamcity[testFinished name='com.example.B: com.example.B.u()' duration='4']\n",
        );
        assert!(has_warning_node(&events));
        assert_host_accepts(&events);
        let details = warning_outputs(&events);
        assert!(
            details
                .iter()
                .any(|d| d.contains("parent suite 'com.example.A' was not announced")),
            "details: {details:?}"
        );
        assert!(
            details.iter().any(|d| d.contains("without a start event")),
            "details: {details:?}"
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Passed(v) if v.id == "com.example.A: com.example.A.t()"))
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Passed(v) if v.id == "com.example.B: com.example.B.u()"))
        );
    }

    #[test]
    fn teamcity_failure_after_finish_is_not_lost() {
        let mut p = TestOutputParser::new();
        let events = p.feed(
            "##teamcity[testSuiteStarted name='A']\n\
             ##teamcity[testStarted name='A: A.t()' displayName='t()']\n\
             ##teamcity[testFinished name='A: A.t()' duration='1']\n\
             ##teamcity[testFailed name='A: A.t()' message='boom']\n",
        );
        assert!(has_warning_node(&events));
        assert_host_accepts(&events);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Failed(v) if v.id == "A: A.t()" && v.message == "boom"))
        );
        assert!(
            warning_outputs(&events)
                .iter()
                .any(|d| d.contains("testFailed arrived after testFinished"))
        );
    }

    #[test]
    fn empty_and_truncated_input_are_tolerated() {
        // Empty input: nothing parsed, nothing warned.
        let mut p = TestOutputParser::new();
        assert!(p.feed("").is_empty());
        // Truncated cross-chunk line stays buffered without failing.
        assert!(
            p.feed("##teamcity[testStarted name='A: A.t()' locationHint='java:te")
                .is_empty()
        );
        let events = p.feed("st://A/t']\n");
        assert_host_accepts(&events);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, TestStarted(v) if v.id == "A: A.t()"))
        );
        // Missing closing bracket with a newline still salvages the message.
        let mut p2 = TestOutputParser::new();
        let events2 = p2.feed("##teamcity[testSuiteStarted name='S' displayName='S'\n");
        assert!(has_warning_node(&events2));
        assert!(
            events2
                .iter()
                .any(|e| matches!(e, SuiteStarted(v) if v.id == "S"))
        );
        // Truncated argument order (`=` then line end) is rejected visibly.
        let mut p3 = TestOutputParser::new();
        let events3 = p3.feed("##teamcity[testStarted name=\n");
        assert!(has_warning_node(&events3));
        assert!(events3.iter().all(|e| !matches!(e, TestStarted(_))));
    }

    #[test]
    fn pretty_orphan_results_get_synthetic_starts_and_warning() {
        let mut p = TestOutputParser::new();
        let events = p.feed(
            "Passed lone()\n\
             Started Suite\n\
             Failed missing()\n\
                        => Exception: boom\n\
             Completed Suite\n",
        );
        assert!(has_warning_node(&events));
        assert_host_accepts(&events);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Passed(v) if v.id == "lone()"))
        );
        assert!(
            events.iter().any(
                |e| matches!(e, Failed(v) if v.id == "missing()" && v.message.contains("boom"))
            )
        );
        let details = warning_outputs(&events);
        assert!(
            details.iter().any(|d| d.contains("without a start line")),
            "details: {details:?}"
        );
    }

    #[test]
    fn malformed_pretty_lines_are_visible() {
        let mut p = TestOutputParser::new();
        let events = p.feed("Started \nPassed not-a-test\nFailed also-not-a-test\n");
        assert!(has_warning_node(&events));
        assert_host_accepts(&events);
        assert!(events.iter().all(|e| !matches!(e, Passed(_) | Failed(_))));
        let details = warning_outputs(&events);
        assert_eq!(details.len(), 3, "details: {details:?}");
    }
}
