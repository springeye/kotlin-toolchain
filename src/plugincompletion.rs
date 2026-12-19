//! `plugin.yaml` completion depth (batch C).
//!
//! Mirrors the official completion providers for Kotlin Toolchain plugin
//! manifests with documented heuristics where the OpenIDEA SDK has no Kotlin
//! PSI/UAST model:
//!
//! - `AmperPluginTaskCompletionProvider` (`AmperPluginTaskCompletionProvider.kt:37-130`):
//!   in `plugin.yaml` under `tasks:` suggests one task template per task
//!   action variant (`@TaskAction` functions in the plugin module's Kotlin
//!   sources, plus `action: !<qualifiedName>` tags already declared in
//!   `plugin.yaml` files across the project). The official provider reads the
//!   Kotlin compiler plugin model (`AmperSourcePluginDataCache.kt:152-238`,
//!   `ParsePluginDeclarations`); this plugin scans Kotlin source text for
//!   top-level `@TaskAction fun name(...)` declarations and parses required
//!   parameter names (no `= default`) to fill the official task template.
//! - `AmperTaskNameCompletionProvider` (`AmperTaskNameCompletionProvider.kt:27-115`):
//!   completes task-name references with the `TaskName` string semantics
//!   (`pluginYamlSchema.kt:167-189`: `checks`/`commands` list shorthand and
//!   `performedBy:` values) from the `tasks:` map keys declared in the same
//!   `plugin.yaml` (official parses the current file's `amperTree`).
//! - `handleVariantTypeCompletion` (`AmperSchemaCompletionProvider.kt:546-564`):
//!   `!<qualifiedName>` tag items at `tasks.<name>.action:` value positions
//!   (`TaskActionVariantDeclaration`, `SchemaTypingContext.kt:50-63`).
//!
//! The action scan is cached in `host::storage` by project root + plugin
//! module directory + `Project::generation` so repeated keystrokes in the
//! same generation do no file IO (500 ms host budget).

use crate::completion::variant_tag_items;
use crate::schema_data::{Kind, find as schema_find};
use openidea_plugin::host;
use openidea_plugin::providers::{CompletionItem, CompletionKind};

