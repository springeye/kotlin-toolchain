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
//! Anything unrecognised yields no events at all — never an error event —
//! so the host falls back to its built-in parser.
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
//! CLI's current output contract; if a future CLI changes that formatting,
//! update the fixtures and re-anchor these matches. Unrecognised lines are
//! deliberately ignored (never an error event) so drift degrades to the
//! host's fallback instead of breaking the run.

use openidea_plugin::{
    Location, PluginTestEvent, Position, Range, TestFailed, TestPassed, TestStart,
};
use std::collections::HashMap;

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
    /// pretty: `Failed name()` seen but the detail block not yet ended
    /// (name → message plus derived location).
    pretty_failures: HashMap<String, (String, Option<Location>)>,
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
/// keyword, honouring `|`-escapes inside quoted values.
fn tc_attrs(rest: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let b: Vec<char> = rest.chars().collect();
    let mut i = 0;
    while i < b.len() {
        while i < b.len() && b[i] == ' ' {
            i += 1;
        }
        let key_start = i;
        while i < b.len() && b[i] != '=' {
            i += 1;
        }
        if i >= b.len() || b.get(i + 1) != Some(&'\'') {
            break;
        }
        let key: String = b[key_start..i].iter().collect();
        i += 2;
        let mut value = String::new();
        while i < b.len() {
            if b[i] == '|' && i + 1 < b.len() {
                value.push(b[i]);
                value.push(b[i + 1]);
                i += 2;
                continue;
            }
            if b[i] == '\'' {
                i += 1;
                break;
            }
            value.push(b[i]);
            i += 1;
        }
        map.insert(key.trim().to_string(), value);
    }
    map
}

/// Splits a `##teamcity[...]` line into its message keyword and attributes.
fn tc_message(line: &str) -> Option<(&str, HashMap<String, String>)> {
    let body = line.strip_prefix("##teamcity[")?.strip_suffix(']')?;
    let (keyword, rest) = body.split_once(' ')?;
    Some((keyword, tc_attrs(rest)))
}

impl TestOutputParser {
    pub fn new() -> Self {
        Self {
            buf: String::new(),
            tc_locations: HashMap::new(),
            suite: None,
            tc_failures: HashMap::new(),
            pretty_failures: HashMap::new(),
        }
    }

    /// Feeds one output chunk and returns the complete test events it ends.
    /// Unknown formats produce an empty vec (never an error event).
    pub fn feed(&mut self, chunk: &str) -> Vec<PluginTestEvent> {
        self.buf.push_str(chunk);
        let mut events = Vec::new();
        while let Some(pos) = self.buf.find('\n') {
            let line: String = self.buf.drain(..pos + 1).collect();
            let line = line.trim_end_matches(['\n', '\r']);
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

    fn line_teamcity(&mut self, line: &str, events: &mut Vec<PluginTestEvent>) {
        let Some((keyword, attrs)) = tc_message(line) else {
            return;
        };
        let Some(name) = attrs.get("name") else {
            return;
        };
        let name = tc_unescape(name);
        let location = attrs
            .get("locationHint")
            .map(|h| hint_location(&tc_unescape(h)));
        match keyword {
            "testSuiteStarted" => {
                let display = attrs
                    .get("displayName")
                    .map(|d| tc_unescape(d))
                    .unwrap_or_else(|| name.clone());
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
                let display = attrs
                    .get("displayName")
                    .map(|d| tc_unescape(d))
                    .unwrap_or_else(|| name.clone());
                if let Some(loc) = &location {
                    self.tc_locations.insert(name.clone(), loc.clone());
                }
                events.push(PluginTestEvent::TestStarted(TestStart {
                    id: name.clone(),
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
                    .map(|m| tc_unescape(m))
                    .unwrap_or_else(|| "failed".into());
                self.tc_failures.insert(name, message);
            }
            "testFinished" => {
                let duration = attrs.get("duration").and_then(|d| d.trim().parse().ok());
                // locationHint is on testStarted; fall back to the stored one.
                let location = location.or_else(|| self.tc_locations.remove(&name));
                if let Some(message) = self.tc_failures.remove(&name) {
                    events.push(PluginTestEvent::Failed(TestFailed {
                        id: name,
                        duration_ms: duration,
                        message,
                        expected: None,
                        actual: None,
                        location,
                    }));
                } else {
                    events.push(PluginTestEvent::Passed(TestPassed {
                        id: name,
                        duration_ms: duration,
                    }));
                }
            }
            _ => {}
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
            let keys: Vec<String> = self.pretty_failures.keys().cloned().collect();
            for key in keys {
                let (message, location) = self.pretty_failures.remove(&key).unwrap();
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
        if let Some(rest) = trimmed.strip_prefix("Started ") {
            if rest.ends_with("()") {
                let name = rest.to_string();
                events.push(PluginTestEvent::TestStarted(TestStart {
                    id: name.clone(),
                    parent: self.suite.clone(),
                    name,
                    location: None,
                }));
            } else {
                // `Started <Suite>` opens a suite.
                self.suite = Some(rest.to_string());
                events.push(PluginTestEvent::SuiteStarted(TestStart {
                    id: rest.to_string(),
                    parent: None,
                    name: rest.to_string(),
                    location: None,
                }));
            }
        } else if let Some(name) = trimmed.strip_prefix("Passed ") {
            if name.ends_with("()") {
                events.push(PluginTestEvent::Passed(TestPassed {
                    id: name.to_string(),
                    duration_ms: None,
                }));
            }
        } else if let Some(name) = trimmed.strip_prefix("Failed ") {
            if name.ends_with("()") {
                self.pretty_failures
                    .insert(name.to_string(), (String::new(), None));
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
}
