//! `kt-generate-module-skeleton`: right-click a module directory in the
//! project view to fill in the minimal runnable source skeleton described by
//! its `module.yaml`.
//!
//! Flow: take the selected path (or command arg), walk up to the nearest
//! `module.yaml` inside the project root, parse its product type/platforms
//! (reusing `model::parse_module_yaml`), pick the matching template group
//! from `skeleton_templates` (verbatim bodies from
//! `generators/kotlin-toolchain.toml`), render placeholders, then write only
//! the files that do not exist yet (`Project::exists` / `Project::write_file`;
//! never `host::fs`). Ktor/Spring/Android also merge the missing `settings`
//! leaves and dependency items from the template's `module.yaml` into the
//! existing `module.yaml` with text-level insertion (user order and values
//! are preserved; nothing is overwritten). A result notification lists the
//! added files, skipped files, and the merged `module.yaml` sections.

use crate::model::parse_module_yaml;
use crate::skeleton_templates::*;
use openidea_plugin::{Error, Invocation, NotificationLevel, host};
use serde_yaml::Value;

/// plugin.toml `[[contributes.commands]]` id (also enforced by a test).
#[cfg(test)]
pub const COMMAND_ID: &str = "kt-generate-module-skeleton";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedFile {
    pub target: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    pub files: Vec<PlannedFile>,
    /// `jvm/lib` or `kmp/lib` without platforms: only ensure src/ + test/
    /// exist (via `.gitkeep`, since the SDK has no empty-directory API).
    pub dirs_only: bool,
    /// Template module.yaml whose missing settings/dependencies should be
    /// merged into the user's module.yaml (Ktor / Spring / Android).
    pub module_template_yaml: Option<String>,
    /// Declared KMP platforms with no actual template body.
    pub unsupported_platforms: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanResult {
    Supported(Plan),
    Unsupported(String),
}

/// Pure planning core: decide which files to write and which module.yaml
/// additions are needed for a module. `module_path` is only used for
/// `parse_module_yaml` error text.
pub fn plan_skeleton(
    module_id: &str,
    module_yaml: &str,
    module_path: &str,
) -> Result<PlanResult, String> {
    let module = parse_module_yaml(module_yaml, module_path)?;
    let Some(raw_type) = raw_product_type(module_yaml) else {
        return Ok(PlanResult::Unsupported("该类型暂不支持骨架生成".into()));
    };
    match raw_type.as_str() {
        "jvm/app" => {
            let ktor = feature_enabled(module_yaml, "ktor");
            let spring = feature_enabled(module_yaml, "springBoot");
            let compose = feature_enabled(module_yaml, "compose");
            if ktor && spring {
                return Ok(PlanResult::Unsupported(
                    "该类型暂不支持骨架生成（settings.ktor 与 settings.springBoot 同时启用）"
                        .into(),
                ));
            }
            if ktor {
                // CLI 0.15.0 / generator TOML ktor-server ships only the four
                // files below (no test/ApplicationTest.kt); no test body is
                // invented here.
                let files = render_files(module_id, KTOR_SERVER_FILES, &[]);
                let tpl = render_template(KTOR_SERVER_MODULE_YAML, module_id, &[]);
                Ok(PlanResult::Supported(Plan {
                    files,
                    dirs_only: false,
                    module_template_yaml: Some(tpl),
                    unsupported_platforms: Vec::new(),
                }))
            } else if spring {
                let files = render_files(module_id, SPRING_BOOT_FILES, &[]);
                let tpl = render_template(SPRING_BOOT_MODULE_YAML, module_id, &[]);
                Ok(PlanResult::Supported(Plan {
                    files,
                    dirs_only: false,
                    module_template_yaml: Some(tpl),
                    unsupported_platforms: Vec::new(),
                }))
            } else if compose {
                Ok(PlanResult::Unsupported(
                    "该类型暂不支持骨架生成（settings.compose）".into(),
                ))
            } else {
                Ok(PlanResult::Supported(Plan {
                    files: render_files(module_id, JVM_CLI_FILES, &[]),
                    dirs_only: false,
                    module_template_yaml: None,
                    unsupported_platforms: Vec::new(),
                }))
            }
        }
        "kmp/lib" => {
            let platforms = module.platforms.unwrap_or_default();
            if platforms.iter().all(|p| p.trim().is_empty()) {
                return Ok(PlanResult::Supported(Plan {
                    dirs_only: true,
                    ..Plan::default()
                }));
            }
            let mut wanted: Vec<&'static str> = Vec::new();
            let mut unsupported = Vec::new();
            for p in &platforms {
                let p = p.trim();
                if p.is_empty() {
                    continue;
                }
                match kmp_template_platform(p) {
                    Some(key) => {
                        if !wanted.contains(&key) {
                            wanted.push(key);
                        }
                    }
                    None => {
                        if !unsupported.iter().any(|u| u == p) {
                            unsupported.push(p.to_string());
                        }
                    }
                }
            }
            let mut files = Vec::new();
            for tpl in KMP_LIBRARY_FILES {
                let include = tpl.target == "src/World.kt"
                    || tpl.target == "test/LibWorldTest.kt"
                    || tpl
                        .target
                        .strip_prefix("src@")
                        .and_then(|rest| rest.split('/').next())
                        .is_some_and(|key| wanted.contains(&key));
                if include {
                    files.push(render_file(module_id, tpl, &[]));
                }
            }
            Ok(PlanResult::Supported(Plan {
                files,
                dirs_only: false,
                module_template_yaml: None,
                unsupported_platforms: unsupported,
            }))
        }
        "jvm/lib" => Ok(PlanResult::Supported(Plan {
            dirs_only: true,
            ..Plan::default()
        })),
        "android/app" => Ok(PlanResult::Supported(Plan {
            files: render_files(module_id, ANDROID_APP_FILES, &["p-android"]),
            dirs_only: false,
            module_template_yaml: Some(android_module_template(module_id)),
            unsupported_platforms: Vec::new(),
        })),
        "ios/app" => Ok(PlanResult::Supported(Plan {
            files: render_files(module_id, IOS_APP_FILES, &["p-ios"]),
            dirs_only: false,
            module_template_yaml: None,
            unsupported_platforms: Vec::new(),
        })),
        "wasm-js/app" => Ok(PlanResult::Supported(Plan {
            files: render_files(module_id, WASM_JS_APP_FILES, &["p-web"]),
            dirs_only: false,
            module_template_yaml: None,
            unsupported_platforms: Vec::new(),
        })),
        _ => Ok(PlanResult::Unsupported("该类型暂不支持骨架生成".into())),
    }
}

fn kmp_template_platform(platform: &str) -> Option<&'static str> {
    match platform {
        "android" => Some("android"),
        "jvm" => Some("jvm"),
        "ios" | "iosArm64" | "iosSimulatorArm64" | "iosX64" => Some("ios"),
        _ => None,
    }
}

fn raw_product_type(text: &str) -> Option<String> {
    let value: Value = serde_yaml::from_str(text).ok()?;
    let product = value.get("product")?;
    match product {
        Value::String(s) => Some(s.clone()),
        Value::Mapping(map) => map
            .get(Value::String("type".into()))
            .and_then(Value::as_str)
            .map(str::to_string),
        _ => None,
    }
}

/// Whether `settings.<feature>` is enabled in the module.yaml text. Accepts
/// the official shorthand forms (`ktor: enabled`, `ktor: true`,
/// `ktor: {enabled: true}` / `ktor:\n  enabled: true`).
fn feature_enabled(text: &str, feature: &str) -> bool {
    let Ok(value) = serde_yaml::from_str::<Value>(text) else {
        return false;
    };
    let Some(entry) = value
        .get("settings")
        .and_then(Value::as_mapping)
        .and_then(|map| map.get(Value::String(feature.to_string())))
    else {
        return false;
    };
    match entry {
        Value::Bool(b) => *b,
        Value::String(s) => matches!(s.as_str(), "enabled" | "true"),
        Value::Mapping(map) => match map.get(Value::String("enabled".into())) {
            Some(Value::Bool(b)) => *b,
            Some(Value::String(s)) => matches!(s.as_str(), "true" | "enabled"),
            _ => false,
        },
        _ => false,
    }
}

