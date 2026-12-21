//! `plugin.yaml` schema model (batch F): legal keys, offline diagnostics and
//! task-action folding.
//!
//! Hand-maintained model with evidence comments (the plugin.yaml surface is
//! small; the generated `schema_data` covers the module subtree it reuses, so
//! no regeneration is needed):
//!
//! - Top-level keys: `plugin.yaml` replaces `module.yaml` for local plugin
//!   modules, so every module-schema top key stays legal
//!   (`ReadPluginsKt.kt` reads `moduleCtxModule.pluginInfo`), plus the
//!   plugin-only keys `checks` / `commands` / `generated`
//!   (`AmperYamlColorSettingsPage.kt` sample shows plugin.yaml with
//!   `pluginInfo:` / `tasks:` / `commands:`; the isolated plugin.yaml
//!   diagnostic factories read the `checks` / `commands` lists and the
//!   `tasks` map).
//! - Task registration keys (`DeclarationOfTask.kt` properties, mirrored by
//!   `frontend/plugins/Task.kt`): `action` (variant, `!<qualifiedName>` tag),
//!   `markOutputsAs` (list, deprecated), `taskOutputDir` (path). Everything
//!   nested deeper is action-parameter data whose keys are defined by the
//!   chosen action, so unknown-key never fires below the task level.
//! - `checks` / `commands` item keys (`DeclarationOfCustomCheck.kt` /
//!   `DeclarationOfCustomCommand.kt`): `name` (defaults to the `performedBy`
//!   task name) and `performedBy` (`TaskName` string semantics); a scalar
//!   list item IS the performedBy task name (color-settings sample:
//!   `commands:\n  - <taskName>generateTestData</taskName>`).
//! - `generated` item keys (`DeclarationOfGenerated.kt`): `cinteropDefinitions`,
//!   `resources`, `sources`.
//!
//! Offline diagnostics (official wording from
//! `amper/messages/SchemaBundle.properties`, official IDs from
//! `PluginDiagnosticId.kt`; verdict row §3.4.2 "text checks — 可做"):
//! - `unexpected-product-type` → `UnexpectedPluginProductType`
//!   ("plugin.unexpected.product.type", `jvm/amper-plugin` expected).
//! - `missing-tasks` → `PluginDoesntRegisterAnyTasks`
//!   ("plugin.missing.tasks", Level.Warning).
//! - `invalid-task-name-reference` → `InvalidCheckerTaskName`
//!   ("plugin.invalid.task.name.reference"; TaskName-semantics scalars in
//!   `checks` / `commands` lists and `performedBy:` values must be declared
//!   `tasks` keys).
//! - `conflicting-check-names` / `conflicting-command-names` →
//!   `ConflictingCheckNames` / `ConflictingCommandNames`
//!   ("plugin.checks.conflicting.name" / "plugin.commands.conflicting.name";
//!   item name defaults to `performedBy`).
//! - `unknown-key` → `UnknownProperty` (module-model semantics, offline).
//! - `deprecated-property`: `markOutputsAs`
//!   ("plugin.deprecated.mark.outputs.as"; no `PluginDiagnosticId` entry —
//!   offline-only code).
//!
//! Folding mirrors `AmperTaskActionTypeFoldingBuilder.kt:26-41`: YAML TAG
//! tokens on `tasks.<name>.action` values that contain `.` fold to
//! `!<last-segment>` (collapsed by default in the official plugin; the SDK
//! `FoldRange` has no collapsed flag, so the host decides).
//!
//! Descoped (with reasons, see the PR body): `PluginDuplicateId` and
//! `PluginNotEnabledButConfigured` (cross-file scans inside the 500 ms
//! diagnostics budget — deferred to CLI forwarding), `PluginMissingSchemaClass`
//! / `PluginInvalidSchemaClass` (need a Kotlin `@Configurable` interface
//! model), `PluginYamlMissing` (anchors on `module.yaml`, not `plugin.yaml`).

use crate::diagnostics_check::Severity3;
use crate::diagnostics_check::line_diagnostic;
use crate::schema_data::{self, SchemaFile};
use openidea_plugin::Diagnostic;