const ACTION_CACHE_PREFIX: &str = "kotlin-toolchain/plugin-task-actions/";
const MAX_KOTLIN_FILES: usize = 120;
const MAX_PLUGIN_YAML_FILES: usize = 120;
const FIND_LIMIT: u32 = 300;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TaskAction {
    pub qualified_name: String,
    /// Required parameter names (no Kotlin default value), in declaration order.
    pub params: Vec<String>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct CacheEntry {
    generation: Option<u64>,
    actions: Vec<TaskAction>,
}

fn normalize(p: &str) -> String {
    let p = p.replace('\\', "/");
    let mut s = p.as_str();
    while s.len() > 1 && s.ends_with('/') {
        s = &s[..s.len() - 1];
    }
    s.to_string()
}

fn plugin_dir_of(doc_path: &str) -> String {
    let p = normalize(doc_path);
    p.rsplit_once('/')
        .map(|(d, _)| d.to_string())
        .unwrap_or_default()
}

// ---- Kotlin `@TaskAction` text scanner (documented heuristic) ----

fn is_ident(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'$'
}

/// Replaces `//`, `/* ... */` comments and string literal contents with
/// spaces (newlines preserved) so annotation/function scanning cannot match
/// commented-out declarations. Not a full Kotlin lexer; handles `"""` strings.
fn blank_comments_and_strings(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = vec![b' '; b.len()];
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\n' || b[i] == b'\r' {
            out[i] = b[i];
            i += 1;
            continue;
        }
        // line comment
        if b[i] == b'/' && i + 1 < b.len() && b[i + 1] == b'/' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // block comment
        if b[i] == b'/' && i + 1 < b.len() && b[i + 1] == b'*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                if b[i] == b'\n' {
                    out[i] = b'\n';
                }
                i += 1;
            }
            i = (i + 2).min(b.len());
            continue;
        }
        // triple-quoted string
        if b[i] == b'"' && i + 2 < b.len() && b[i + 1] == b'"' && b[i + 2] == b'"' {
            i += 3;
            while i + 2 < b.len() && !(b[i] == b'"' && b[i + 1] == b'"' && b[i + 2] == b'"') {
                if b[i] == b'\n' {
                    out[i] = b'\n';
                }
                i += 1;
            }
            i = (i + 3).min(b.len());
            continue;
        }
        // normal string or char literal
        if b[i] == b'"' || b[i] == b'\'' {
            let quote = b[i];
            i += 1;
            while i < b.len() && b[i] != quote {
                if b[i] == b'\\' {
                    i += 1;
                }
                if i < b.len() && b[i] == b'\n' {
                    out[i] = b'\n';
                }
                i += 1;
            }
            i = (i + 1).min(b.len());
            continue;
        }
        out[i] = b[i];
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Splits top-level comma-separated parameter segments (respects `<...>`,
/// `(...)`, `[...]`, `{...}` nesting).
fn split_top_level(s: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    for ch in s.chars() {
        match ch {
            '<' | '(' | '[' | '{' => {
                depth += 1;
                cur.push(ch);
            }
            '>' | ')' | ']' | '}' => {
                depth -= 1;
                cur.push(ch);
            }
            c if c == sep && depth == 0 => {
                out.push(std::mem::take(&mut cur));
            }
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

/// Required parameter names from a Kotlin parameter list text (inside parens):
/// strips leading annotations/modifiers, skips parameters with a top-level
/// `= default`, returns the name before the top-level `:`.
pub fn required_params(param_list: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in split_top_level(param_list, ',') {
        let mut s = raw.trim();
        // strip leading annotations `@Name(...)` and parameter modifiers
        loop {
            s = s.trim_start();
            if let Some(rest) = s.strip_prefix('@') {
                let mut end = 0;
                while end < rest.len() {
                    let c = rest.as_bytes()[end];
                    if is_ident(c) || c == b'.' {
                        end += 1;
                    } else {
                        break;
                    }
                }
                let mut after = end;
                let rb = rest.as_bytes();
                if after < rb.len() && rb[after] == b'(' {
                    let mut depth = 1i32;
                    after += 1;
                    while after < rb.len() && depth > 0 {
                        match rb[after] {
                            b'(' => depth += 1,
                            b')' => depth -= 1,
                            _ => {}
                        }
                        after += 1;
                    }
                }
                s = rest[after..].trim_start();
                continue;
            }
            let mut consumed = false;
            for kw in [
                "vararg",
                "noinline",
                "crossinline",
                "public",
                "internal",
                "private",
            ] {
                if let Some(rest) = s.strip_prefix(kw)
                    && rest.chars().next().is_some_and(|c| c.is_whitespace())
                {
                    s = rest.trim_start();
                    consumed = true;
                    break;
                }
            }
            if !consumed {
                break;
            }
        }
        if s.is_empty() {
            continue;
        }
        // Find top-level '=' (default value) and ':' (type separator).
        let mut depth = 0i32;
        let mut has_default = false;
        let mut colon_at = None;
        for (idx, ch) in s.char_indices() {
            match ch {
                '<' | '(' | '[' | '{' => depth += 1,
                '>' | ')' | ']' | '}' => depth -= 1,
                ':' if depth == 0 && colon_at.is_none() => colon_at = Some(idx),
                '=' if depth == 0 => {
                    // ignore `==`/`!=`/`<=`/`>=` comparisons inside default
                    let prev = s[..idx].chars().last().unwrap_or(' ');
                    if !matches!(prev, '=' | '!' | '<' | '>') {
                        has_default = true;
                    }
                }
                _ => {}
            }
        }
        if has_default {
            continue;
        }
        let Some(colon) = colon_at else { continue };
        let name_part = s[..colon].trim();
        let Some(name) = name_part.split_whitespace().last() else {
            continue;
        };
        if !name.is_empty()
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && !out.iter().any(|p| p == name)
        {
            out.push(name.to_string());
        }
    }
    out
}

fn skip_ws(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

fn skip_balanced(b: &[u8], mut i: usize, open: u8, close: u8) -> usize {
    if i >= b.len() || b[i] != open {
        return i;
    }
    let mut depth = 0i32;
    while i < b.len() {
        if b[i] == open {
            depth += 1;
        } else if b[i] == close {
            depth -= 1;
            if depth == 0 {
                return i + 1;
            }
        }
        i += 1;
    }
    i
}

/// Finds `@TaskAction` top-level function declarations in cleaned Kotlin
/// source text. Returns `(function_name, required_params)` pairs.
pub fn task_actions_in_cleaned(code: &str) -> Vec<(String, Vec<String>)> {
    let b = code.as_bytes();
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    let mut from = 0usize;
    while let Some(rel) = code[from..].find("@TaskAction") {
        let pos = from + rel;
        let mut i = pos + "@TaskAction".len();
        if i < b.len() && is_ident(b[i]) {
            from = i;
            continue;
        }
        i = skip_ws(b, i);
        if i < b.len() && b[i] == b'(' {
            i = skip_balanced(b, i, b'(', b')');
        }
        // Skip further annotations/modifiers until `fun`.
        loop {
            i = skip_ws(b, i);
            if i < b.len() && b[i] == b'@' {
                i += 1;
                while i < b.len() && (is_ident(b[i]) || b[i] == b'.') {
                    i += 1;
                }
                let j = skip_ws(b, i);
                if j < b.len() && b[j] == b'(' {
                    i = skip_balanced(b, j, b'(', b')');
                }
                continue;
            }
            let rest = &code[i..];
            let mut skipped = false;
            for kw in [
                "public", "internal", "private", "suspend", "inline", "operator", "override",
                "tailrec", "const", "external", "final", "open", "abstract", "expect", "actual",
            ] {
                if rest.starts_with(kw) {
                    let after = &rest.as_bytes()[kw.len()..];
                    if after.first().is_some_and(|c| c.is_ascii_whitespace()) {
                        i += kw.len();
                        skipped = true;
                        break;
                    }
                }
            }
            if !skipped {
                break;
            }
        }
        i = skip_ws(b, i);
        if !code[i..].starts_with("fun") {
            from = pos + "@TaskAction".len();
            continue;
        }
        let after_fun = i + 3;
        if after_fun < b.len() && is_ident(b[after_fun]) {
            from = after_fun;
            continue;
        }
        i = skip_ws(b, after_fun);
        // optional generic `<...>` before/after name not typical; parse name
        let name_start = i;
        while i < b.len() && (is_ident(b[i]) || b[i] == b'.' || b[i] == b'?' || b[i] == b'<') {
            if b[i] == b'<' {
                i = skip_balanced(b, i, b'<', b'>');
                break;
            }
            i += 1;
        }
        let name = code[name_start..i]
            .rsplit('.')
            .next()
            .unwrap_or("")
            .trim_matches('?');
        let mut j = skip_ws(b, i);
        // skip type parameters if any
        if j < b.len() && b[j] == b'<' {
            j = skip_balanced(b, j, b'<', b'>');
            j = skip_ws(b, j);
        }
        if j >= b.len() || b[j] != b'(' || name.is_empty() {
            from = pos + "@TaskAction".len();
            continue;
        }
        let close = skip_balanced(b, j, b'(', b')');
        let param_text = if close > 0 && close <= b.len() {
            &code[j + 1..close.saturating_sub(1)]
        } else {
            ""
        };
        let params = required_params(param_text);
        if !out.iter().any(|(n, _)| n == name) {
            out.push((name.to_string(), params));
        }
        from = close.max(pos + "@TaskAction".len());
    }
    out
}

/// Task actions from one Kotlin source file: `package com.example` +
/// `@TaskAction fun myTask(...)` -> `com.example.myTask`.
pub fn task_actions_from_kotlin(text: &str) -> Vec<TaskAction> {
    let cleaned = blank_comments_and_strings(text);
    let package = crate::mainclass::package_of(text);
    task_actions_in_cleaned(&cleaned)
        .into_iter()
        .map(|(name, params)| TaskAction {
            qualified_name: match &package {
                Some(p) if !p.is_empty() => format!("{p}.{name}"),
                _ => name,
            },
            params,
        })
        .collect()
}

/// `action: !<qualifiedName>` tags declared in a `plugin.yaml` text.
pub fn action_tags_from_plugin_yaml(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let trimmed = raw.trim();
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
        let mut val = rest.trim();
        if let Some(stripped) = val.strip_prefix('{').map(str::trim_start) {
            val = stripped;
        }
        let Some(tag) = val.strip_prefix('!') else {
            continue;
        };
        let qn: String = tag
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '$' | '-'))
            .collect();
        if !qn.is_empty() && !out.contains(&qn) {
            out.push(qn);
        }
    }
    out
}

/// Task names declared as keys of the top-level `tasks:` mapping in a
/// `plugin.yaml` text (current editor text, unsaved edits included).
pub fn declared_task_names(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_tasks = false;
    let mut task_indent: Option<usize> = None;
    for raw in text.lines() {
        let trimmed = raw.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = raw.len() - trimmed.len();
        if !in_tasks {
            if indent == 0
                && trimmed
                    .strip_prefix("tasks")
                    .is_some_and(|r| r.trim_start().starts_with(':'))
            {
                in_tasks = true;
            }
            continue;
        }
        if indent == 0 {
            break;
        }
        let ti = match task_indent {
            Some(ti) => ti,
            None => {
                if trimmed.starts_with('-') {
                    continue;
                }
                task_indent = Some(indent);
                indent
            }
        };
        if indent == ti
            && !trimmed.starts_with('-')
            && let Some((key, _)) = trimmed.split_once(':')
        {
            let key = key.trim().trim_matches('"').trim_matches('\'');
            if !key.is_empty() && !out.iter().any(|k| k == key) {
                out.push(key.to_string());
            }
        }
    }
    out
}

/// All `@TaskAction` qualified names known in the project: Kotlin source scan
/// of the plugin module owning `plugin.yaml` (bounded) plus declared
/// `action: !<qualifiedName>` tags from `plugin.yaml` files across the
/// project. Deduplicated, sorted by qualified name.
pub fn collect_actions(
    plugin_dir: &str,
    find: &dyn Fn(&str, u32) -> Vec<String>,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<TaskAction> {
    let mut actions: Vec<TaskAction> = Vec::new();
    // Kotlin sources of the plugin module: `<dir>/src/**/*.kt` (and
    // `<dir>/src@jvm/**/*.kt` if present).
    let plugin_dir = normalize(plugin_dir);
    let rel = plugin_dir
        .trim_start_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("");
    let mut globs: Vec<String> = vec![format!("{plugin_dir}/src/**/*.kt")];
    if !rel.is_empty() && rel != plugin_dir {
        globs.push(format!("{rel}/src/**/*.kt"));
    }
    let mut seen_files: Vec<String> = Vec::new();
    for glob in globs {
        for path in find(&glob, FIND_LIMIT) {
            let path = normalize(&path);
            if !path.ends_with(".kt")
                || !path.starts_with(&format!("{plugin_dir}/src"))
                || seen_files.contains(&path)
            {
                continue;
            }
            seen_files.push(path);
            if seen_files.len() >= MAX_KOTLIN_FILES {
                break;
            }
        }
        if seen_files.len() >= MAX_KOTLIN_FILES {
            break;
        }
    }
    for path in &seen_files {
        if let Some(text) = read(path) {
            for action in task_actions_from_kotlin(&text) {
                if !actions
                    .iter()
                    .any(|a| a.qualified_name == action.qualified_name)
                {
                    actions.push(action);
                }
            }
        }
    }
    // Declared `!tag`s across project plugin.yaml files (covers plugin
    // action types for which source scanning is unavailable/heuristic).
    for path in find("**/plugin.yaml", FIND_LIMIT)
        .into_iter()
        .take(MAX_PLUGIN_YAML_FILES)
    {
        let path = normalize(&path);
        if let Some(text) = read(&path) {
            for qn in action_tags_from_plugin_yaml(&text) {
                if !actions.iter().any(|a| a.qualified_name == qn) {
                    actions.push(TaskAction {
                        qualified_name: qn,
                        params: Vec::new(),
                    });
                }
            }
        }
    }
    actions.sort_by(|a, b| a.qualified_name.cmp(&b.qualified_name));
    actions
}

/// Cached project action list keyed by root + plugin dir + generation.
pub fn cached_actions(
    root: &str,
    plugin_dir: &str,
    generation: Option<u64>,
    find: &dyn Fn(&str, u32) -> Vec<String>,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<TaskAction> {
    let key = format!(
        "{ACTION_CACHE_PREFIX}{}|{}",
        crate::norm_root(root),
        normalize(plugin_dir)
    );
    if let Some(generation) = generation {
        if let Ok(Some(raw)) = host::storage::get(&key)
            && let Ok(entry) = serde_json::from_str::<CacheEntry>(&raw)
            && entry.generation == Some(generation)
        {
            return entry.actions;
        }
        let actions = collect_actions(plugin_dir, find, read);
        let entry = CacheEntry {
            generation: Some(generation),
            actions: actions.clone(),
        };
        if let Ok(json) = serde_json::to_string(&entry) {
            let _ = host::storage::set(&key, &json);
        }
        return actions;
    }
    collect_actions(plugin_dir, find, read)
}

// ---- completion entry point ----

fn simple_name(qn: &str) -> &str {
    qn.rsplit('.').next().unwrap_or(qn)
}

fn package_of_qn(qn: &str) -> Option<&str> {
    qn.rsplit_once('.').map(|(pkg, _)| pkg)
}

fn plugin_top_keys(cursor_indent: usize) -> Vec<CompletionItem> {
    let pad = " ".repeat(cursor_indent + 2);
    let mut out = Vec::new();
    // product / description / pluginInfo: MinimalPluginModule declaration
    // properties (DeclarationOfMinimalPluginModule.kt), mirrored by the
    // module schema entries in schema_data (pluginInfo gated jvm/amper-plugin).
    let mut product = CompletionItem::new("product", CompletionKind::Property);
    product.detail = Some("Defines what should be produced out of the module. Plugin modules must use the `jvm/amper-plugin` product type.".to_string());
    product.insert_text = format!("product:\n{pad}type: jvm/amper-plugin$0");
    product.snippet = true;
    out.push(product);
    let mut description = CompletionItem::new("description", CompletionKind::Property);
    description.detail = Some(
        "The plugin description, shown by tooling on plugin references in configuration files."
            .to_string(),
    );
    out.push(description);
    let mut plugin_info = CompletionItem::new("pluginInfo", CompletionKind::Property);
    plugin_info.detail = Some("Current plugin manifest information".to_string());
    plugin_info.insert_text = format!("pluginInfo:\n{pad}$0");
    plugin_info.snippet = true;
    out.push(plugin_info);
    let mut tasks = CompletionItem::new("tasks", CompletionKind::Property);
    tasks.detail = Some(
        "The tasks registered by this plugin. A map from task name to task registration data."
            .to_string(),
    );
    tasks.insert_text = format!("tasks:\n{pad}$0");
    tasks.snippet = true;
    out.push(tasks);
    let mut checks = CompletionItem::new("checks", CompletionKind::Property);
    checks.detail = Some(
        "The checks registered by this plugin. Each check defines a custom checker that can be invoked via the 'amper check' command."
            .to_string(),
    );
    checks.insert_text = format!("checks:\n{pad}- $0");
    checks.snippet = true;
    out.push(checks);
    let mut commands = CompletionItem::new("commands", CompletionKind::Property);
    commands.detail = Some(
        "The commands registered by this plugin. Each command defines a custom command that can be invoked via the 'amper do' command."
            .to_string(),
    );
    commands.insert_text = format!("commands:\n{pad}- $0");
    commands.snippet = true;
    out.push(commands);
    let mut generated = CompletionItem::new("generated", CompletionKind::Property);
    generated.detail =
        Some("Specifies generated entities to be contributed to the module's build.".to_string());
    generated.insert_text = format!("generated:\n{pad}$0");
    generated.snippet = true;
    out.push(generated);
    out
}

fn task_subkeys(cursor_indent: usize) -> Vec<CompletionItem> {
    let pad = " ".repeat(cursor_indent + 2);
    let mut action = CompletionItem::new("action", CompletionKind::Property);
    action.detail = Some(
        "The task action definition. Requires a type specifier in the form of `!com.example.myTaskAction`, where `com.example.myTaskAction` is the fully-qualified name of a `@TaskAction`-annotated function defined in plugin sources. All the nested properties correspond to the chosen task action's parameters, and define the values of the arguments."
            .to_string(),
    );
    action.insert_text = "action: !$0".to_string();
    action.snippet = true;
    let mut mark = CompletionItem::new("markOutputsAs", CompletionKind::Property);
    mark.detail = Some("Deprecated: use generated outputs instead".to_string());
    mark.insert_text = format!("markOutputsAs:\n{pad}- $0");
    mark.snippet = true;
    vec![action, mark]
}

fn action_template_item(action: &TaskAction) -> CompletionItem {
    let simple = simple_name(&action.qualified_name);
    let mut it = CompletionItem::new(simple, CompletionKind::Snippet);
    it.detail = package_of_qn(&action.qualified_name).map(str::to_string);
    let mut text = format!("{simple}:\n  action: !{}", action.qualified_name);
    if action.params.is_empty() {
        text.push_str(" {}\n$0");
    } else {
        text.push('\n');
        for (i, p) in action.params.iter().enumerate() {
            text.push_str(&format!("    {p}: ${}\n", i + 1));
        }
        text.push_str("$0");
    }
    it.insert_text = text;
    it.snippet = true;
    it
}

fn task_name_items(names: &[String]) -> Vec<CompletionItem> {
    names
        .iter()
        .map(|n| {
            let mut it = CompletionItem::new(n, CompletionKind::Function);
            it.detail = Some("task".to_string());
            it
        })
        .collect()
}

/// `pluginInfo:` nested keys from the schema fact source
/// (`N_PluginDeclarationSchema`: id / deprecated description / settingsClass).
fn plugininfo_keys() -> Vec<CompletionItem> {
    let mut out = Vec::new();
    for key in ["id", "description", "settingsClass"] {
        let entry = schema_find(&["pluginInfo"], key);
        let mut it = CompletionItem::new(key, CompletionKind::Property);
        it.detail = entry.map(|e| e.doc.to_string());
        if key == "description" {
            // Officially deprecated in favor of the top-level description
            // (PluginDeclarationSchema @DeprecatedSchema, warning only).
            it.detail = Some(
                "Deprecated: use the top-level `description` instead. This field will be removed in a future version."
                    .to_string(),
            );
        }
        out.push(it);
    }
    out
}

/// `product:` block keys (MinimalPluginModule declares only the product node;
/// `type` carries the product-type enum).
fn product_block_keys() -> Vec<CompletionItem> {
    let mut it = CompletionItem::new("type", CompletionKind::Property);
    it.detail = Some(
        "Defines what should be produced out of the module. Plugin modules must use the `jvm/amper-plugin` product type.".to_string(),
    );
    vec![it]
}

/// `product.type` enum values from the schema (`Kind::Enum`); plugin modules
/// must use `jvm/amper-plugin` (UnexpectedPluginProductType otherwise).
fn product_type_values() -> Vec<CompletionItem> {
    match schema_find(&["product"], "type") {
        Some(e) => match e.kind {
            Kind::Enum(values) => values
                .iter()
                .map(|v| {
                    let mut it = CompletionItem::new(v, CompletionKind::Value);
                    it.detail = Some("product type".to_string());
                    it
                })
                .collect(),
            _ => Vec::new(),
        },
        None => Vec::new(),
    }
}

/// `generated:` block keys (DeclarationOfGenerated properties).
fn generated_keys() -> Vec<CompletionItem> {
    ["cinteropDefinitions", "resources", "sources"]
        .into_iter()
        .map(|k| {
            let mut it = CompletionItem::new(k, CompletionKind::Property);
            it.detail = Some(
                "Specifies generated entities to be contributed to the module's build.".to_string(),
            );
            it
        })
        .collect()
}

/// `checks:` / `commands:` list-item mapping keys (DeclarationOfCustomCheck /
/// DeclarationOfCustomCommand): `name` defaults to the `performedBy` task.
fn check_command_item_keys() -> Vec<CompletionItem> {
    let mut name = CompletionItem::new("name", CompletionKind::Property);
    name.detail = Some(
        "The name of this check/command. Defaults to the task name specified in 'performedBy'."
            .to_string(),
    );
    let mut performed = CompletionItem::new("performedBy", CompletionKind::Property);
    performed.detail = Some("The name of the task that performs this check/command.".to_string());
    vec![name, performed]
}

/// Action-parameter keys for the chosen task action: the qualified name comes
/// from the task's `action: !<qn>` line; parameters were scanned from the
/// `@TaskAction` function signature (batch C). Unknown actions yield nothing
/// (their parameter keys are defined by the action class).
fn action_param_items(
    doc_text: &str,
    line_idx: usize,
    actions: &[TaskAction],
) -> Vec<CompletionItem> {
    // Last `action: !<qn>` line above the caret belonging to this task block.
    let mut qn: Option<String> = None;
    for line in doc_text.lines().take(line_idx) {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix("action:") {
            let v = rest.trim();
            if let Some(tag) = v.strip_prefix('!') {
                let name: String = tag
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '$'))
                    .collect();
                if !name.is_empty() {
                    qn = Some(name);
                }
            }
        }
    }
    let Some(qn) = qn else {
        return Vec::new();
    };
    actions
        .iter()
        .find(|a| a.qualified_name == qn)
        .map(|a| {
            a.params
                .iter()
                .map(|p| {
                    let mut it = CompletionItem::new(p, CompletionKind::Property);
                    it.detail = Some(format!("{qn} parameter"));
                    it
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Qualified name of the task action tagged on `line` (`action: !<qn>`),
/// if any.
fn is_task_name_reference_line(line: &str) -> bool {
    let t = line.trim_start();
    let t = t.strip_prefix("- ").unwrap_or(t).trim_start();
    if let Some(after) = t.strip_prefix("performedBy:") {
        let _ = after;
        return true;
    }
    if let Some(after) = t.strip_prefix("name:") {
        // `name` defaults to the performedBy task name, so the value is a
        // task-name reference too.
        let _ = after;
        return true;
    }
    false
}

/// Section (top-level unindented key) owning line `line_idx`.
fn top_level_section(doc_text: &str, line_idx: usize) -> Option<String> {
    let mut section = None;
    for (i, line) in doc_text.lines().enumerate() {
        if i >= line_idx {
            break;
        }
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
            continue;
        }
        let indent = line.len() - trimmed.len();
        if indent == 0
            && let Some((key, _)) = trimmed.split_once(':')
        {
            section = Some(key.trim().to_string());
        }
    }
    section
}

/// Parent path for plugin.yaml including `- key:` list-mapping lines; only
/// plain mapping keys (indices are not needed for the targeted providers).
fn plugin_parent_path(doc_text: &str, line_idx: usize, cursor_indent: usize) -> Vec<String> {
    let mut stack: Vec<(usize, String)> = Vec::new();
    for (i, line) in doc_text.lines().enumerate() {
        if i >= line_idx {
            break;
        }
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.len() - trimmed.len();
        let content = trimmed.strip_prefix("- ").unwrap_or(trimmed);
        let Some(colon) = content.find(':') else {
            continue;
        };
        let key = content[..colon].trim();
        if key.is_empty()
            || !key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '@')
        {
            continue;
        }
        while stack.last().is_some_and(|(ind, _)| *ind >= indent) {
            stack.pop();
        }
        stack.push((indent, key.to_string()));
    }
    stack.retain(|(ind, _)| *ind < cursor_indent);
    stack.into_iter().map(|(_, k)| k).collect()
}

/// `plugin.yaml` completion entry point (all provider behaviours in this
/// module). `line_prefix` is the cursor line text up to the caret.
#[allow(clippy::too_many_arguments)]
pub fn completions(
    doc_path: &str,
    doc_text: &str,
    line_idx: usize,
    line_prefix: &str,
    root: &str,
    _cli: (u32, u32, u32),
    generation: Option<u64>,
    find: &dyn Fn(&str, u32) -> Vec<String>,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<CompletionItem> {
    let trimmed = line_prefix.trim_start();
    let cursor_indent = line_prefix.len() - line_prefix.trim_start().len();
    let parent = plugin_parent_path(doc_text, line_idx, cursor_indent);
    let plugin_dir = plugin_dir_of(doc_path);
    let actions = cached_actions(root, &plugin_dir, generation, find, read);

    // 1. tasks:<name>.action value / `!tag` position (handleVariantTypeCompletion;
    // official condition: element is TAG or previous non-space leaf is COLON).
    if !parent.is_empty()
        && parent.first().is_some_and(|k| k == "tasks")
        && (trimmed.starts_with("action:")
            || trimmed.starts_with('!')
            || parent.last().is_some_and(|k| k == "action"))
    {
        let after_key = trimmed
            .strip_prefix("action:")
            .map(str::trim_start)
            .unwrap_or(trimmed);
        if after_key.starts_with('!') || after_key.is_empty() || trimmed.starts_with('!') {
            let tags: Vec<String> = actions.iter().map(|a| a.qualified_name.clone()).collect();
            return variant_tag_items(&tags);
        }
    }

    // 2. Task-name references in checks/commands (AmperTaskNameCompletionProvider):
    // scalar list-item shorthand and performedBy values from current `tasks:` keys.
    let section = top_level_section(doc_text, line_idx);
    let in_checks_or_commands = section
        .as_deref()
        .is_some_and(|s| s == "checks" || s == "commands");
    if in_checks_or_commands {
        let list_scalar = trimmed
            .strip_prefix('-')
            .map(str::trim_start)
            .is_some_and(|rest| !rest.is_empty() && !rest.contains(':'));
        if is_task_name_reference_line(trimmed) || list_scalar {
            return task_name_items(&declared_task_names(doc_text));
        }
    }

    // 3. At-line-start / key completion positions.
    if trimmed.is_empty() || !trimmed.contains(':') {
        if parent.is_empty() {
            return plugin_top_keys(cursor_indent);
        }
        if parent.len() == 1 && parent[0] == "tasks" {
            return actions.iter().map(action_template_item).collect();
        }
        if parent.len() == 2 && parent[0] == "tasks" {
            return task_subkeys(cursor_indent);
        }
        // Batch F: schema-model nested keys.
        if parent.len() == 1 && parent[0] == "pluginInfo" {
            return plugininfo_keys();
        }
        if parent.len() == 1 && parent[0] == "product" {
            return product_block_keys();
        }
        if parent.len() == 1 && parent[0] == "generated" {
            return generated_keys();
        }
        // Action parameters (chosen `!<action>` defines the keys).
        if parent.len() >= 3 && parent[0] == "tasks" && parent.last() == Some(&"action".to_string())
        {
            return action_param_items(doc_text, line_idx, &actions);
        }
        // checks/commands item mapping keys (continuation lines under `- `).
        if parent.len() == 2 && matches!(parent[0].as_str(), "checks" | "commands") {
            return check_command_item_keys();
        }
        if parent.len() == 1 && matches!(parent[0].as_str(), "checks" | "commands") {
            if trimmed.starts_with('-') {
                return task_name_items(&declared_task_names(doc_text));
            }
            return Vec::new();
        }
        if parent.is_empty() {
            return plugin_top_keys(cursor_indent);
        }
    }

    // 3b. `product.type` value completion (schema enum; plugin modules must
    // use jvm/amper-plugin).
    if let Some((key, rest)) = trimmed.split_once(':')
        && key.trim() == "type"
        && section.as_deref() == Some("product")
    {
        let _ = rest;
        return product_type_values();
    }

    // 4. `action:` value on a typed line whose parent path may not include
    // tasks.<name> yet (e.g. after `action: !foo` typed directly).
    if let Some((key, rest)) = trimmed.split_once(':')
        && key.trim() == "action"
        && section.as_deref() == Some("tasks")
    {
        let rest = rest.trim_start();
        if rest.starts_with('!') || rest.is_empty() {
            let tags: Vec<String> = actions.iter().map(|a| a.qualified_name.clone()).collect();
            return variant_tag_items(&tags);
        }
    }

    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    #[test]
    fn parses_task_actions_with_packages_and_required_params() {
        let src = "package org.example.plugins\nimport org.jetbrains.amper.plugins.TaskAction\n\n@TaskAction\nfun sayHello(\n    messages: List<String>,\n    repeated: Int = 3,\n) {}\n\n@TaskAction(ExecutionAvoidance.Disabled) fun crash() {}\n\n// @TaskAction\n// fun commented() {}\n\n@TaskAction fun withInputs(@Input directory: Path, @Output out: Path? = null, count: Int) {}\n";
        let actions = task_actions_from_kotlin(src);
        let by_name: Vec<(&str, &[String])> = actions
            .iter()
            .map(|a| (a.qualified_name.as_str(), a.params.as_slice()))
            .collect();
        assert_eq!(
            by_name,
            vec![
                (
                    "org.example.plugins.sayHello",
                    &["messages".to_string()][..]
                ),
                ("org.example.plugins.crash", &[][..]),
                (
                    "org.example.plugins.withInputs",
                    &["directory".to_string(), "count".to_string()][..]
                )
            ]
        );
        // Without a package declaration, the qualified name is the simple name.
        let no_pkg = task_actions_from_kotlin("@TaskAction\nfun local() {}\n");
        assert_eq!(no_pkg[0].qualified_name, "local");
    }

    #[test]
    fn parses_declared_task_names_and_action_tags() {
        let text = "tasks:\n  generate:\n    action: !com.example.generateSources\n      out: ${taskOutputDir}\n  \"uploadPictures\":\n    action: !org.example.uploadPictures {}\nchecks:\n  - generate\n  - performedBy: uploadPictures\n    name: upload\n";
        assert_eq!(
            declared_task_names(text),
            vec!["generate".to_string(), "uploadPictures".to_string()]
        );
        assert_eq!(
            action_tags_from_plugin_yaml(text),
            vec![
                "com.example.generateSources".to_string(),
                "org.example.uploadPictures".to_string()
            ]
        );
        // No tasks block -> empty.
        assert!(declared_task_names("checks:\n  - x\n").is_empty());
    }

    #[test]
    fn completes_plugin_yaml_tasks_action_tags_and_task_names() {
        let mock = MockHost::install().with_capabilities(&["project.read", "storage"]);
        let root = "/ktc-plugin-proj";
        mock.set_project_root(Some(root));
        let plugin_dir = format!("{root}/my-plugin");
        mock.add_file(
            &format!("{plugin_dir}/plugin.yaml"),
            "tasks:\n  say:\n    action: !org.example.sayHello {}\n",
        );
        mock.add_file(
            &format!("{plugin_dir}/src/plugin.kt"),
            "package org.example\nimport org.jetbrains.amper.plugins.TaskAction\n\n@TaskAction\nfun sayHello(messages: List<String>) {}\n\n@TaskAction\nfun crash() {}\n",
        );
        // Another plugin in the project declares an action tag.
        mock.add_file(
            &format!("{root}/other-plugin/plugin.yaml"),
            "tasks:\n  run:\n    action: !org.other.runOther {}\n",
        );
        let doc_path = format!("{plugin_dir}/plugin.yaml");
        let find = |glob: &str, limit: u32| {
            openidea_plugin::host::project_of(&doc_path)
                .and_then(|pj| pj.find_files(glob, limit).ok())
                .unwrap_or_default()
        };
        let read = |p: &str| {
            openidea_plugin::host::project_of(&doc_path).and_then(|pj| pj.read_file(p).ok())
        };
        let generation = Some(1u64);

        // 1. `tasks:` map key completion -> action templates from Kotlin scan
        // + project plugin.yaml declared tags.
        let text = "tasks:\n  ";
        let items = completions(
            &doc_path,
            text,
            1,
            "  ",
            root,
            (0, 15, 0),
            generation,
            &find,
            &read,
        );
        let labels: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
        assert_eq!(
            labels,
            vec![
                "crash".to_string(),
                "sayHello".to_string(),
                "runOther".to_string()
            ],
            "sorted by qualified name: org.example.crash, org.example.sayHello, org.other.runOther"
        );
        let say = items.iter().find(|i| i.label == "sayHello").unwrap();
        assert_eq!(say.detail.as_deref(), Some("org.example"));
        assert!(say.snippet);
        assert!(
            say.insert_text
                .starts_with("sayHello:\n  action: !org.example.sayHello\n"),
            "template: {}",
            say.insert_text
        );
        assert!(say.insert_text.contains("messages: $1"));
        assert!(
            mock.storage()
                .keys()
                .any(|k| k.starts_with(ACTION_CACHE_PREFIX)),
            "action cache written"
        );

        // 2. `action:` value / tag completion -> `!qualifiedName` items.
        let text2 = "tasks:\n  say:\n    action: !\n";
        let items2 = completions(
            &doc_path,
            text2,
            2,
            "    action: !",
            root,
            (0, 15, 0),
            generation,
            &find,
            &read,
        );
        let labels2: Vec<String> = items2.iter().map(|i| i.label.clone()).collect();
        assert_eq!(
            labels2,
            vec![
                "!org.example.crash".to_string(),
                "!org.example.sayHello".to_string(),
                "!org.other.runOther".to_string()
            ]
        );
        let tag = items2
            .iter()
            .find(|i| i.label == "!org.example.sayHello")
            .unwrap();
        assert_eq!(tag.filter_text.as_deref(), Some("org.example.sayHello"));
        assert_eq!(tag.detail.as_deref(), Some("org.example"));
        // After colon with empty draft (COLON previous leaf) also offers tags.
        let items3 = completions(
            &doc_path,
            "tasks:\n  say:\n    action: \n",
            2,
            "    action: ",
            root,
            (0, 15, 0),
            generation,
            &find,
            &read,
        );
        assert!(items3.iter().any(|i| i.label == "!org.example.sayHello"));

        // 3. Task-name references in checks/commands: performedBy value and
        // scalar list shorthand come from the current file's tasks keys.
        for (prefix, line_idx) in [
            ("    performedBy: ", 3usize),
            ("  - ", 3usize),
            ("  - performedBy: ", 3usize),
        ] {
            let doc = "tasks:\n  say:\n    action: !org.example.sayHello {}\nchecks:\n";
            let _ = line_idx;
            let items = completions(
                &doc_path,
                doc,
                4,
                prefix,
                root,
                (0, 15, 0),
                generation,
                &find,
                &read,
            );
            let labels: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
            assert_eq!(labels, vec!["say".to_string()], "prefix {prefix:?}");
        }

        // 4. Top-level keys and task subkeys.
        let top = completions(
            &doc_path,
            "",
            0,
            "",
            root,
            (0, 15, 0),
            generation,
            &find,
            &read,
        );
        let top_labels: Vec<String> = top.iter().map(|i| i.label.clone()).collect();
        assert_eq!(
            top_labels,
            vec![
                "product",
                "description",
                "pluginInfo",
                "tasks",
                "checks",
                "commands",
                "generated"
            ]
        );
        // pluginInfo nested keys come from the schema fact source.
        let pi = completions(
            &doc_path,
            "pluginInfo:\n  ",
            1,
            "  ",
            root,
            (0, 15, 0),
            generation,
            &find,
            &read,
        );
        let pi_labels: Vec<String> = pi.iter().map(|i| i.label.clone()).collect();
        assert_eq!(pi_labels, vec!["id", "description", "settingsClass"]);
        assert!(pi[1].detail.as_deref().unwrap_or("").contains("Deprecated"));
        // product.type value completion offers the schema enum values.
        let pt = completions(
            &doc_path,
            "product:\n  type: ",
            1,
            "  type: ",
            root,
            (0, 15, 0),
            generation,
            &find,
            &read,
        );
        assert!(pt.iter().any(|i| i.label == "jvm/amper-plugin"));
        // generated block keys.
        let gen_items = completions(
            &doc_path,
            "generated:\n  ",
            1,
            "  ",
            root,
            (0, 15, 0),
            generation,
            &find,
            &read,
        );
        let gen_labels: Vec<String> = gen_items.iter().map(|i| i.label.clone()).collect();
        assert_eq!(
            gen_labels,
            vec!["cinteropDefinitions", "resources", "sources"]
        );
        // checks item mapping keys (continuation under `- performedBy:`).
        let cc = completions(
            &doc_path,
            "tasks:\n  say:\n    action: !org.example.sayHello {}\nchecks:\n  - performedBy: say\n    ",
            5,
            "    ",
            root,
            (0, 15, 0),
            generation,
            &find,
            &read,
        );
        let cc_labels: Vec<String> = cc.iter().map(|i| i.label.clone()).collect();
        assert_eq!(cc_labels, vec!["name", "performedBy"]);
        let sub = completions(
            &doc_path,
            "tasks:\n  say:\n    ",
            2,
            "    ",
            root,
            (0, 15, 0),
            generation,
            &find,
            &read,
        );
        let sub_labels: Vec<String> = sub.iter().map(|i| i.label.clone()).collect();
        assert_eq!(sub_labels, vec!["action", "markOutputsAs"]);
    }
}