/// Valid reverse-DNS package check matching the wizard's project-id pattern
/// (`^[a-z][a-z0-9]*(\.[a-z][a-z0-9]*)+$`, first segment not java/kotlin).
pub fn is_valid_package(id: &str) -> bool {
    let parts: Vec<&str> = id.split('.').collect();
    if parts.len() < 2 {
        return false;
    }
    let valid_segment = |s: &str| {
        let mut chars = s.chars();
        matches!(chars.next(), Some(c) if c.is_ascii_lowercase())
            && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    };
    parts.iter().all(|s| valid_segment(s)) && !matches!(parts[0], "java" | "kotlin")
}

fn render_files(module_id: &str, templates: &[TemplateFile], flags: &[&str]) -> Vec<PlannedFile> {
    templates
        .iter()
        .map(|tpl| render_file(module_id, tpl, flags))
        .collect()
}

fn render_file(module_id: &str, tpl: &TemplateFile, flags: &[&str]) -> PlannedFile {
    PlannedFile {
        target: tpl.target.to_string(),
        content: render_template(tpl.content, module_id, flags),
    }
}

/// Android's module.yaml template, rendered for merging. When the module id
/// is not a valid package, the package-dependent keys (`applicationId`,
/// `namespace`) are dropped instead of emitting an invalid package.
fn android_module_template(module_id: &str) -> String {
    let mut rendered = render_conditionals(ANDROID_APP_MODULE_YAML, &["p-android"]);
    if is_valid_package(module_id) {
        rendered = rendered.replace("{{package}}", module_id);
    } else {
        rendered = rendered
            .lines()
            .filter(|line| {
                !line.contains("applicationId: {{package}}")
                    && !line.contains("namespace: {{package}}")
            })
            .collect::<Vec<_>>()
            .join("\n");
        rendered.push('\n');
    }
    rendered.replace("{{name}}", module_id)
}

/// Render one template body: expand `{{#if ...}}` conditionals, substitute
/// `{{package}}` / `{{name}}`. When the module id is not a valid reverse-DNS
/// package, source files fall back to the package-less template shape (the
/// `package {{package}}` line is dropped; remaining placeholder occurrences
/// use the module id).
pub fn render_template(content: &str, module_id: &str, flags: &[&str]) -> String {
    let mut rendered = render_conditionals(content, flags);
    if is_valid_package(module_id) {
        rendered = rendered.replace("{{package}}", module_id);
    } else {
        rendered = strip_package_declaration(&rendered);
        rendered = rendered.replace("{{package}}", module_id);
    }
    rendered.replace("{{name}}", module_id)
}

fn strip_package_declaration(text: &str) -> String {
    let mut out = String::new();
    let mut skip_next_blank = false;
    for chunk in text.split_inclusive('\n') {
        let line = chunk.trim_end_matches(['\r', '\n']);
        if line.trim() == "package {{package}}" {
            skip_next_blank = true;
            continue;
        }
        if skip_next_blank && line.trim().is_empty() {
            skip_next_blank = false;
            continue;
        }
        skip_next_blank = false;
        out.push_str(chunk);
    }
    out
}

fn render_conditionals(text: &str, flags: &[&str]) -> String {
    let mut pos = 0;
    render_cond_inner(text, &mut pos, true, flags)
}

fn render_cond_inner(text: &str, pos: &mut usize, emit: bool, flags: &[&str]) -> String {
    let mut out = String::new();
    while *pos < text.len() {
        let rest = &text[*pos..];
        if rest.starts_with("{{/if}}") {
            *pos += "{{/if}}".len();
            break;
        }
        if let Some(after) = rest.strip_prefix("{{#if ")
            && let Some(end) = after.find("}}")
        {
            let expr = after[..end].trim();
            *pos += "{{#if ".len() + end + 2;
            let truth = emit && eval_condition(expr, flags);
            let inner = render_cond_inner(text, pos, truth, flags);
            if truth {
                out.push_str(&inner);
            }
            continue;
        }
        let Some(ch) = rest.chars().next() else {
            break;
        };
        if emit {
            out.push(ch);
        }
        *pos += ch.len_utf8();
    }
    out
}

fn eval_condition(expr: &str, flags: &[&str]) -> bool {
    if let Some(flag) = expr.strip_suffix("!=true") {
        !flags.contains(&flag.trim())
    } else {
        flags.contains(&expr)
    }
}