/// Plugin-only top-level keys that are not part of the shared module schema.
const PLUGIN_ONLY_TOP_KEYS: [&str; 3] = ["checks", "commands", "generated"];

/// Legal keys of one `tasks.<name>` registration (DeclarationOfTask).
const TASK_KEYS: [&str; 3] = ["action", "markOutputsAs", "taskOutputDir"];

/// Legal keys of one `checks` / `commands` list item (DeclarationOfCustomCheck
/// / DeclarationOfCustomCommand).
const CHECK_COMMAND_KEYS: [&str; 2] = ["name", "performedBy"];

/// Legal top-level keys of a `plugin.yaml`: the module schema top keys
/// (plugin.yaml replaces module.yaml for plugin modules) plus the plugin-only
/// surface. Unknown-key diagnostics stay conservative on purpose.
fn legal_top_keys() -> Vec<&'static str> {
    let mut keys: Vec<&'static str> = schema_data::top_keys(SchemaFile::Module)
        .into_iter()
        .map(|e| e.name)
        .collect();
    for k in PLUGIN_ONLY_TOP_KEYS {
        if !keys.contains(&k) {
            keys.push(k);
        }
    }
    keys
}

/// Official `PluginDiagnosticId` for an offline rule code where the semantics
/// are genuinely aligned (`PluginDiagnosticId.kt`).
pub fn official_id(code: &str) -> Option<&'static str> {
    match code {
        "unexpected-product-type" => Some("UnexpectedPluginProductType"),
        "missing-tasks" => Some("PluginDoesntRegisterAnyTasks"),
        "invalid-task-name-reference" => Some("InvalidCheckerTaskName"),
        "conflicting-check-names" => Some("ConflictingCheckNames"),
        "conflicting-command-names" => Some("ConflictingCommandNames"),
        // Model-level semantics shared with the module surface.
        "unknown-key" => Some("UnknownProperty"),
        _ => None,
    }
}

/// One parsed mapping/list/scalar line of the document.
#[derive(Debug)]
struct Line<'a> {
    idx: usize,
    indent: usize,
    /// `true` when the content starts with `- ` (list item).
    list_item: bool,
    /// `true` for a bare scalar list item (`- name`) with no `key:` form.
    scalar: bool,
    /// Key text before the first `:` (list prefix stripped), trimmed of
    /// quotes; for scalars, the scalar text itself.
    key: &'a str,
    /// Value text after the first `:` (trimmed); empty when the value is a
    /// nested block or the line is a scalar.
    value: &'a str,
}

fn parse_lines(text: &str) -> Vec<Line<'_>> {
    let mut out = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let trimmed = raw.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = raw.len() - trimmed.len();
        let (list_item, content) = match trimmed.strip_prefix("- ") {
            Some(rest) => (true, rest.trim_start()),
            None => (false, trimmed),
        };
        let (scalar, key, value) = match content.split_once(':') {
            Some((k, v)) => (
                false,
                k.trim().trim_matches('"').trim_matches('\''),
                v.trim(),
            ),
            None => (true, content.trim(), ""),
        };
        out.push(Line {
            idx,
            indent,
            list_item,
            scalar,
            key,
            value,
        });
    }
    out
}

/// Value text of `key: value` at exactly `indent` (0 = top level), first
/// occurrence.
fn scalar_value<'a>(lines: &[Line<'a>], key: &str, indent: usize) -> Option<(&'a str, usize)> {
    lines
        .iter()
        .find(|l| {
            !l.list_item && !l.scalar && l.indent == indent && l.key == key && !l.value.is_empty()
        })
        .map(|l| (l.value, l.idx))
}

/// Effective names and task references of one `checks` / `commands` block.
/// Each item is either a scalar shorthand (the performedBy task name) or a
/// mapping with `name` (defaults to `performedBy`) and `performedBy`.
struct BlockNames {
    /// (effective name, line index of the occurrence)
    names: Vec<(String, usize)>,
    /// (value, line index) of every task-name-semantics reference
    /// (scalar shorthand + `performedBy:` values).
    task_refs: Vec<(String, usize)>,
}