// ---- module.yaml merging (text-level, preserving user formatting) ----

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingAdd {
    pub path: Vec<String>,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepAdd {
    pub section: String,
    pub item: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MergeReport {
    /// Dotted settings paths added, e.g. `settings.ktor`,
    /// `settings.jvm.mainClass`.
    pub settings_added: Vec<String>,
    /// Dependency items added per section (`dependencies`,
    /// `test-dependencies`).
    pub deps_added: Vec<(String, Vec<String>)>,
    /// Additions that could not be inserted safely (non-block/inline shapes).
    pub skipped: Vec<String>,
}

/// Extract the settings leaves and dependency items declared by a template
/// module.yaml.
pub fn collect_template_adds(
    template_yaml: &str,
) -> Result<(Vec<SettingAdd>, Vec<DepAdd>), String> {
    let value: Value = serde_yaml::from_str(template_yaml)
        .map_err(|e| format!("parsing template module.yaml: {e}"))?;
    let mut settings = Vec::new();
    if let Some(map) = value.get("settings").and_then(Value::as_mapping) {
        for (key, val) in map {
            let Some(key) = key.as_str() else {
                continue;
            };
            let path = vec![key.to_string()];
            flatten_settings(&path, val, &mut settings);
        }
    }
    let mut deps = Vec::new();
    for section in ["dependencies", "test-dependencies"] {
        if let Some(Value::Sequence(seq)) = value.get(section) {
            for item in seq {
                if let Some(item) = item.as_str() {
                    deps.push(DepAdd {
                        section: section.to_string(),
                        item: item.to_string(),
                    });
                }
            }
        }
    }
    Ok((settings, deps))
}

fn flatten_settings(path: &[String], value: &Value, out: &mut Vec<SettingAdd>) {
    match value {
        Value::Mapping(map) => {
            for (key, val) in map {
                let Some(key) = key.as_str() else {
                    continue;
                };
                let mut next = path.to_vec();
                next.push(key.to_string());
                flatten_settings(&next, val, out);
            }
        }
        Value::Null => {}
        Value::String(s) => out.push(SettingAdd {
            path: path.to_vec(),
            value: s.clone(),
        }),
        Value::Bool(b) => out.push(SettingAdd {
            path: path.to_vec(),
            value: if *b { "true" } else { "false" }.to_string(),
        }),
        Value::Number(n) => out.push(SettingAdd {
            path: path.to_vec(),
            value: n.to_string(),
        }),
        Value::Sequence(_) | Value::Tagged(_) => {}
    }
}

fn setting_path_exists(user: &Value, path: &[String]) -> bool {
    let Some(mut current) = user.get("settings") else {
        return false;
    };
    for key in path {
        let Some(next) = current
            .as_mapping()
            .and_then(|map| map.get(Value::String(key.clone())))
        else {
            return false;
        };
        current = next;
    }
    true
}

fn dep_item_exists(user: &Value, section: &str, item: &str) -> bool {
    match user.get(section) {
        None | Some(Value::Null) => false,
        Some(Value::Sequence(seq)) => seq
            .iter()
            .any(|entry| entry.as_str().is_some_and(|s| s.trim() == item.trim())),
        // Unknown shape (map/scalar): do not touch that section.
        Some(_) => true,
    }
}

/// Merge the template's missing settings leaves and dependency items into the
/// user's module.yaml. Existing keys/items are never overwritten; additions
/// are inserted textually at the end of the matching block so existing order
/// and formatting stay intact.
pub fn merge_module_yaml(
    user_yaml: &str,
    template_yaml: &str,
) -> Result<(String, MergeReport), String> {
    let user_value: Value =
        serde_yaml::from_str(user_yaml).map_err(|e| format!("parsing module.yaml: {e}"))?;
    let (settings, deps) = collect_template_adds(template_yaml)?;
    let missing_settings: Vec<SettingAdd> = settings
        .into_iter()
        .filter(|add| !setting_path_exists(&user_value, &add.path))
        .collect();
    let missing_deps: Vec<DepAdd> = deps
        .into_iter()
        .filter(|add| !dep_item_exists(&user_value, &add.section, &add.item))
        .collect();
    if missing_settings.is_empty() && missing_deps.is_empty() {
        return Ok((user_yaml.to_string(), MergeReport::default()));
    }

    let mut doc = TextDoc::parse(user_yaml);
    let mut report = MergeReport::default();
    for add in &missing_settings {
        if insert_setting(&mut doc, add) {
            report
                .settings_added
                .push(format!("settings.{}", add.path.join(".")));
        } else {
            report
                .skipped
                .push(format!("settings.{}", add.path.join(".")));
        }
    }
    for add in &missing_deps {
        if insert_dep_item(&mut doc, add) {
            add_dep_report(&mut report, &add.section, &add.item);
        } else {
            report
                .skipped
                .push(format!("{}: {}", add.section, add.item));
        }
    }
    let new_text = doc.text();
    if serde_yaml::from_str::<Value>(&new_text).is_err() {
        return Err("module.yaml merge produced invalid YAML; left unchanged".into());
    }
    Ok((new_text, report))
}

fn add_dep_report(report: &mut MergeReport, section: &str, item: &str) {
    if let Some((_, items)) = report.deps_added.iter_mut().find(|(s, _)| s == section) {
        items.push(item.to_string());
    } else {
        report
            .deps_added
            .push((section.to_string(), vec![item.to_string()]));
    }
}

struct TextDoc {
    lines: Vec<String>,
    eol: &'static str,
    trailing_newline: bool,
}

impl TextDoc {
    fn parse(text: &str) -> Self {
        let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let trailing_newline = text.ends_with('\n');
        let mut lines: Vec<String> = text
            .split('\n')
            .map(|line| line.strip_suffix('\r').unwrap_or(line).to_string())
            .collect();
        if trailing_newline {
            lines.pop();
        }
        Self {
            lines,
            eol,
            trailing_newline,
        }
    }

    fn text(&self) -> String {
        let mut out = self.lines.join(self.eol);
        if self.trailing_newline {
            out.push_str(self.eol);
        }
        out
    }

    fn top_key_index(&self, key: &str) -> Option<usize> {
        self.lines
            .iter()
            .position(|line| top_level_key(line) == Some(key))
    }

    fn section_end(&self, start: usize) -> usize {
        for (i, line) in self.lines.iter().enumerate().skip(start + 1) {
            if !line.trim().is_empty()
                && !line.trim_start().starts_with('#')
                && !line.starts_with(' ')
                && !line.starts_with('\t')
            {
                return i;
            }
        }
        self.lines.len()
    }

    fn last_nonblank(&self, start: usize, end: usize) -> usize {
        let mut last = start;
        for (i, line) in self.lines.iter().enumerate().take(end).skip(start) {
            if !line.trim().is_empty() {
                last = i;
            }
        }
        last
    }

    fn child_indent(&self, start: usize, end: usize, default: usize) -> usize {
        for line in self.lines.iter().take(end).skip(start + 1) {
            let trimmed = line.trim_start();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let indent = line.len() - trimmed.len();
            if indent > 0 {
                return indent;
            }
        }
        default
    }

    fn append_section(&mut self, key: &str, body: &[String]) {
        if !self.lines.is_empty() && !self.lines.last().is_some_and(|l| l.trim().is_empty()) {
            self.lines.push(String::new());
        }
        self.lines.push(format!("{key}:"));
        self.lines.extend(body.iter().cloned());
        self.trailing_newline = true;
    }
}

fn top_level_key(line: &str) -> Option<&str> {
    if line.starts_with(' ') || line.starts_with('\t') {
        return None;
    }
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
        return None;
    }
    let colon = trimmed.find(':')?;
    let key = trimmed[..colon].trim_end();
    if key.is_empty() { None } else { Some(key) }
}

fn line_indent(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ' || *c == '\t').count()
}

fn strip_yaml_comment(value: &str) -> &str {
    match value.find('#') {
        Some(idx) => &value[..idx],
        None => value,
    }
}

fn header_inline_value(line: &str) -> &str {
    let after = line.split_once(':').map(|(_, rest)| rest).unwrap_or("");
    strip_yaml_comment(after).trim()
}

fn render_setting_lines(path: &[String], value: &str, base_indent: usize) -> Vec<String> {
    let mut out = Vec::new();
    if path.is_empty() {
        return out;
    }
    for (i, key) in path[..path.len() - 1].iter().enumerate() {
        out.push(format!("{}{}:", " ".repeat(base_indent + i * 2), key));
    }
    let last_indent = base_indent + (path.len() - 1) * 2;
    out.push(format!(
        "{}{}: {}",
        " ".repeat(last_indent),
        path[path.len() - 1],
        value
    ));
    out
}

fn insert_setting(doc: &mut TextDoc, add: &SettingAdd) -> bool {
    let Some(settings_start) = doc.top_key_index("settings") else {
        let body = render_setting_lines(&add.path, &add.value, 2);
        doc.append_section("settings", &body);
        return true;
    };
    let settings_end = doc.section_end(settings_start);
    if !header_inline_value(&doc.lines[settings_start]).is_empty() {
        return false;
    }
    let base_indent = doc.child_indent(settings_start, settings_end, 2);
    if add.path.len() == 1 {
        let pos = doc.last_nonblank(settings_start, settings_end) + 1;
        let line = format!("{}{}: {}", " ".repeat(base_indent), add.path[0], add.value);
        doc.lines.insert(pos, line);
        return true;
    }
    // Nested path: look for an existing direct child block for path[0].
    let parent = &add.path[0];
    let mut child_header = None;
    for (i, line) in doc
        .lines
        .iter()
        .enumerate()
        .take(settings_end)
        .skip(settings_start + 1)
    {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if line_indent(line) != base_indent {
            continue;
        }
        let Some((key, _)) = trimmed.split_once(':') else {
            continue;
        };
        if key.trim() == parent {
            child_header = Some(i);
            break;
        }
    }
    if let Some(child_idx) = child_header {
        if !header_inline_value(&doc.lines[child_idx]).is_empty() {
            return false;
        }
        let child_end = {
            let mut end = settings_end;
            for (i, line) in doc
                .lines
                .iter()
                .enumerate()
                .take(settings_end)
                .skip(child_idx + 1)
            {
                if line.trim().is_empty() || line.trim_start().starts_with('#') {
                    continue;
                }
                if line_indent(line) <= base_indent {
                    end = i;
                    break;
                }
            }
            end
        };
        let nested_indent = doc.child_indent(child_idx, child_end, base_indent + 2);
        let body = render_setting_lines(&add.path[1..], &add.value, nested_indent);
        let pos = doc.last_nonblank(child_idx, child_end) + 1;
        for (offset, line) in body.into_iter().enumerate() {
            doc.lines.insert(pos + offset, line);
        }
        true
    } else {
        let body = render_setting_lines(&add.path, &add.value, base_indent);
        let pos = doc.last_nonblank(settings_start, settings_end) + 1;
        for (offset, line) in body.into_iter().enumerate() {
            doc.lines.insert(pos + offset, line);
        }
        true
    }
}

fn insert_dep_item(doc: &mut TextDoc, add: &DepAdd) -> bool {
    let Some(start) = doc.top_key_index(&add.section) else {
        doc.append_section(&add.section, &[format!("  - {}", add.item)]);
        return true;
    };
    let end = doc.section_end(start);
    let header = doc.lines[start].clone();
    let inline = header_inline_value(&header);
    if inline.starts_with('[') && inline.ends_with(']') {
        // Flow list: insert before the closing bracket, preserving the rest.
        let colon = match header.find(':') {
            Some(i) => i,
            None => return false,
        };
        let detail = &header[colon + 1..];
        let comment_at = detail.find('#').unwrap_or(detail.len());
        let code = &detail[..comment_at];
        let Some(open) = code.find('[') else {
            return false;
        };
        let Some(close) = code.rfind(']') else {
            return false;
        };
        let inner = code[open + 1..close].trim();
        let new_inner = if inner.is_empty() {
            add.item.clone()
        } else {
            format!("{inner}, {}", add.item)
        };
        let new_header = format!(
            "{}{}[{}]{}",
            &header[..=colon],
            &detail[..open],
            new_inner,
            &detail[close + 1..]
        );
        doc.lines[start] = new_header;
        return true;
    }
    if !inline.is_empty() {
        return false;
    }
    let mut item_indent = 2usize;
    for line in doc.lines.iter().take(end).skip(start + 1) {
        let trimmed = line.trim_start();
        if trimmed.starts_with("- ") {
            item_indent = line_indent(line);
            break;
        }
    }
    let pos = doc.last_nonblank(start, end) + 1;
    doc.lines
        .insert(pos, format!("{}- {}", " ".repeat(item_indent), add.item));
    true
}

// ---- module discovery + command entry ----

/// Walk upward from `selection` (a directory or file) to the nearest
/// `module.yaml`, never leaving the project root. Returns the module
/// directory and its module.yaml text.
pub fn find_module_yaml(
    root: &str,
    selection: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Option<(String, String)> {
    let norm = |p: &str| p.replace('\\', "/");
    let root = norm(root).trim_end_matches('/').to_string();
    let path = norm(selection).trim_end_matches('/').to_string();
    if path.is_empty() {
        return None;
    }
    if !root.is_empty() && path != root && !path.starts_with(&format!("{root}/")) {
        return None;
    }
    let mut dir = if path == "module.yaml" || path.ends_with("/module.yaml") {
        path.rsplit_once('/')
            .map(|(d, _)| d.to_string())
            .unwrap_or_default()
    } else {
        path
    };
    let inside_root =
        |dir: &str| root.is_empty() || dir == root || dir.starts_with(&format!("{root}/"));
    loop {
        if inside_root(&dir)
            && let Some(text) = read(&format!("{dir}/module.yaml"))
        {
            return Some((dir, text));
        }
        if dir == root || dir.is_empty() {
            return None;
        }
        let parent = dir
            .rsplit_once('/')
            .map(|(p, _)| p.to_string())
            .unwrap_or_default();
        if parent == dir {
            return None;
        }
        dir = parent;
    }
}

pub fn module_id_of(module_dir: &str) -> String {
    module_dir
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("root")
        .to_string()
}

pub fn format_merge_report(report: &MergeReport) -> String {
    let mut parts = Vec::new();
    if !report.settings_added.is_empty() {
        parts.push(format!(
            "补 settings 段：{}",
            report.settings_added.join(", ")
        ));
    }
    for (section, items) in &report.deps_added {
        parts.push(format!("补 {section} 段：{}", items.join(", ")));
    }
    if parts.is_empty() {
        parts.push("无需补齐".into());
    }
    if !report.skipped.is_empty() {
        parts.push(format!("跳过：{}", report.skipped.join(", ")));
    }
    parts.join("；")
}

/// Shared write core of the skeleton flow: merge the template's missing
/// settings/deps into the module.yaml (when the plan carries one), write the
/// planned files without ever overwriting existing ones, and collect the
/// report. Used by `kt-generate-module-skeleton` and `kt-new-module`.
/// Returns `(added, skipped, merged_yaml_text, notes, merge_report)`.
pub fn write_skeleton_plan(
    project: &host::Project,
    module_dir: &str,
    yaml_path: &str,
    yaml_text: &str,
    plan: &Plan,
) -> Result<SkeletonWriteReport, Error> {
    let mut merge_report = MergeReport::default();
    let mut merged_text: Option<String> = None;
    if let Some(template_yaml) = &plan.module_template_yaml {
        match merge_module_yaml(yaml_text, template_yaml) {
            Ok((new_text, report)) => {
                if new_text != yaml_text {
                    merged_text = Some(new_text);
                }
                merge_report = report;
            }
            Err(e) => merge_report.skipped.push(e),
        }
    }

    let mut added: Vec<String> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    if plan.dirs_only {
        for dir in ["src", "test"] {
            let dir_path = format!("{module_dir}/{dir}");
            if project.exists(&dir_path).unwrap_or(false) {
                skipped.push(format!("{dir}/"));
            } else {
                let target = format!("{dir}/.gitkeep");
                let full = format!("{module_dir}/{target}");
                project.write_file(&full, "")?;
                added.push(target);
            }
        }
        notes.push("SDK 无空目录操作，用 .gitkeep 占位创建 src/ 与 test/".into());
    }
    for file in &plan.files {
        let full = format!("{module_dir}/{}", file.target);
        if project.exists(&full).unwrap_or(false) {
            skipped.push(file.target.clone());
        } else {
            project.write_file(&full, &file.content)?;
            added.push(file.target.clone());
        }
    }
    if let Some(text) = &merged_text {
        project.write_file(yaml_path, text)?;
    }
    if !plan.unsupported_platforms.is_empty() {
        notes.push(format!(
            "模板无 actual 正文的平台（未生成）：{}",
            plan.unsupported_platforms.join(", ")
        ));
    }
    Ok((added, skipped, merged_text, notes, merge_report))
}

/// Report of [`write_skeleton_plan`]:
/// `(added, skipped, merged_yaml_text, notes, merge_report)`.
pub type SkeletonWriteReport = (
    Vec<String>,
    Vec<String>,
    Option<String>,
    Vec<String>,
    MergeReport,
);

pub fn generate_skeleton_command(
    ctx: &Invocation,
    arg: Option<&str>,
) -> Result<Option<String>, Error> {
    let project = ctx
        .project()
        .ok_or("kt-generate-module-skeleton needs an open project window")?;
    let root = project.root().unwrap_or_default();
    let path = arg
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            ctx.selected_paths()
                .into_iter()
                .find(|p| !p.trim().is_empty())
        })
        .unwrap_or_default();
    if path.is_empty() {
        host::notify(
            NotificationLevel::Info,
            "Kotlin Toolchain",
            "Select a module directory in the project view first",
        );
        return Ok(None);
    }
    let read = |p: &str| project.read_file(p).ok();
    let Some((module_dir, yaml_text)) = find_module_yaml(&root, &path, &read) else {
        host::notify(
            NotificationLevel::Info,
            "Kotlin Toolchain",
            "No Kotlin Toolchain module found (no module.yaml upward from the selection)",
        );
        return Ok(None);
    };
    let module_id = module_id_of(&module_dir);
    let yaml_path = format!("{module_dir}/module.yaml");
    let plan = match plan_skeleton(&module_id, &yaml_text, &yaml_path) {
        Ok(PlanResult::Supported(plan)) => plan,
        Ok(PlanResult::Unsupported(message)) => {
            host::notify(NotificationLevel::Info, "Kotlin Toolchain", &message);
            return Ok(Some(message));
        }
        Err(e) => {
            host::notify(
                NotificationLevel::Warning,
                "Kotlin Toolchain",
                &format!("Cannot generate module skeleton: {e}"),
            );
            return Ok(None);
        }
    };

    let (added, skipped, _merged_text, notes, merge_report) =
        write_skeleton_plan(&project, &module_dir, &yaml_path, &yaml_text, &plan)?;
    let added_desc = if added.is_empty() {
        "（无）".to_string()
    } else {
        added.join(", ")
    };
    let skipped_desc = if skipped.is_empty() {
        "（无）".to_string()
    } else {
        skipped.join(", ")
    };
    let mut summary = format!(
        "新增 {} 个文件：{}；跳过 {} 个已存在：{}",
        added.len(),
        added_desc,
        skipped.len(),
        skipped_desc
    );
    if plan.module_template_yaml.is_some() {
        summary.push_str(&format!(
            "；module.yaml {}",
            format_merge_report(&merge_report)
        ));
    }
    if !notes.is_empty() {
        summary.push_str(&format!("；{}", notes.join("；")));
    }
    host::notify(NotificationLevel::Info, "Kotlin Toolchain", &summary);
    Ok(Some(summary))
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    const GENERATOR_TOML: &str = include_str!("../generators/kotlin-toolchain.toml");

    fn generator_entry(path: &str, template: &str, extra: Option<(&str, &str)>) -> String {
        // The worktree may check the TOML out with CRLF (core.autocrlf); the
        // template constants carry the committed LF bodies.
        let toml = GENERATOR_TOML.replace("\r\n", "\n");
        let mut matched_blocks = Vec::new();
        for block in toml.split("\n[[files]]\n") {
            if !block.contains("path = \"") {
                continue;
            }
            let Some(path_line) = block
                .lines()
                .find(|l| l.trim_start().starts_with("path = "))
            else {
                continue;
            };
            let declared_path = path_line
                .split_once('"')
                .and_then(|(_, rest)| rest.rsplit_once('"').map(|(p, _)| p))
                .unwrap_or("");
            if declared_path != path {
                continue;
            }
            let when_line = block
                .lines()
                .find(|l| l.trim_start().starts_with("when = "))
                .unwrap_or("");
            let template_ok = when_line.contains(&format!("template = \"{template}\""))
                || when_line.contains(&format!("\"{template}\""));
            if !template_ok {
                continue;
            }
            match extra {
                Some((key, val)) => {
                    if !when_line.contains(&format!("{key} = \"{val}\"")) {
                        continue;
                    }
                }
                None => {
                    // Plain template entries must not also carry a platform
                    // checkbox condition (those are distinct [[files]] rows).
                    if when_line.contains("p-android")
                        || when_line.contains("p-ios")
                        || when_line.contains("p-web")
                        || when_line.contains("p-desktop")
                        || when_line.contains("p-server")
                    {
                        continue;
                    }
                }
            }
            let start = block
                .find("content = '''\n")
                .map(|i| i + "content = '''\n".len());
            let Some(start) = start else {
                continue;
            };
            let Some(end) = block[start..].rfind("\n'''") else {
                continue;
            };
            // The TOML multiline literal keeps the newline before the closing
            // `'''` as the body's trailing newline (tomllib returns it too).
            matched_blocks.push(block[start..start + end + 1].to_string());
        }
        assert_eq!(
            matched_blocks.len(),
            1,
            "generator entry path={path:?} template={template:?} extra={extra:?}"
        );
        matched_blocks.remove(0)
    }

    #[test]
    fn templates_match_generator_toml() {
        let groups: [(&[TemplateFile], &str); 7] = [
            (JVM_CLI_FILES, "jvm-cli"),
            (KMP_LIBRARY_FILES, "kmp-library"),
            (KTOR_SERVER_FILES, "ktor-server"),
            (SPRING_BOOT_FILES, "spring-boot-kotlin"),
            (ANDROID_APP_FILES, "kmp-app"),
            (IOS_APP_FILES, "kmp-app"),
            (WASM_JS_APP_FILES, "kmp-app"),
        ];
        for (files, default_template) in groups {
            for tpl in files {
                let template = tpl.when_template;
                assert_eq!(template, default_template);
                let expected = generator_entry(tpl.source_path, template, tpl.extra_when);
                assert_eq!(
                    tpl.content, expected,
                    "template {} must match generators/kotlin-toolchain.toml byte for byte",
                    tpl.target
                );
            }
        }
        assert_eq!(
            KTOR_SERVER_MODULE_YAML,
            generator_entry("module.yaml", "ktor-server", None)
        );
        assert_eq!(
            SPRING_BOOT_MODULE_YAML,
            generator_entry("module.yaml", "spring-boot-kotlin", None)
        );
        assert_eq!(
            ANDROID_APP_MODULE_YAML,
            generator_entry(
                "{{#if p-server}}app/{{/if}}androidApp/module.yaml",
                "kmp-app",
                Some(("p-android", "true"))
            )
        );
    }

    /// Optional local CLI cross-check: set `KT_SKELETON_CLI_SAMPLES` to a
    /// directory holding real `kotlin new` artifacts (t-jvm-cli,
    /// t-ktor-server, t-spring-boot-kotlin, t-kotlin-multiplatform-library,
    /// k-amd). Skipped when the env var is unset / the directory is missing.
    #[test]
    fn cli_artifacts_match_when_available() {
        let Ok(base) = std::env::var("KT_SKELETON_CLI_SAMPLES") else {
            eprintln!("SKIP cli_artifacts_match_when_available: KT_SKELETON_CLI_SAMPLES not set");
            return;
        };
        let base = std::path::PathBuf::from(base);
        if !base.is_dir() {
            eprintln!(
                "SKIP cli_artifacts_match_when_available: {} missing",
                base.display()
            );
            return;
        }
        let read_norm = |rel: &str| -> String {
            std::fs::read_to_string(base.join(rel))
                .unwrap_or_else(|e| panic!("read {rel}: {e}"))
                .replace("\r\n", "\n")
        };
        let check_plan = |module_id: &str, yaml: &str, cli_dir: &str, skip: &[&str]| {
            let PlanResult::Supported(plan) =
                plan_skeleton(module_id, yaml, "module.yaml").unwrap()
            else {
                panic!("plan for {cli_dir} must be supported");
            };
            for file in &plan.files {
                if skip.contains(&file.target.as_str()) {
                    continue;
                }
                let expected = read_norm(&format!("{cli_dir}/{}", file.target));
                assert_eq!(
                    file.content, expected,
                    "{} ({cli_dir}) must match the real CLI output",
                    file.target
                );
            }
        };
        check_plan("app", "product: jvm/app\n", "t-jvm-cli", &[]);
        check_plan(
            "lib",
            &read_norm("t-kotlin-multiplatform-library/module.yaml"),
            "t-kotlin-multiplatform-library",
            &[],
        );
        check_plan(
            "app",
            "product: jvm/app\nsettings:\n  ktor: enabled\n",
            "t-ktor-server",
            &[],
        );
        check_plan(
            "app",
            "product: jvm/app\nsettings:\n  springBoot: enabled\n",
            "t-spring-boot-kotlin",
            &[],
        );
        // Android: compare every template file not carrying {{name}}; the CLI
        // project name (k-amd) and package (org.example.kamd) differ by design.
        check_plan(
            "org.example.kamd",
            "product: android/app\n",
            "k-amd/androidApp",
            &["res/values/strings.xml"],
        );
        // Module.yaml merge result must be semantically identical to the CLI
        // template module.yaml for ktor and spring.
        for (cli_dir, tpl) in [
            ("t-ktor-server", KTOR_SERVER_MODULE_YAML),
            ("t-spring-boot-kotlin", SPRING_BOOT_MODULE_YAML),
        ] {
            let cli_yaml: Value =
                serde_yaml::from_str(&read_norm(&format!("{cli_dir}/module.yaml"))).unwrap();
            let (merged, _) = merge_module_yaml("product: jvm/app\n", tpl).unwrap();
            let merged_yaml: Value = serde_yaml::from_str(&merged).unwrap();
            assert_eq!(merged_yaml, cli_yaml, "{cli_dir}/module.yaml");
        }
    }

    #[test]
    fn command_and_menu_are_declared() {
        let manifest = include_str!("../plugin.toml");
        assert!(
            manifest.contains(&format!("id = \"{COMMAND_ID}\"")),
            "plugin.toml must declare the {COMMAND_ID} command"
        );
        assert!(manifest.contains("title = \"Kotlin Toolchain: Generate Module Skeleton\""));
        assert!(manifest.contains(&format!("command = \"{COMMAND_ID}\"")));
        assert!(manifest.contains("when = \"resourceIsDir && resourceSelectionCount == 1\""));
    }

    #[test]
    fn handled_product_types_are_legal_schema_values() {
        let legal = crate::schema_keys::product_types();
        for ty in [
            "jvm/app",
            "jvm/lib",
            "kmp/lib",
            "android/app",
            "ios/app",
            "wasm-js/app",
        ] {
            assert!(
                legal.contains(&ty),
                "{ty} must be in schema product_types: {legal:?}"
            );
        }
        let legal_types = crate::schema_keys::product_types();
        for ty in legal_types {
            let supported = matches!(
                ty,
                "jvm/app" | "jvm/lib" | "kmp/lib" | "android/app" | "ios/app" | "wasm-js/app"
            );
            let result =
                plan_skeleton("app", &format!("product: {ty}\n"), "app/module.yaml").unwrap();
            if supported {
                assert!(
                    !matches!(result, PlanResult::Unsupported(_)),
                    "{ty} should be handled"
                );
            } else {
                assert!(
                    matches!(result, PlanResult::Unsupported(_)),
                    "{ty} should be reported as unsupported, got {result:?}"
                );
            }
        }
    }

    #[test]
    fn package_validation_and_fallback() {
        assert!(is_valid_package("com.example.app"));
        assert!(is_valid_package("org.example2.a1"));
        assert!(!is_valid_package("app"));
        assert!(!is_valid_package("Com.Example"));
        assert!(!is_valid_package("com..app"));
        assert!(!is_valid_package("java.example"));
        let rendered = render_template(
            "package {{package}}\n\nimport androidx.compose.ui.window.ComposeUIViewController\n\nfun ViewController() = ComposeUIViewController { App() }\n",
            "app",
            &[],
        );
        assert!(!rendered.contains("package "), "{rendered}");
        assert!(rendered.starts_with("import "), "{rendered}");
        let rendered = render_template(
            "package {{package}}\n\nfun main() {}\n",
            "com.example.app",
            &[],
        );
        assert!(
            rendered.starts_with("package com.example.app\n"),
            "{rendered}"
        );
    }

    #[test]
    fn plan_jvm_app_variants() {
        let plain = plan_skeleton("app", "product: jvm/app\n", "app/module.yaml").unwrap();
        let PlanResult::Supported(plan) = plain else {
            panic!("expected supported")
        };
        let targets: Vec<&str> = plan.files.iter().map(|f| f.target.as_str()).collect();
        assert_eq!(
            targets,
            ["src/main.kt", "src/World.kt", "test/WorldTest.kt"]
        );
        assert_eq!(
            plan.files[0].content,
            generator_entry("src/main.kt", "jvm-cli", None)
        );
        assert!(plan.module_template_yaml.is_none());

        let ktor = plan_skeleton(
            "app",
            "product: jvm/app\nsettings:\n  ktor: enabled\n",
            "app/module.yaml",
        )
        .unwrap();
        let PlanResult::Supported(plan) = ktor else {
            panic!("expected supported")
        };
        let targets: Vec<&str> = plan.files.iter().map(|f| f.target.as_str()).collect();
        assert_eq!(
            targets,
            [
                "resources/application.yaml",
                "resources/logback.xml",
                "src/Application.kt",
                "src/Routing.kt"
            ]
        );
        assert!(plan.module_template_yaml.is_some());

        let spring = plan_skeleton(
            "app",
            "product: jvm/app\nsettings:\n  springBoot: enabled\n",
            "app/module.yaml",
        )
        .unwrap();
        let PlanResult::Supported(plan) = spring else {
            panic!("expected supported")
        };
        let targets: Vec<&str> = plan.files.iter().map(|f| f.target.as_str()).collect();
        assert_eq!(
            targets,
            [
                "src/org/jetbrains/amper/spring/Main.kt",
                "test/org/jetbrains/amper/spring/ExampleTest.kt"
            ]
        );
        assert!(plan.module_template_yaml.is_some());

        let compose = plan_skeleton(
            "app",
            "product: jvm/app\nsettings:\n  compose: enabled\n",
            "app/module.yaml",
        )
        .unwrap();
        assert!(matches!(compose, PlanResult::Unsupported(_)));
    }

    #[test]
    fn plan_kmp_lib_platforms_and_unsupported_hint() {
        let yaml = "product:\n  type: kmp/lib\n  platforms: [jvm, android, iosArm64, iosSimulatorArm64, wasmJs]\n";
        let result = plan_skeleton("lib", yaml, "lib/module.yaml").unwrap();
        let PlanResult::Supported(plan) = result else {
            panic!("expected supported")
        };
        let targets: Vec<&str> = plan.files.iter().map(|f| f.target.as_str()).collect();
        assert_eq!(
            targets,
            [
                "src/World.kt",
                "src@android/World.kt",
                "src@ios/World.kt",
                "src@jvm/World.kt",
                "test/LibWorldTest.kt"
            ]
        );
        assert_eq!(plan.unsupported_platforms, ["wasmJs"]);

        let no_platforms = plan_skeleton("lib", "product: kmp/lib\n", "lib/module.yaml").unwrap();
        let PlanResult::Supported(plan) = no_platforms else {
            panic!("expected supported")
        };
        assert!(plan.dirs_only);
        assert!(plan.files.is_empty());

        let jvm_lib = plan_skeleton("lib", "product: jvm/lib\n", "lib/module.yaml").unwrap();
        let PlanResult::Supported(plan) = jvm_lib else {
            panic!("expected supported")
        };
        assert!(plan.dirs_only);
        assert!(plan.files.is_empty());
    }

    #[test]
    fn plan_android_ios_wasm_apps() {
        let android = plan_skeleton(
            "com.example.app",
            "product: android/app\n",
            "app/module.yaml",
        )
        .unwrap();
        let PlanResult::Supported(plan) = android else {
            panic!("expected supported")
        };
        let targets: Vec<&str> = plan.files.iter().map(|f| f.target.as_str()).collect();
        assert!(targets.contains(&"src/MainActivity.kt"));
        assert!(targets.contains(&"src/AndroidManifest.xml"));
        assert!(targets.contains(&"res/values/strings.xml"));
        assert!(targets.contains(&"res/drawable/ic_launcher_background.xml"));
        assert!(targets.contains(&"res/drawable-v24/ic_launcher_foreground.xml"));
        let main = plan
            .files
            .iter()
            .find(|f| f.target == "src/MainActivity.kt")
            .unwrap();
        assert!(
            main.content.starts_with("package com.example.app\n\n"),
            "{}",
            main.content
        );
        assert!(main.content.contains("App()"));
        let strings = plan
            .files
            .iter()
            .find(|f| f.target == "res/values/strings.xml")
            .unwrap();
        assert!(
            strings.content.contains(">com.example.app<"),
            "{}",
            strings.content
        );
        assert!(!main.content.contains("{{"));
        let tpl = plan.module_template_yaml.as_deref().unwrap();
        assert!(tpl.contains("applicationId: com.example.app"), "{tpl}");
        assert!(tpl.contains("namespace: com.example.app"), "{tpl}");
        assert!(tpl.contains("//shared"), "{tpl}");

        // Invalid package: package declaration removed; Android package keys dropped.
        let android_fallback =
            plan_skeleton("app", "product: android/app\n", "app/module.yaml").unwrap();
        let PlanResult::Supported(plan) = android_fallback else {
            panic!("expected supported")
        };
        let main = plan
            .files
            .iter()
            .find(|f| f.target == "src/MainActivity.kt")
            .unwrap();
        assert!(!main.content.contains("package "), "{}", main.content);
        assert!(
            main.content.starts_with("import android.os.Bundle"),
            "{}",
            main.content
        );
        let tpl = plan.module_template_yaml.as_deref().unwrap();
        assert!(!tpl.contains("{{package}}"), "{tpl}");
        assert!(!tpl.contains("applicationId"), "{tpl}");
        assert!(tpl.contains("compose: enabled"), "{tpl}");

        let ios = plan_skeleton("app", "product: ios/app\n", "app/module.yaml").unwrap();
        let PlanResult::Supported(plan) = ios else {
            panic!("expected supported")
        };
        let targets: Vec<&str> = plan.files.iter().map(|f| f.target.as_str()).collect();
        assert_eq!(
            targets,
            [
                "module.xcodeproj/project.pbxproj",
                "module.xcodeproj/xcshareddata/xcschemes/app.xcscheme",
                "src/Info.plist",
                "src/iosApp.swift",
                "src/ViewController.kt"
            ]
        );
        let pbx = plan
            .files
            .iter()
            .find(|f| f.target == "module.xcodeproj/project.pbxproj")
            .unwrap();
        assert!(!pbx.content.contains("{{"), "{}", pbx.content);
        assert!(
            pbx.content
                .contains("KOTLIN_CLI_WRAPPER_PATH = \"$(SRCROOT)/../kotlin\""),
            "{}",
            pbx.content
        );
        let vc = plan
            .files
            .iter()
            .find(|f| f.target == "src/ViewController.kt")
            .unwrap();
        assert!(!vc.content.contains("package "), "{}", vc.content);

        let web = plan_skeleton("app", "product: wasm-js/app\n", "app/module.yaml").unwrap();
        let PlanResult::Supported(plan) = web else {
            panic!("expected supported")
        };
        let targets: Vec<&str> = plan.files.iter().map(|f| f.target.as_str()).collect();
        assert_eq!(
            targets,
            [
                "resources/index.html",
                "resources/styles.css",
                "src/main.kt"
            ]
        );
        let main = plan
            .files
            .iter()
            .find(|f| f.target == "src/main.kt")
            .unwrap();
        assert!(!main.content.contains("package "), "{}", main.content);
    }

    #[test]
    fn plan_unsupported_types_notify_phrase() {
        for ty in [
            "macos/app",
            "linux/app",
            "windows/app",
            "js/app",
            "wasm-wasi/app",
            "jvm/amper-plugin",
            "lib",
        ] {
            let result =
                plan_skeleton("app", &format!("product: {ty}\n"), "app/module.yaml").unwrap();
            match result {
                PlanResult::Unsupported(msg) => {
                    assert!(msg.contains("该类型暂不支持骨架生成"), "{ty}: {msg}")
                }
                other => panic!("{ty} should be unsupported, got {other:?}"),
            }
        }
    }

    #[test]
    fn merge_ktor_complete_partial_missing() {
        // Missing: only product -> adds settings leaves, dependencies, test-dependencies.
        let user = "product: jvm/app\n";
        let (merged, report) = merge_module_yaml(user, KTOR_SERVER_MODULE_YAML).unwrap();
        assert!(merged.contains("settings:\n  ktor: enabled\n  jvm:\n    mainClass: org.jetbrains.amper.ktor.ApplicationKt"), "{merged}");
        assert!(merged.contains("dependencies:\n  - $ktor.server.core\n  - $ktor.server.netty\n  - $ktor.server.config.yaml\n  - ch.qos.logback:logback-classic:1.5.38"), "{merged}");
        assert!(
            merged.contains("test-dependencies:\n  - $ktor.server.testHost"),
            "{merged}"
        );
        assert_eq!(
            report.settings_added,
            ["settings.ktor", "settings.jvm.mainClass"]
        );
        assert_eq!(
            report.deps_added,
            [
                (
                    "dependencies".to_string(),
                    vec![
                        "$ktor.server.core".to_string(),
                        "$ktor.server.netty".to_string(),
                        "$ktor.server.config.yaml".to_string(),
                        "ch.qos.logback:logback-classic:1.5.38".to_string()
                    ]
                ),
                (
                    "test-dependencies".to_string(),
                    vec!["$ktor.server.testHost".to_string()]
                )
            ]
        );
        // Idempotent: merging again changes nothing.
        let (again, report2) = merge_module_yaml(&merged, KTOR_SERVER_MODULE_YAML).unwrap();
        assert_eq!(again, merged);
        assert!(report2.settings_added.is_empty() && report2.deps_added.is_empty());

        // Partial: settings.jvm.mainClass present with user value, one dep present.
        let user_partial = "# keep this comment\nproduct: jvm/app\nsettings:\n  custom: true\n  jvm:\n    release: 17\ndependencies:\n  - $ktor.server.core\n";
        let (merged, report) = merge_module_yaml(user_partial, KTOR_SERVER_MODULE_YAML).unwrap();
        assert!(
            merged.contains(
                "  jvm:\n    release: 17\n    mainClass: org.jetbrains.amper.ktor.ApplicationKt"
            ),
            "{merged}"
        );
        assert!(merged.contains("  custom: true\n  jvm:\n    release: 17\n    mainClass: org.jetbrains.amper.ktor.ApplicationKt\n  ktor: enabled"), "{merged}");
        assert!(
            merged.contains("dependencies:\n  - $ktor.server.core\n  - $ktor.server.netty"),
            "{merged}"
        );
        assert_eq!(
            report.settings_added,
            ["settings.ktor", "settings.jvm.mainClass"]
        );
        assert!(
            !report.deps_added[0]
                .1
                .contains(&"$ktor.server.core".to_string())
        );

        // Complete: user already has everything (different user values kept).
        let user_complete = "product: jvm/app\n\nsettings:\n  ktor: enabled\n  jvm:\n    mainClass: org.jetbrains.amper.ktor.ApplicationKt\n\ndependencies:\n  - $ktor.server.core\n  - $ktor.server.netty\n  - $ktor.server.config.yaml\n  - ch.qos.logback:logback-classic:1.5.38\n\ntest-dependencies:\n  - $ktor.server.testHost\n";
        let (merged, report) = merge_module_yaml(user_complete, KTOR_SERVER_MODULE_YAML).unwrap();
        assert_eq!(merged, user_complete);
        assert!(report.settings_added.is_empty() && report.deps_added.is_empty());

        // Existing user value must not be overwritten.
        let user_custom =
            "product: jvm/app\nsettings:\n  ktor: enabled\n  jvm:\n    mainClass: com.my.MainKt\n";
        let (merged, report) = merge_module_yaml(user_custom, KTOR_SERVER_MODULE_YAML).unwrap();
        assert!(merged.contains("mainClass: com.my.MainKt"), "{merged}");
        assert!(
            !merged.contains("org.jetbrains.amper.ktor.ApplicationKt"),
            "{merged}"
        );
        assert!(report.settings_added.is_empty());
    }

    #[test]
    fn merge_spring_missing_partial_complete() {
        let missing = "product: jvm/app\n";
        let (merged, report) = merge_module_yaml(missing, SPRING_BOOT_MODULE_YAML).unwrap();
        assert!(merged.contains("springBoot: enabled"), "{merged}");
        assert!(
            merged.contains("mainClass: org.jetbrains.amper.spring.MainKt"),
            "{merged}"
        );
        assert!(merged.contains("- $kotlin.reflect"), "{merged}");
        assert!(merged.contains("- $spring.boot.starter"), "{merged}");
        assert!(merged.contains("- $spring.boot.starter.test"), "{merged}");
        assert_eq!(
            report.settings_added,
            ["settings.springBoot", "settings.jvm.mainClass"]
        );

        let partial = "product: jvm/app\nsettings:\n  springBoot: enabled\ndependencies:\n  - $kotlin.reflect\n";
        let (merged, report) = merge_module_yaml(partial, SPRING_BOOT_MODULE_YAML).unwrap();
        assert_eq!(merged.matches("springBoot: enabled").count(), 1, "{merged}");
        assert!(
            merged.contains("  jvm:\n    mainClass: org.jetbrains.amper.spring.MainKt"),
            "{merged}"
        );
        assert!(
            merged.contains("- $kotlin.reflect\n  - $spring.boot.starter"),
            "{merged}"
        );
        assert_eq!(report.settings_added, ["settings.jvm.mainClass"]);
        assert_eq!(report.deps_added[0].1, ["$spring.boot.starter"]);
        assert_eq!(report.deps_added[1].1, ["$spring.boot.starter.test"]);

        let complete = "product: jvm/app\n\nsettings:\n  springBoot: enabled\n  jvm:\n    mainClass: org.jetbrains.amper.spring.MainKt\n\ndependencies:\n  - $kotlin.reflect\n  - $spring.boot.starter\n\ntest-dependencies:\n  - $spring.boot.starter.test\n";
        let (merged, report) = merge_module_yaml(complete, SPRING_BOOT_MODULE_YAML).unwrap();
        assert_eq!(merged, complete);
        assert!(report.settings_added.is_empty() && report.deps_added.is_empty());
    }

    #[test]
    fn merge_android_missing_partial_complete() {
        let tpl = android_module_template("com.example.app");
        let missing = "product: android/app\n";
        let (merged, report) = merge_module_yaml(missing, &tpl).unwrap();
        assert!(merged.contains("compose: enabled"), "{merged}");
        assert!(
            merged.contains("applicationId: com.example.app"),
            "{merged}"
        );
        assert!(merged.contains("namespace: com.example.app"), "{merged}");
        assert!(
            merged.contains("- $libs.androidx.activity.compose"),
            "{merged}"
        );
        assert!(merged.contains("- $compose.preview"), "{merged}");
        assert!(merged.contains("- $compose.uiTooling"), "{merged}");
        assert_eq!(
            report.settings_added,
            [
                "settings.compose",
                "settings.android.applicationId",
                "settings.android.namespace"
            ]
        );

        // Partial: existing applicationId preserved, namespace missing, one dep present.
        let partial = "product: android/app\nsettings:\n  android:\n    applicationId: my.own.id\ndependencies:\n  - $compose.preview\n";
        let (merged, report) = merge_module_yaml(partial, &tpl).unwrap();
        assert!(merged.contains("applicationId: my.own.id"), "{merged}");
        assert!(
            !merged.contains("applicationId: com.example.app"),
            "{merged}"
        );
        assert!(
            merged.contains("    namespace: com.example.app"),
            "{merged}"
        );
        assert!(merged.contains("  compose: enabled"), "{merged}");
        assert_eq!(merged.matches("- $compose.preview").count(), 1, "{merged}");
        assert!(merged.contains("- $compose.uiTooling"), "{merged}");
        assert_eq!(
            report.settings_added,
            ["settings.compose", "settings.android.namespace"]
        );

        let complete = "product: android/app\n\nsettings:\n  compose: enabled\n  android:\n    applicationId: com.example.app\n    namespace: com.example.app\n\ndependencies:\n  - //shared\n  - $libs.androidx.activity.compose\n  - $compose.preview\n  - $compose.uiTooling\n";
        let (merged, report) = merge_module_yaml(complete, &tpl).unwrap();
        assert_eq!(merged, complete);
        assert!(report.settings_added.is_empty() && report.deps_added.is_empty());

        // Invalid module id: template has no package keys to merge.
        let tpl_invalid = android_module_template("app");
        let (merged, _) = merge_module_yaml("product: android/app\n", &tpl_invalid).unwrap();
        assert!(merged.contains("compose: enabled"), "{merged}");
        assert!(!merged.contains("applicationId"), "{merged}");
    }

    #[test]
    fn merge_preserves_crlf_and_inline_flow_lists() {
        let user = "product: jvm/app\r\nsettings:\r\n  jvm:\r\n    release: 17\r\ndependencies: [$ktor.server.core]\r\n";
        let (merged, report) = merge_module_yaml(user, KTOR_SERVER_MODULE_YAML).unwrap();
        assert!(merged.contains("\r\n"), "{merged:?}");
        assert!(merged.contains("dependencies: [$ktor.server.core, $ktor.server.netty, $ktor.server.config.yaml, ch.qos.logback:logback-classic:1.5.38]"), "{merged}");
        assert!(report.settings_added.contains(&"settings.ktor".to_string()));
        assert!(
            report
                .settings_added
                .contains(&"settings.jvm.mainClass".to_string())
        );
        serde_yaml::from_str::<Value>(&merged).expect("merged yaml parses");
    }

    #[test]
    fn find_module_yaml_climbs_and_stops_at_root() {
        let files: std::collections::HashMap<&str, &str> = [
            ("/proj/app/module.yaml", "product: jvm/app\n"),
            ("/proj/module.yaml", "product: jvm/app\n"),
        ]
        .into_iter()
        .collect();
        let read = |p: &str| files.get(p).map(|s| s.to_string());
        assert_eq!(
            find_module_yaml("/proj", "/proj/app/src/main.kt", &read).map(|(d, _)| d),
            Some("/proj/app".to_string())
        );
        assert_eq!(
            find_module_yaml("/proj", "/proj/app", &read).map(|(d, _)| d),
            Some("/proj/app".to_string())
        );
        assert_eq!(
            find_module_yaml("/proj", "/proj/other", &read).map(|(d, _)| d),
            Some("/proj".to_string())
        );
        assert_eq!(find_module_yaml("/proj", "/elsewhere/app", &read), None);
        assert_eq!(
            find_module_yaml("/proj", "/proj", &read).map(|(d, _)| d),
            Some("/proj".to_string())
        );
    }

    fn project_mock() -> MockHost {
        let mock = MockHost::install().with_capabilities(&["project.read", "project.write"]);
        mock.set_project_root(Some("/proj"));
        mock
    }

    fn project_of(mock: &MockHost) -> openidea_plugin::host::Project {
        mock.invocation().project().unwrap()
    }

    #[test]
    fn full_flow_generates_files_skips_existing_and_merges_yaml() {
        use openidea_plugin::Plugin;
        let mock = project_mock();
        mock.add_file(
            "/proj/app/module.yaml",
            "product: jvm/app\nsettings:\n  ktor: enabled\n",
        );
        mock.add_file("/proj/app/src/Routing.kt", "// custom\n");
        mock.select_paths(&["/proj/app"]);
        let mut main = crate::Main::default();
        let out = main
            .run_command(COMMAND_ID, &mock.invocation(), None)
            .unwrap()
            .expect("command echo");
        assert!(out.contains("新增 3 个文件"), "{out}");
        assert!(out.contains("跳过 1 个已存在"), "{out}");
        assert!(out.contains("src/Routing.kt"), "{out}");
        assert!(out.contains("settings.jvm.mainClass"), "{out}");
        let project = project_of(&mock);
        assert_eq!(
            project.read_file("/proj/app/src/Routing.kt").unwrap(),
            "// custom\n"
        );
        assert_eq!(
            project.read_file("/proj/app/src/Application.kt").unwrap(),
            render_template(
                KTOR_SERVER_FILES
                    .iter()
                    .find(|f| f.target == "src/Application.kt")
                    .unwrap()
                    .content,
                "app",
                &[]
            )
        );
        let yaml = project.read_file("/proj/app/module.yaml").unwrap();
        assert!(
            yaml.contains("    mainClass: org.jetbrains.amper.ktor.ApplicationKt"),
            "{yaml}"
        );
        assert!(yaml.contains("- $ktor.server.core"), "{yaml}");
        assert!(
            mock.notifications()
                .iter()
                .any(|n| n.body.contains("新增 3 个文件") && n.body.contains("module.yaml"))
        );
    }

    #[test]
    fn full_flow_unsupported_type_notifies_phrase() {
        use openidea_plugin::Plugin;
        let mock = project_mock();
        mock.add_file("/proj/app/module.yaml", "product: macos/app\n");
        mock.select_paths(&["/proj/app"]);
        let mut main = crate::Main::default();
        let out = main
            .run_command(COMMAND_ID, &mock.invocation(), None)
            .unwrap()
            .expect("command echo");
        assert!(out.contains("该类型暂不支持骨架生成"), "{out}");
        assert!(
            mock.notifications()
                .iter()
                .any(|n| n.body.contains("该类型暂不支持骨架生成"))
        );
    }

    #[test]
    fn full_flow_jvm_lib_creates_gitkeep_placeholders() {
        use openidea_plugin::Plugin;
        let mock = project_mock();
        mock.add_file("/proj/lib/module.yaml", "product: jvm/lib\n");
        mock.select_paths(&["/proj/lib"]);
        let mut main = crate::Main::default();
        let out = main
            .run_command(COMMAND_ID, &mock.invocation(), None)
            .unwrap()
            .expect("command echo");
        assert!(out.contains("新增 2 个文件"), "{out}");
        assert!(out.contains("src/.gitkeep"), "{out}");
        assert!(out.contains("test/.gitkeep"), "{out}");
        let project = project_of(&mock);
        assert_eq!(project.read_file("/proj/lib/src/.gitkeep").unwrap(), "");
        assert_eq!(project.read_file("/proj/lib/test/.gitkeep").unwrap(), "");
    }
}