fn collect_block_items(lines: &[Line<'_>], section_indent: usize) -> BlockNames {
    let mut names: Vec<(String, usize)> = Vec::new();
    let mut task_refs: Vec<(String, usize)> = Vec::new();
    // Per-item accumulators; a new `- ` line (or block end) flushes them.
    let mut cur_name: Option<(String, usize)> = None;
    let mut cur_performed_by: Option<(String, usize)> = None;
    let mut cur_unknown: Vec<(usize, &str)> = Vec::new();
    let flush = |names: &mut Vec<(String, usize)>,
                 name: &mut Option<(String, usize)>,
                 performed: &mut Option<(String, usize)>| {
        // Effective name: `name` if given, else the performedBy task name
        // (DeclarationOfCustomCheck: name Default.Reference(performedBy)).
        let effective = match (name.clone(), performed.clone()) {
            (Some((n, i)), _) => Some((n, i)),
            (None, Some((p, i))) => Some((p, i)),
            (None, None) => None,
        };
        if let Some(e) = effective {
            names.push(e);
        }
        *name = None;
        *performed = None;
    };
    for l in lines {
        if l.indent <= section_indent {
            break;
        }
        if l.list_item {
            flush(&mut names, &mut cur_name, &mut cur_performed_by);
            cur_unknown.clear();
            if l.scalar && !l.key.is_empty() {
                // Scalar shorthand IS the task-name reference.
                task_refs.push((l.key.to_string(), l.idx));
            }
        }
        if l.scalar {
            continue;
        }
        match l.key {
            "name" if !l.value.is_empty() => {
                cur_name = Some((unquote(l.value).to_string(), l.idx));
            }
            "performedBy" if !l.value.is_empty() => {
                let v = unquote(l.value).to_string();
                task_refs.push((v.clone(), l.idx));
                cur_performed_by = Some((v, l.idx));
            }
            k if !CHECK_COMMAND_KEYS.contains(&k) => {
                cur_unknown.push((l.idx, k));
            }
            _ => {}
        }
    }
    flush(&mut names, &mut cur_name, &mut cur_performed_by);
    BlockNames { names, task_refs }
}

fn unquote(v: &str) -> &str {
    v.trim_matches('"').trim_matches('\'')
}

/// Whole-line diagnostic at `idx` (mirrors the module.yaml rule style).
fn diag_at(text: &str, idx: usize, sev: Severity3, code: &str, msg: String) -> Diagnostic {
    line_diagnostic(idx, text.lines().nth(idx).unwrap_or(""), sev, code, msg)
}

/// Checks the `checks` / `commands` list block under `section`: unknown item
/// keys, task-name references and duplicate effective names.
fn check_check_command_block(
    section: &str,
    section_indent: usize,
    text: &str,
    lines: &[Line<'_>],
    task_names: &[String],
    out: &mut Vec<Diagnostic>,
) {
    let dup_code = if section == "checks" {
        "conflicting-check-names"
    } else {
        "conflicting-command-names"
    };
    let block = collect_block_items(lines, section_indent);
    // Task-name semantics: references must be declared tasks.
    for (value, idx) in &block.task_refs {
        if !task_names.iter().any(|t| t == value) {
            out.push(diag_at(
                text,
                *idx,
                Severity3::Error,
                "invalid-task-name-reference",
                format!(
                    "Expected a task name, got `{value}` instead. Registered task names are [{}].",
                    task_names.join(", ")
                ),
            ));
        }
    }
    // Duplicate effective names: warn on every occurrence after the first.
    for (name, idx) in &block.names {
        if let Some((_, first_idx)) = block.names.iter().find(|(n, _)| n == name)
            && idx != first_idx
        {
            out.push(diag_at(
                text,
                *idx,
                Severity3::Warning,
                dup_code,
                format!("Multiple {section} have the same name `{name}`"),
            ));
        }
    }
}

/// Task names declared under the top-level `tasks:` mapping (reuses the batch
/// C line scanner used for completion so diagnostics and completion agree).
fn declared_tasks(text: &str) -> Vec<String> {
    crate::plugincompletion::declared_task_names(text)
}

/// Offline structural checks for one `plugin.yaml` document.
pub fn check_plugin_yaml(text: &str) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let lines = parse_lines(text);
    let legal = legal_top_keys();

    // ---- unknown top-level keys ----
    for l in &lines {
        if l.indent == 0 && !l.list_item && !legal.contains(&l.key) {
            out.push(diag_at(
                text,
                l.idx,
                Severity3::Warning,
                "unknown-key",
                format!("unknown key '{}'", l.key),
            ));
        }
    }

    // ---- product.type must be jvm/amper-plugin (ReadPluginsKt.kt reports
    // UnexpectedPluginProductType when the module product differs) ----
    let product_pos = lines
        .iter()
        .position(|l| l.indent == 0 && !l.list_item && l.key == "product");
    if let Some(pos) = product_pos {
        let p = &lines[pos];
        let after = &lines[pos + 1..];
        if let Some((t, idx)) = scalar_value(after, "type", p.indent + 2)
            && t != "jvm/amper-plugin"
        {
            out.push(diag_at(
                text,
                idx,
                Severity3::Error,
                "unexpected-product-type",
                format!(
                    "Unexpected product type for plugin. Expected `jvm/amper-plugin`, got `{t}`"
                ),
            ));
        }
    }

    // ---- tasks must be registered (PluginDoesntRegisterAnyTasks, Warning) ----
    let task_names = declared_tasks(text);
    if task_names.is_empty() {
        // Position on the last document line (missing block), like the module
        // missing-product rule.
        let last = text.lines().count().saturating_sub(1);
        out.push(line_diagnostic(
            last,
            text.lines().last().unwrap_or(""),
            Severity3::Warning,
            "missing-tasks",
            "Plugin doesn't register any tasks, so it will have no effect when enabled".to_string(),
        ));
    }

    // ---- tasks.<name> registration keys ----
    let tasks_pos = lines
        .iter()
        .position(|l| l.indent == 0 && !l.list_item && l.key == "tasks");
    if let Some(pos) = tasks_pos {
        let t = &lines[pos];
        // Task-name level = the mapping children of `tasks:`; registration
        // subkeys sit exactly one 2-space step deeper. Action parameters are
        // free-form (defined by the chosen action class), so deeper levels are
        // never flagged.
        let task_indent = lines
            .iter()
            .skip(pos + 1)
            .filter(|l| l.indent > t.indent && !l.list_item)
            .map(|l| l.indent)
            .min();
        if let Some(tind) = task_indent {
            let sub_ind = tind + 2;
            for l in lines
                .iter()
                .skip(pos + 1)
                .filter(|l| !l.list_item && !l.scalar && l.indent == sub_ind)
            {
                if !TASK_KEYS.contains(&l.key) {
                    out.push(diag_at(
                        text,
                        l.idx,
                        Severity3::Warning,
                        "unknown-key",
                        format!("unknown key '{}'", l.key),
                    ));
                } else if l.key == "markOutputsAs" {
                    out.push(diag_at(
                        text,
                        l.idx,
                        Severity3::Warning,
                        "deprecated-property",
                        "`markOutputsAs` per-task property is deprecated and no longer has any \
                         effect. Use the top-level `generated:` block instead and put your \
                         generated output in the corresponding category, e.g., `sources`, \
                         `resources`, etc."
                            .to_string(),
                    ));
                }
            }
        }
    }

    // ---- checks / commands blocks ----
    for section in ["checks", "commands"] {
        let Some(pos) = lines
            .iter()
            .position(|l| l.indent == 0 && !l.list_item && l.key == section)
        else {
            continue;
        };
        let after = &lines[pos + 1..];
        check_check_command_block(
            section,
            lines[pos].indent,
            text,
            after,
            &task_names,
            &mut out,
        );
    }

    out
}

/// Offline task-action tag validation for one `plugin.yaml` document
/// (`MissingTaskActionType` / `InvalidTaskActionType` text-level residual,
/// feasibility-verdict row 48 勉强可做 + row 327 partial remains).
///
/// Official evidence (byte-verified decompile):
/// - `frontend/tree/reading/MissingTaskActionType.kt:12-34`: Error,
///   message `validation.types.tag.task.action.missing` = "Missing task
///   action function specifier. Add the
///   `!<fully-qualified-task-action-function-name>` YAML type tag to the
///   mapping. Available task action functions: {0}".
/// - `frontend/tree/reading/InvalidTaskActionType.kt:12-40`: Error, message
///   `validation.types.tag.task.action.invalid` = "The task action function
///   specifier `{0}` doesn't correspond to any available `@TaskAction`-
///   annotated top-level functions. Available task action functions: {1}".
/// - `DiagnosticsKt.formatAvailableTasks`: the available list is
///   backtick-quoted display names joined with ", ", or `` `<none>` `` when
///   empty.
///
/// Deviation (documented): the available set comes from the repo's text
/// scanner of the plugin module's `@TaskAction` Kotlin declarations
/// (`plugincompletion::cached_actions`), not the CLI schema model. Both
/// checks are therefore **gated on a non-empty available set** — when the
/// scanner finds no actions we cannot distinguish an action-less plugin
/// from a scan miss, so nothing is reported (official would report with
/// `<none>`). PSI-level parameter validation remains descoped (row 48:
/// "full task-action/type validation needs plugin UAST model").
pub fn check_plugin_yaml_actions(
    text: &str,
    actions: &[crate::plugincompletion::TaskAction],
) -> Vec<Diagnostic> {
    if actions.is_empty() {
        return Vec::new();
    }
    let available = actions
        .iter()
        .map(|a| format!("`{}`", a.qualified_name))
        .collect::<Vec<_>>()
        .join(", ");
    let mut out = Vec::new();
    let lines = parse_lines(text);
    let tasks_pos = lines
        .iter()
        .position(|l| l.indent == 0 && !l.list_item && l.key == "tasks");
    let Some(tasks_pos) = tasks_pos else {
        return out;
    };
    let t = &lines[tasks_pos];
    let task_indent = lines
        .iter()
        .skip(tasks_pos + 1)
        .filter(|l| l.indent > t.indent && !l.list_item)
        .map(|l| l.indent)
        .min();
    let Some(task_indent) = task_indent else {
        return out;
    };
    let mut i = tasks_pos + 1;
    while i < lines.len() {
        let l = &lines[i];
        if l.indent == 0 {
            break; // left the tasks block
        }
        if l.indent != task_indent || l.list_item || l.scalar {
            i += 1;
            continue;
        }
        // One task mapping: find its `action:` line (registration subkey
        // level, one 2-space step deeper than the task key).
        let action = lines[i + 1..]
            .iter()
            .take_while(|n| n.indent > l.indent)
            .find(|n| !n.list_item && !n.scalar && n.key == "action");
        match action {
            None => {
                // MissingTaskActionType: anchored on the task key line.
                out.push(diag_at(
                    text,
                    l.idx,
                    Severity3::Error,
                    "missing-task-action-type",
                    format!(
                        "Missing task action function specifier. Add the \
                         `!<fully-qualified-task-action-function-name>` YAML type tag to the \
                         mapping. Available task action functions: {available}"
                    ),
                ));
            }
            Some(a) => {
                // `action: !<Name>` — the tag is the variant selection; a
                // tag that matches no scanned @TaskAction function is
                // InvalidTaskActionType (anchored on the action line).
                let tag = a.value.trim();
                if let Some(name) = tag.strip_prefix('!').map(str::trim) {
                    // The tag may be followed by an inline mapping (`!Fqn {}`
                    // on one line); the specifier is the token after `!`.
                    let name = name
                        .split(|c: char| c.is_whitespace() || c == '{')
                        .next()
                        .unwrap_or(name)
                        .trim();
                    if !name.is_empty() && !actions.iter().any(|act| act.qualified_name == name) {
                        out.push(diag_at(
                            text,
                            a.idx,
                            Severity3::Error,
                            "invalid-task-action-type",
                            format!(
                                "The task action function specifier `{name}` doesn't correspond \
                                 to any available `@TaskAction`-annotated top-level functions. \
                                 Available task action functions: {available}"
                            ),
                        ));
                    }
                }
            }
        }
        i += 1;
    }
    out
}

/// Fold ranges for `plugin.yaml` (`AmperTaskActionTypeFoldingBuilder`): the
/// `action: !<qualified.Name>` tag lines fold (the SDK fold is line-granular;
/// the host renders the placeholder). Returns `(start_line, end_line, kind)`.
pub fn fold_ranges(text: &str) -> Vec<(u32, u32, &'static str)> {
    let mut out = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let trimmed = raw.trim_start();
        if trimmed.starts_with('#') {
            continue;
        }
        let content = trimmed.strip_prefix("- ").unwrap_or(trimmed);
        let Some((key, rest)) = content.split_once(':') else {
            continue;
        };
        if key.trim() != "action" {
            continue;
        }
        let val = rest.trim();
        let Some(tag) = val.strip_prefix('!') else {
            continue;
        };
        let qn: String = tag
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '$'))
            .collect();
        if qn.contains('.') {
            out.push((idx as u32, idx as u32, "region"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::Severity;

    fn codes(out: &[Diagnostic]) -> Vec<&str> {
        out.iter()
            .map(|d| d.code.as_deref().unwrap_or(""))
            .collect()
    }

    #[test]
    fn legal_top_keys_include_module_and_plugin_surface() {
        let keys = legal_top_keys();
        for k in [
            "product",
            "description",
            "pluginInfo",
            "tasks",
            "checks",
            "commands",
            "generated",
        ] {
            assert!(keys.contains(&k), "missing legal top key {k}");
        }
    }

    #[test]
    fn unknown_top_level_key_warns() {
        let out = check_plugin_yaml("tasks:\n  t:\n    action: !x {}\nbogus: 1\n");
        assert_eq!(codes(&out), ["unknown-key"]);
        assert_eq!(out[0].range.start.line, 3);
        assert_eq!(official_id("unknown-key"), Some("UnknownProperty"));
    }

    // ---- task-action tag validation（MissingTaskActionType / InvalidTaskActionType）----

    fn action(name: &str) -> crate::plugincompletion::TaskAction {
        crate::plugincompletion::TaskAction {
            qualified_name: name.into(),
            params: Vec::new(),
        }
    }

    #[test]
    fn invalid_action_tag_is_an_error_with_official_wording() {
        let text = "tasks:\n  t:\n    action: !com.example.Nope {}\n";
        let acts = vec![action("com.example.Build")];
        let out = check_plugin_yaml_actions(text, &acts);
        assert_eq!(codes(&out), ["invalid-task-action-type"]);
        assert_eq!(out[0].severity, Severity::Error);
        assert_eq!(out[0].range.start.line, 2);
        assert_eq!(
            out[0].message,
            "The task action function specifier `com.example.Nope` doesn't correspond to any \
             available `@TaskAction`-annotated top-level functions. Available task action \
             functions: `com.example.Build`"
        );
    }

    #[test]
    fn missing_action_is_an_error_on_the_task_key_line() {
        let text = "tasks:\n  t:\n    params: {}\n";
        let out = check_plugin_yaml_actions(text, &[action("com.example.Build")]);
        assert_eq!(codes(&out), ["missing-task-action-type"]);
        assert_eq!(out[0].severity, Severity::Error);
        assert_eq!(out[0].range.start.line, 1);
        assert_eq!(
            out[0].message,
            "Missing task action function specifier. Add the \
             `!<fully-qualified-task-action-function-name>` YAML type tag to the mapping. \
             Available task action functions: `com.example.Build`"
        );
    }

    #[test]
    fn valid_tags_and_empty_scan_produce_nothing() {
        let text = "tasks:\n  t:\n    action: !com.example.Build {}\n  u:\n    action: !com.example.Build {}\n";
        assert!(check_plugin_yaml_actions(text, &[action("com.example.Build")]).is_empty());
        // Deviation gate: an empty scanned set reports nothing (a scan miss
        // must not fabricate official errors with `<none>`).
        assert!(check_plugin_yaml_actions(text, &[]).is_empty());
        // No tasks block at all: nothing.
        assert!(check_plugin_yaml_actions("description: x\n", &[action("a.B")]).is_empty());
    }

    #[test]
    fn module_schema_keys_are_never_flagged() {
        // plugin.yaml replaces module.yaml, so module keys stay legal.
        let text =
            "product:\n  type: jvm/amper-plugin\ntasks:\n  t:\n    action: !com.example.T {}\n";
        assert!(check_plugin_yaml(text).is_empty());
    }

    #[test]
    fn unexpected_product_type_is_an_error_with_official_id() {
        let text = "product:\n  type: jvm/app\ntasks:\n  t:\n    action: !com.example.T {}\n";
        let out = check_plugin_yaml(text);
        assert_eq!(codes(&out), ["unexpected-product-type"]);
        assert_eq!(out[0].severity, Severity::Error);
        assert_eq!(out[0].range.start.line, 1);
        assert_eq!(
            official_id("unexpected-product-type"),
            Some("UnexpectedPluginProductType")
        );
    }

    #[test]
    fn missing_or_empty_tasks_warns() {
        let out = check_plugin_yaml("description: demo\n");
        assert_eq!(codes(&out), ["missing-tasks"]);
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(
            official_id("missing-tasks"),
            Some("PluginDoesntRegisterAnyTasks")
        );
        let out2 = check_plugin_yaml("tasks: {}\n");
        assert_eq!(codes(&out2), ["missing-tasks"]);
    }

    #[test]
    fn unknown_task_subkey_warns_but_action_params_are_free() {
        let text = "tasks:\n  t:\n    action: !com.example.T\n      myParam: 1\n    bogus: 2\n";
        let out = check_plugin_yaml(text);
        assert_eq!(codes(&out), ["unknown-key"]);
        assert_eq!(out[0].range.start.line, 4, "bogus at task level only");
    }

    #[test]
    fn mark_outputs_as_is_deprecated() {
        let text =
            "tasks:\n  t:\n    action: !com.example.T {}\n    markOutputsAs:\n      - sources\n";
        let out = check_plugin_yaml(text);
        assert_eq!(codes(&out), ["deprecated-property"]);
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(official_id("deprecated-property"), None);
    }

    #[test]
    fn task_name_references_are_validated() {
        let text = "tasks:\n  say:\n    action: !com.example.Say {}\nchecks:\n  - say\n  - nope\ncommands:\n  - performedBy: alsoNope\n";
        let out = check_plugin_yaml(text);
        assert_eq!(
            codes(&out),
            ["invalid-task-name-reference", "invalid-task-name-reference"]
        );
        assert_eq!(out[0].range.start.line, 5);
        assert_eq!(out[1].range.start.line, 7);
        assert_eq!(
            official_id("invalid-task-name-reference"),
            Some("InvalidCheckerTaskName")
        );
        assert!(out[0].message.contains("nope"));
    }

    #[test]
    fn duplicate_check_and_command_names_warn() {
        let text = "tasks:\n  a:\n    action: !com.example.A {}\n  b:\n    action: !com.example.B {}\nchecks:\n  - performedBy: a\n    name: same\n  - performedBy: b\n    name: same\ncommands:\n  - performedBy: a\n  - performedBy: a\n";
        let out = check_plugin_yaml(text);
        let cs = codes(&out);
        assert!(cs.contains(&"conflicting-check-names"), "{cs:?}");
        assert!(cs.contains(&"conflicting-command-names"), "{cs:?}");
        assert_eq!(
            official_id("conflicting-check-names"),
            Some("ConflictingCheckNames")
        );
        assert_eq!(
            official_id("conflicting-command-names"),
            Some("ConflictingCommandNames")
        );
    }

    #[test]
    fn folds_action_tags_containing_a_dot() {
        let text = "tasks:\n  a:\n    action: !com.example.Gen {}\n  b:\n    action: !local {}\nchecks:\n  - a\n";
        assert_eq!(fold_ranges(text), vec![(2u32, 2u32, "region")]);
        assert!(fold_ranges("tasks:\n  a:\n    action: !solo\n").is_empty());
    }
}
