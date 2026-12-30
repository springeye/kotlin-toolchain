//! YAML completion + `$catalog` / `$libs` navigation for Kotlin Toolchain
//! `module.yaml` / `project.yaml`.
//!
//! Key tables are anchored to CLI 0.14.1 (f53674b, 2026-11-20): verified on
//! this machine via `kotlin init --from-template=jvm-cli` output (top-level
//! `product`) and the project fixtures generated against the same template.

use crate::schema_data::{self, Kind, SchemaFile, Since, entries_at, find as schema_find};
use crate::schema_keys::all_top_keys;
use openidea_plugin::providers::{CompletionItem, CompletionKind};
use openidea_plugin::{Location, Position, Range, host};

/// Values accepted by `product.type` (0.14.1).
const PRODUCT_TYPES: [&str; 3] = ["jvm/app", "jvm/lib", "kmp/lib"];

/// Values accepted by `product.platforms` list items.
const PRODUCT_PLATFORMS: [&str; 3] = ["android", "ios", "jvm"];

/// Dependency-section top-level keys whose list items are catalog references.
pub const DEP_LIST_KEYS: [&str; 2] = ["dependencies", "test-dependencies"];

/// `dependencies@<platform>` variant suffixes.
const DEP_PLATFORM_VARIANTS: [&str; 3] = ["android", "ios", "jvm"];

/// The two reference prefixes understood inside dependency lists.
pub const REF_PREFIXES: [&str; 2] = ["$catalog.", "$libs."];

/// Built-in catalogue aliases: generated from catalog.kt `BuiltInCatalog`
/// (`src/catalog_data.rs`) and evaluated against the document's `settings:`
/// section — a feature's aliases are only offered when that feature is
/// enabled (see `text_feature_state` / docs/module-yaml-schema.md).

fn item(label: &str, kind: CompletionKind, detail: Option<&str>) -> CompletionItem {
    let mut it = CompletionItem::new(label, kind);
    it.detail = detail.map(str::to_string);
    it
}

/// Insert text for a schema-key completion, mirroring the official
/// `AmperPropertyInsertHandler` family (bytecode evidence, 2026-12-17):
/// every key insertion ends with `:`; Map/List/Object (without shorthand
/// properties) move to the next line (`shouldMoveToNextLine`) and the List
/// handler additionally inserts `-`; Scalar leaves the caret after the
/// colon. The official handlers build those forms stepwise through the IDE
/// (an Enter handler provides the child indent, and the `hasColonInserted`
/// skip of `": "` shows the final line forms carry a space after the
/// colon / after the `-`). A plugin can only emit static text, so this
/// helper emits the *final line form* as a snippet: scalar → `key: `,
/// object → `key:` + newline + child indent, list → the same with `- `
/// prepended. The child indent is the current line's indent + 2 (the
/// indent unit the official Enter handler produces for YAML).
///
/// `cursor_indent` is the leading-whitespace width of the line the caret
/// sits on (passed down from the dispatch in
/// `module_yaml_completions_with_context`).
fn key_item(
    label: &str,
    schema_kind: &Kind,
    cm_kind: CompletionKind,
    detail: Option<&str>,
    cursor_indent: usize,
) -> CompletionItem {
    let mut it = CompletionItem::new(label, cm_kind);
    it.detail = detail.map(str::to_string);
    let pad = " ".repeat(cursor_indent + 2);
    it.insert_text = match schema_kind {
        Kind::Object => format!("{label}:\n{pad}$0"),
        Kind::List(_) => format!("{label}:\n{pad}- $0"),
        _ => format!("{label}: $0"),
    };
    it.snippet = true;
    it
}

/// Officially deprecated enum values, keyed by (schema key, value) with the
/// official replacement hint. The values stay legal (diagnostics must not
/// flag them — P10-B red line); completion degrades them to a hint + last
/// position, mirroring the official editor's strike-out on deprecated
/// properties (ground-truth-editor §2 / productType.kt / module layout).
const DEPRECATED_ENUM_VALUES: [(&str, &str, &str); 2] = [
    (
        "layout",
        "amper",
        "deprecated: use `default` or `maven-like`",
    ),
    ("type", "lib", "deprecated: use `kmp/lib`"),
];

/// Detail text for an enum value at schema key `path_key`: the deprecated
/// hint when the value is officially deprecated, `fallback` otherwise.
fn enum_value_detail(path_key: &str, value: &str, fallback: &str) -> String {
    for (k, v, hint) in DEPRECATED_ENUM_VALUES {
        if k == path_key && v == value {
            return hint.to_string();
        }
    }
    fallback.to_string()
}

/// Sorts deprecated enum values to the tail of the suggestion list
/// (stable: relative order of the rest is preserved).
fn deprecated_last(mut items: Vec<CompletionItem>) -> Vec<CompletionItem> {
    items.sort_by_key(|i| DEPRECATED_ENUM_VALUES.iter().any(|(_, v, _)| *v == i.label));
    items
}

/// Schema lookup path for a YAML path carrying modifier variants: a
/// trailing `@<platform>` on any segment (e.g. the platform-suffixed
/// dependency key) is dropped, and a leading `test-`/`test_` on the first
/// segment resolves to the base key (officially the `test-` variant is a
/// modifier of the base key; the schema models only the base — D3-3).
pub fn normalize_schema_path(path: &[String]) -> Vec<String> {
    let mut out: Vec<String> = path
        .iter()
        .map(|seg| seg.split('@').next().unwrap_or(seg).to_string())
        .collect();
    if let Some(first) = out.first_mut()
        && let Some(rest) = first
            .strip_prefix("test-")
            .or_else(|| first.strip_prefix("test_"))
    {
        *first = rest.to_string();
    }
    out
}

/// Keys already written in `doc_text` (lines above the caret) at the given
/// parent path. Variant suffixes are normalized away (see
/// [`normalize_schema_path`]) so a written platform-suffixed or `test-`
/// variant hides the base-key suggestion, mirroring the official
/// exclude-already-set-properties step of the completion chain (D3-1).
pub fn written_keys_under(doc_text: &str, path: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut stack: Vec<(usize, String)> = Vec::new();
    for line in doc_text.lines() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
            continue;
        }
        let Some(colon) = trimmed.find(':') else {
            continue;
        };
        let key = trimmed[..colon].trim();
        if key.is_empty()
            || !key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '@' || c == '.')
        {
            continue;
        }
        let indent = line.len() - trimmed.len();
        while stack.last().is_some_and(|(ind, _)| *ind >= indent) {
            stack.pop();
        }
        let cur: Vec<String> = stack.iter().map(|(_, k)| k.clone()).collect();
        // Normalize each written key on its own: a `test-` prefixed or
        // platform-suffixed variant can sit at any position of the written
        // list, not only first.
        let norm_key = normalize_schema_path(&[key.to_string()])
            .into_iter()
            .next()
            .unwrap_or_else(|| key.to_string());
        if cur == path && !out.contains(&norm_key) {
            out.push(norm_key.clone());
        }
        stack.push((indent, norm_key));
    }
    out
}

/// Whether a second-level `settings` subkey is applicable to a module with
/// `platforms`: a subkey named like a platform requires that platform, and
/// `native` requires `ios`. An empty `platforms` list (platforms unknown)
/// never filters — the chain must not hide keys it cannot prove irrelevant
/// (D3-1, judgment stays with the CLI schema, no invented rules).
fn subkey_allowed_by_platform(path: &[String], name: &str, platforms: &[String]) -> bool {
    if path.len() != 1 || path[0] != "settings" || platforms.is_empty() {
        return true;
    }
    match name {
        "android" => platforms.iter().any(|p| p == "android"),
        "ios" => platforms.iter().any(|p| p == "ios"),
        "jvm" => platforms.iter().any(|p| p == "jvm"),
        "native" => platforms.iter().any(|p| p == "ios"),
        _ => true,
    }
}

/// Product-type gate (official `@ProductTypeSpecific` / schema `ptypes`):
/// the annotation is a vararg OR list, so a gated key is suggested only when
/// the module's `product.type` value is one of `ptypes`. Keys without the
/// annotation (`ptypes` empty) and positions with an unknown product type
/// (`None` — no `product:` yet, unparseable) are never gated, matching the
/// "unknown platforms keep all keys" principle of the platform filter.
fn entry_allowed_by_product_type(ptypes: &[&str], product_type: Option<&str>) -> bool {
    match product_type {
        // Unknown type (no `product:` yet, unparseable): keep all keys —
        // mirroring the platform filter's "unknown platforms keep all keys".
        None => true,
        Some(pt) => ptypes.is_empty() || ptypes.contains(&pt),
    }
}

/// The chain of ancestor mapping keys above `up_to_line` (0-based, exclusive):
/// lines `key:` with the smallest unclaimed indentation stack as parents.
/// List items, comments and lines at or after `up_to_line` are ignored.
///
/// Historical deepest-path variant: the cursor line's own indentation is not
/// consulted (equivalent to [`key_path_at_indent`] with `usize::MAX`). Hover
/// and the existing tests keep this shape.
pub fn key_path_at(text: &str, up_to_line: usize) -> Vec<String> {
    key_path_at_indent(text, up_to_line, usize::MAX)
}

/// Same as [`key_path_at`] but aware of the cursor line's own indentation:
/// a key being typed at indent `N` nests under strictly shallower ancestors,
/// so stack entries with `indent >= N` are siblings or deeper, not parents.
/// Without this, a top-level key typed at a file end that sits under a deep
/// block (or a shallow line after a deeper sibling) resolved to the deepest
/// chain above and the completion fell through to the wrong level.
pub fn key_path_at_indent(text: &str, up_to_line: usize, cursor_indent: usize) -> Vec<String> {
    let mut stack: Vec<(usize, &str)> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if i >= up_to_line {
            break;
        }
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
            continue;
        }
        let Some(colon) = trimmed.find(':') else {
            continue;
        };
        let key = &trimmed[..colon];
        if key.is_empty()
            || !key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '@' || c == '.')
        {
            continue;
        }
        let indent = line.len() - trimmed.len();
        while stack.last().is_some_and(|(ind, _)| *ind >= indent) {
            stack.pop();
        }
        stack.push((indent, key));
    }
    stack.retain(|(ind, _)| *ind < cursor_indent);
    stack.into_iter().map(|(_, k)| k.to_string()).collect()
}

/// True when the CLI at `cli` (major.minor.patch) is 0.15 or newer and may
/// surface `Since::New` schema keys.
fn new_keys_allowed(cli: (u32, u32, u32)) -> bool {
    cli >= (0, 15, 0)
}

/// Top-level properties carrying the official `@ModifierAware` annotation
/// (FragmentBase in `sources/frontend-api/.../schema/root.kt`: `dependencies`
/// and `settings`). `test-` variants are only legal for these two keys:
/// CLI 0.15.0 probes confirmed `test-settings`/`test-dependencies` fold to
/// the base keys while any other `test-` prefix (e.g. `test-deps`) is
/// rejected as an unknown property (`diagnostics_check::normalize_top_key`).
const MODIFIER_AWARE_TOP_KEYS: [&str; 2] = ["dependencies", "settings"];

/// Platform modifiers offered for `@ModifierAware` top-level keys. Mirrors
/// official `AmperProduct.allModifiers`: each declared `product.platforms`
/// value expands through the platform hierarchy (COMMON excluded), and the
/// known platform list (`PRODUCT_PLATFORMS`) is merged in so suggestions
/// still work before a platform list is written (same fallback principle as
/// the existing `dependencies@<platform>` value completion).
fn modifier_platforms(module_platforms: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |p: &str| {
        if !p.is_empty() && p != "common" && !out.iter().any(|x| x == p) {
            out.push(p.to_string());
        }
    };
    for p in module_platforms {
        let ancestors = crate::diagnostics_check::platform_ancestors(p);
        if ancestors.is_empty() {
            push(p);
        } else {
            for a in ancestors {
                push(a);
            }
        }
    }
    for p in PRODUCT_PLATFORMS {
        push(p);
    }
    out
}

/// Top-level keys written verbatim in `doc_text` (indent 0, `key:` lines),
/// without variant normalization. Used to hide only the exact modifier
/// variant already present (`dependencies@android` hides itself while
/// `dependencies` / `test-dependencies` remain offerable, matching official
/// `addPropertyWithModifiers`'s `existingProperties.contains(exact)` check).
fn written_raw_top_keys(doc_text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in doc_text.lines() {
        if line.starts_with(' ') || line.starts_with('\t') {
            continue;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
            continue;
        }
        let Some(colon) = trimmed.find(':') else {
            continue;
        };
        let key = trimmed[..colon].trim();
        if !key.is_empty()
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '@' | '+'))
            && !out.iter().any(|k| k == key)
        {
            out.push(key.to_string());
        }
    }
    out
}

/// Full top-level key table (shared by the at-line-start branch and the
/// typed-prefix branch below): keys newly added by `Since::New` stay out of
/// the base table and are appended with a "0.15+" marker when the CLI is new
/// enough; hidden keys (mavenPlugins, D3-2) are already excluded by
/// `all_top_keys`. `written` drops already-written keys — the at-line-start
/// suggestion path passes the real set, while a typed key prefix passes
/// empty: the user may be about to re-suggest an existing key, and the
/// official path-walk model does not exclude written keys either.
/// `raw_written` is the verbatim top-level key set used to suppress only
/// exact modifier variants (`addPropertyWithModifiers` semantics).
fn top_key_items(
    cli: (u32, u32, u32),
    written: &[String],
    raw_written: &[String],
    product_type: Option<&str>,
    module_platforms: &[String],
    cursor_indent: usize,
) -> Vec<CompletionItem> {
    let module_top = schema_data::top_keys(SchemaFile::Module);
    let project_top = schema_data::top_keys(SchemaFile::Project);
    // A name is gated out only when every same-named top entry (Module and
    // Project trees) carries a ptypes gate that excludes the module's type.
    let gated_out = |name: &str| -> bool {
        module_top
            .iter()
            .chain(project_top.iter())
            .filter(|e| e.name == name)
            .all(|e| !entry_allowed_by_product_type(e.ptypes, product_type))
    };
    // Schema kind for the insert skeleton: the first same-named entry across
    // both trees (the trees never disagree on a shared key's kind).
    let kind_of = |name: &str| -> &Kind {
        module_top
            .iter()
            .chain(project_top.iter())
            .find(|e| e.name == name)
            .map(|e| &e.kind)
            .unwrap_or(&Kind::Str)
    };
    let mut items: Vec<CompletionItem> = all_top_keys()
        .iter()
        .filter(|k| {
            !module_top
                .iter()
                .chain(project_top.iter())
                .any(|e| matches!(e.since, Since::New) && e.name == **k)
                && !written.iter().any(|w| w == **k)
                && !gated_out(k)
        })
        .map(|k| key_item(k, kind_of(k), CompletionKind::Property, None, cursor_indent))
        .collect();
    if new_keys_allowed(cli) {
        for entry in &module_top {
            if matches!(entry.since, Since::New)
                && !entry.hidden
                && entry_allowed_by_product_type(entry.ptypes, product_type)
                && !items.iter().any(|i| i.label == entry.name)
            {
                items.push(key_item(
                    entry.name,
                    &entry.kind,
                    CompletionKind::Property,
                    Some("0.15+"),
                    cursor_indent,
                ));
            }
        }
    }
    // Official `addPropertyWithModifiers` (AmperSchemaCompletionProvider.kt
    // line 566): modifier-aware properties add `test-<key>`, and for every
    // modifier `allModifiers` add `<key>@<modifier>` and
    // `test-<key>@<modifier>`. Only `dependencies`/`settings` carry
    // `@ModifierAware` in the official schema.
    let modifiers = modifier_platforms(module_platforms);
    for base in MODIFIER_AWARE_TOP_KEYS {
        let kind = kind_of(base);
        let mut push_variant = |label: String, detail: &str| {
            if raw_written.iter().any(|w| w == &label) || items.iter().any(|i| i.label == label) {
                return;
            }
            items.push(key_item(
                &label,
                kind,
                CompletionKind::Property,
                Some(detail),
                cursor_indent,
            ));
        };
        push_variant(format!("test-{base}"), "test variant");
        for modifier in &modifiers {
            push_variant(format!("{base}@{modifier}"), "platform variant");
            push_variant(format!("test-{base}@{modifier}"), "platform test variant");
        }
    }
    items
}

/// Sub-key completions for a nested position, queried from the generated
/// schema (`schema_data::entries_at`). Stable keys come first in schema
/// order; `Since::New` keys (CLI >= 0.15 only) are appended with a "0.15+"
/// detail marker so the main list stays Stable-only on 0.14.1.
///
/// P10-B filter chain: modifier/test variants in `path` are normalized to
/// the base schema path (D3-3), platform-bound keys are filtered by the
/// module platforms (D3-1), already-written keys are dropped (D3-1), and
/// non-empty schema docs fill the item detail (D3-4).
///
/// BLOCKED ON SOURCE (adjudicated 2026-12-22, no code change possible without
/// fabricating semantics — P10 red line):
/// - `isUserSettable`: upstream DOES export the flag — declared via the
///   `@ReadOnly` annotation (`build-sources/amper-frontend-schema-generator/.../
///   parseAndGenerateSchemaNode.kt:131` -> `isUserSettable = false`; property
///   default true). But in the entire schema surface the generator parses
///   (`sources/frontend-api/.../frontend/schema/**`, catalog.kt, productType.kt)
///   ZERO properties carry `@ReadOnly`: the only hits are in
///   `frontend/plugins/pluginYamlSchema.kt:43,47,51,129` (the plugin-internal
///   data surface, not module/project YAML). An exported flag would therefore
///   be uniformly true and the official filter
///   (AmperSchemaCompletionProvider.kt:327-329 `... && isUserSettable()`)
///   would be a no-op on this table — nothing to implement until upstream
///   marks a module/project schema property read-only.
/// - `getContextModifiers` (AmperSchemaCompletionProvider.kt:101,149-186):
///   NOT a metadata gap — it is runtime-derived from the written YAML path
///   (PlatformCtx values + "test" per KeyValue context) and consumed by
///   `isPropertyCompatibleWithModifier` (:386+, platform-agnostic vs
///   specificToPlatforms, isTemplate/product leaf-platform intersection).
///   Unlocking it requires modeling those template/product leaf-platform
///   semantics in this table — a dedicated measured work item, not a small
///   closeout.
/// - plugins/mavenPlugins `{id: {enabled}}` children: upstream declares
///   `@CustomSchemaDeclaration(MavenMojoSettings::class)`
///   (frontend/schema/maven.kt:36-37, root.kt:56) — children come from
///   registered maven-plugin mojos at runtime, so no static `{id: {enabled}}`
///   metadata exists in the KDoc surface the generator parses.
///   Revisit when upstream adds `@ReadOnly` to a module/project schema
///   property, or when a dedicated work item ports isPropertyCompatibleWithModifier.
fn schema_subkeys(
    path: &[String],
    cli: (u32, u32, u32),
    module_platforms: &[String],
    written: &[String],
    product_type: Option<&str>,
    cursor_indent: usize,
    doc_text: Option<&str>,
) -> Vec<CompletionItem> {
    let normalized = normalize_schema_path(path);
    let refs: Vec<&str> = normalized.iter().map(String::as_str).collect();
    let mut stable = Vec::new();
    let mut fresh = Vec::new();
    for entry in entries_at(&refs) {
        // hidden 键（@HiddenFromCompletion / 废弃键）：合法但不建议（D3-2）。
        if entry.hidden {
            continue;
        }
        if !subkey_allowed_by_platform(&normalized, entry.name, module_platforms) {
            continue;
        }
        // @ProductTypeSpecific（官方 specificToProducts）：键集语义——官方
        // provider 在路径模型层即剪枝，非前端职责（前端不知道 product.type）。
        if !entry_allowed_by_product_type(entry.ptypes, product_type) {
            continue;
        }
        if written.iter().any(|w| w == entry.name) {
            continue;
        }
        let detail = if entry.doc.is_empty() {
            None
        } else {
            Some(entry.doc)
        };
        match entry.since {
            Since::Stable => stable.push(key_item(
                entry.name,
                &entry.kind,
                CompletionKind::Field,
                detail,
                cursor_indent,
            )),
            Since::New if new_keys_allowed(cli) => fresh.push(key_item(
                entry.name,
                &entry.kind,
                CompletionKind::Field,
                Some("0.15+"),
                cursor_indent,
            )),
            Since::New => {}
        }
    }
    stable.append(&mut fresh);
    // Official fillObjectProperties recurses into nested ObjectType children
    // (`AmperSchemaCompletionProvider.kt:345-376`) and emits dot-joined nested
    // lookup elements with lower priority (`propertyLookupElement`, weight
    // `-nestedPath.size()`). The SDK has no priority/auto-completion-policy
    // field on completion items (providers.wit completion-item), so nested
    // depth is approximated with `sort_text` (documented deviation).
    nested_items_for_object(
        &normalized,
        cli,
        module_platforms,
        doc_text,
        product_type,
        cursor_indent,
        &mut stable,
    );
    stable
}

/// Snippet for a dot-joined nested property lookup (`AmperNestedPropertyInsertHandler`,
/// line 57): expands each path segment as a mapping and the terminal property
/// via the ordinary key skeleton. Insert text is relative to the current
/// line's indentation (the host inserts at the caret).
fn nested_key_item(
    prefix: &[String],
    name: &str,
    kind: &Kind,
    detail: Option<&str>,
    cursor_indent: usize,
    depth: usize,
) -> CompletionItem {
    let label = if prefix.is_empty() {
        name.to_string()
    } else {
        format!("{}.{}", prefix.join("."), name)
    };
    let mut it = CompletionItem::new(&label, CompletionKind::Field);
    it.detail = detail.map(str::to_string);
    let mut text = String::new();
    let mut indent = cursor_indent;
    for (i, seg) in prefix.iter().enumerate() {
        if i > 0 {
            text.push('\n');
            text.push_str(&" ".repeat(indent));
        }
        text.push_str(seg);
        text.push(':');
        indent += 2;
    }
    if !prefix.is_empty() {
        text.push('\n');
        text.push_str(&" ".repeat(indent));
    }
    // All three insert-text branches embed a `$0` snippet placeholder.
    it.snippet = true;
    match kind {
        Kind::Object => {
            text.push_str(name);
            text.push_str(":\n");
            text.push_str(&" ".repeat(indent + 2));
            text.push_str("$0");
        }
        Kind::List(_) => {
            text.push_str(name);
            text.push_str(":\n");
            text.push_str(&" ".repeat(indent + 2));
            text.push_str("- $0");
        }
        _ => {
            text.push_str(name);
            text.push_str(": $0");
        }
    }
    it.insert_text = text;
    it.snippet = true;
    // Deprioritize nested paths by depth. Direct properties carry no
    // sort_text, so a leading `~~` group keeps nested items after them; deeper
    // paths sort after shallower ones (official weight = -(nested depth)).
    it.sort_text = Some(format!("~~{depth:02}:{label}"));
    it
}

/// Recursively collect dot-joined desktop nested property lookups below an
/// object node. `object_path` is the full schema path of the object being
/// inspected; `rel_prefix` is the nested path relative to the current cursor
/// object (used for the label). Depth is bounded defensively.
fn collect_nested_below(
    object_path: &[String],
    rel_prefix: &[String],
    cli: (u32, u32, u32),
    module_platforms: &[String],
    doc_text: Option<&str>,
    product_type: Option<&str>,
    cursor_indent: usize,
    out: &mut Vec<CompletionItem>,
) {
    if rel_prefix.len() > 8 {
        return;
    }
    let normalized = normalize_schema_path(object_path);
    let refs: Vec<&str> = normalized.iter().map(String::as_str).collect();
    let written = doc_text
        .map(|d| written_keys_under(d, &normalized))
        .unwrap_or_default();
    for entry in entries_at(&refs) {
        if entry.hidden {
            continue;
        }
        if matches!(entry.since, Since::New) && !new_keys_allowed(cli) {
            continue;
        }
        if !subkey_allowed_by_platform(&normalized, entry.name, module_platforms) {
            continue;
        }
        if !entry_allowed_by_product_type(entry.ptypes, product_type) {
            continue;
        }
        let is_written = written.iter().any(|w| w == entry.name);
        let detail = if entry.doc.is_empty() {
            None
        } else {
            Some(entry.doc)
        };
        if !is_written && !rel_prefix.is_empty() {
            out.push(nested_key_item(
                rel_prefix,
                entry.name,
                &entry.kind,
                detail,
                cursor_indent,
                rel_prefix.len(),
            ));
        }
        let mut next_path = object_path.to_vec();
        next_path.push(entry.name.to_string());
        let mut next_prefix = rel_prefix.to_vec();
        next_prefix.push(entry.name.to_string());
        let next_refs: Vec<&str> = next_path.iter().map(String::as_str).collect();
        if !entries_at(&next_refs).is_empty() {
            collect_nested_below(
                &next_path,
                &next_prefix,
                cli,
                module_platforms,
                doc_text,
                product_type,
                cursor_indent,
                out,
            );
        }
    }
}

/// Append nested dot-joined property lookups for the object at `object_path`
/// (cursor's current mapping): for each child ObjectType, enumerate its
/// properties and descendants with `rel_prefix = [child, ...]`.
fn nested_items_for_object(
    object_path: &[String],
    cli: (u32, u32, u32),
    module_platforms: &[String],
    doc_text: Option<&str>,
    product_type: Option<&str>,
    cursor_indent: usize,
    out: &mut Vec<CompletionItem>,
) {
    let normalized = normalize_schema_path(object_path);
    let refs: Vec<&str> = normalized.iter().map(String::as_str).collect();
    for entry in entries_at(&refs) {
        if entry.hidden {
            continue;
        }
        if matches!(entry.since, Since::New) && !new_keys_allowed(cli) {
            continue;
        }
        if !subkey_allowed_by_platform(&normalized, entry.name, module_platforms) {
            continue;
        }
        if !entry_allowed_by_product_type(entry.ptypes, product_type) {
            continue;
        }
        let mut child_path = normalized.clone();
        child_path.push(entry.name.to_string());
        let child_refs: Vec<&str> = child_path.iter().map(String::as_str).collect();
        if entries_at(&child_refs).is_empty() {
            continue;
        }
        let prefix = vec![entry.name.to_string()];
        collect_nested_below(
            &child_path,
            &prefix,
            cli,
            module_platforms,
            doc_text,
            product_type,
            cursor_indent,
            out,
        );
    }
}

/// Variant tag completion items (official `handleVariantTypeCompletion`,
/// `AmperSchemaCompletionProvider.kt:546-564`): one `!<qualifiedName>` item
/// per variant, presentable text/detail = simple name/package split on the
/// last `.`. `filter_text` drops the leading `!` so a host front-end that
/// tokenizes the typed word after `!` still matches while typing the tag.
/// `lookup`/`icon` = function (official `Nodes.Function`).
pub fn variant_tag_items(qualified_names: &[String]) -> Vec<CompletionItem> {
    let mut out = Vec::new();
    for qn in qualified_names {
        if qn.is_empty() {
            continue;
        }
        let (package, simple) = match qn.rsplit_once('.') {
            Some((pkg, name)) => (pkg, name),
            None => ("", qn.as_str()),
        };
        let label = format!("!{qn}");
        let mut it = CompletionItem::new(&label, CompletionKind::Function);
        it.filter_text = Some(qn.clone());
        if !package.is_empty() {
            it.detail = Some(package.to_string());
        } else {
            it.detail = Some(simple.to_string());
        }
        out.push(it);
    }
    out
}

/// Object-value shorthand completions (official `fillShorthandValues`,
/// `AmperSchemaCompletionProvider.kt:517-544`, invoked from
/// `handleObjectTypeCompletion` when the cursor is in a value position of an
/// ObjectType). Only properties carrying `@Shorthand` contribute:
/// - `EnumType` (including `@KnownStringValues`, which the schema generator
///   stores as `Kind::Enum`) -> its values;
/// - `BooleanType` -> the property name itself as a standalone YAML shorthand
///   value (official `LookupElementBuilder.create(property, property.getName())`);
/// - `IntType` with `@KnownIntValues` -> the known integer values;
/// - plain string shorthand without known values contributes nothing.
///
/// Deviation (documented in PR body): the official custom insert handler for
/// `product.type` values `kmp/lib` / `lib` expands the block form
/// (`type:` + `platforms: [ ]`); the SDK completion item has no custom
/// insert-handler hook, so the scalar shorthand value itself is offered (it
/// is a legal, CLI-accepted form). Non-error deprecated shorthand keys stay
/// offerable (strike-out unavailable -> hint detail + sorted last).
fn shorthand_value_items(object_path: &[String]) -> Vec<CompletionItem> {
    let normalized = normalize_schema_path(object_path);
    let refs: Vec<&str> = normalized.iter().map(String::as_str).collect();
    let mut out = Vec::new();
    for entry in entries_at(&refs) {
        if !entry.shorthand {
            continue;
        }
        let prop = entry.name;
        match entry.kind {
            Kind::Enum(values) => {
                for v in values {
                    let mut it = item(
                        v,
                        CompletionKind::Value,
                        Some(&enum_value_detail(prop, v, "shorthand value")),
                    );
                    if prop == "type" && (*v == "kmp/lib" || *v == "lib") {
                        it.documentation = Some(
                            "Expands to `type:` + `platforms: [ ]` in the official IDE; \
                             the scalar shorthand form is equivalent."
                                .to_string(),
                        );
                    }
                    out.push(it);
                }
            }
            Kind::Bool => out.push(item(prop, CompletionKind::Value, Some("boolean shorthand"))),
            Kind::Int if !entry.known_ints.is_empty() => {
                for (i, v) in entry.known_ints.iter().enumerate() {
                    let mut it = item(v, CompletionKind::Value, Some("known value"));
                    // Official fillKnownIntValues weighted by negative index.
                    it.sort_text = Some(format!("{i:04}"));
                    out.push(it);
                }
            }
            _ => {}
        }
    }
    deprecated_last(out)
}

/// Completion items for an Object-typed value position (`key: ` with no
/// typed value): official `handleObjectTypeCompletion` emits the `{...}`
/// object literal lookup plus the shorthand scalar values of the object.
fn object_value_items(object_path: &[String]) -> Vec<CompletionItem> {
    let normalized = normalize_schema_path(object_path);
    let refs: Vec<&str> = normalized.iter().map(String::as_str).collect();
    if entries_at(&refs).is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(1);
    let mut brace = item("{...}", CompletionKind::Property, Some("flow mapping"));
    brace.insert_text = "{ $0 }".to_string();
    brace.snippet = true;
    out.push(brace);
    out.extend(shorthand_value_items(object_path));
    out
}

/// Value completions for a `key: ` position under `path`, dispatched by the
/// schema kind: enums give their values, bools give true/false, ints their
/// `@KnownIntValues`, objects their inline shorthand values, variants their
/// `!tag` items. Plain strings and other kinds suggest nothing (no guessed
/// values).
fn value_completions(path: &[String], key: &str, variant_tags: &[String]) -> Vec<CompletionItem> {
    let normalized = normalize_schema_path(path);
    let refs: Vec<&str> = normalized.iter().map(String::as_str).collect();
    let Some(entry) = schema_find(&refs, key) else {
        return Vec::new();
    };
    match entry.kind {
        Kind::Enum(values) => deprecated_last(
            values
                .iter()
                .map(|v| {
                    item(
                        v,
                        CompletionKind::Value,
                        Some(&enum_value_detail(key, v, "enum value")),
                    )
                })
                .collect(),
        ),
        Kind::Bool => ["true", "false"]
            .iter()
            .map(|v| item(v, CompletionKind::Value, Some("bool")))
            .collect(),
        Kind::Int if !entry.known_ints.is_empty() => entry
            .known_ints
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let mut it = item(v, CompletionKind::Value, Some("known value"));
                it.sort_text = Some(format!("{i:04}"));
                it
            })
            .collect(),
        Kind::Object => {
            let mut path = path.to_vec();
            path.push(key.to_string());
            object_value_items(&path)
        }
        // Official `handleVariantTypeCompletion` (line 546): non-resolved
        // variant types (e.g. plugin.yaml task actions) offer `!qualifiedName`
        // tags; dependency variants are resolved from name and skipped by the
        // caller (no variant tags passed for them).
        Kind::Variant => variant_tag_items(variant_tags),
        _ => Vec::new(),
    }
}

/// SwiftPM dependency list-item keys from the official provider
/// (`AmperSwiftPackageDependencyCompletionProvider.kt:38-57`: lookup names
/// `swiftPackage` / `localSwiftPackage`, insert handler fills every property
/// without a default). Remote required props in declaration order:
/// `products`, `repository`, `version`; local: `path`, `products`
/// (`DeclarationOfSwiftPMDependencySchema_Remote/Local.kt`). The values are
/// `Since::New` (schema `dependencies.swiftPackage` /
/// `dependencies.localSwiftPackage`, CLI >= 0.15).
fn swift_package_key_items(cursor_indent: usize) -> Vec<CompletionItem> {
    let pad = " ".repeat(cursor_indent + 4);
    let remote_snippet =
        format!("swiftPackage:\n{pad}products: $1\n{pad}repository: $2\n{pad}version: $3\n$0");
    let local_snippet = format!("localSwiftPackage:\n{pad}path: $1\n{pad}products: $2\n$0");
    let mut remote = item(
        "swiftPackage",
        CompletionKind::Property,
        Some("0.15+ SwiftPM dependency"),
    );
    remote.insert_text = remote_snippet;
    remote.snippet = true;
    let mut local = item(
        "localSwiftPackage",
        CompletionKind::Property,
        Some("0.15+ local SwiftPM dependency"),
    );
    local.insert_text = local_snippet;
    local.snippet = true;
    vec![remote, local]
}

/// True when `path` belongs to a module dependency list (`dependencies`,
/// `test-dependencies`, and their normalized `@platform` / `test-` forms).
fn in_dependency_list_section(path: &[String]) -> bool {
    let normalized = normalize_schema_path(path);
    normalized
        .first()
        .is_some_and(|k| DEP_LIST_KEYS.contains(&k.as_str()))
}

/// `product.type` enum values from the schema, with the 0.14.1 hardcoded
/// triple as a fallback should the generated data ever lose the entry.
fn product_type_values() -> Vec<CompletionItem> {
    if let Some(entry) = schema_find(&["product"], "type")
        && let Kind::Enum(values) = entry.kind
    {
        return deprecated_last(
            values
                .iter()
                .map(|v| {
                    item(
                        v,
                        CompletionKind::Value,
                        Some(&enum_value_detail("type", v, "product type")),
                    )
                })
                .collect(),
        );
    }
    PRODUCT_TYPES
        .iter()
        .map(|k| item(k, CompletionKind::Value, Some("product type")))
        .collect()
}

// ---- CLI version detection (Since::New gating) ----

thread_local! {
    /// Cached detected CLI version; `None` = not yet probed. Probe failures
    /// are cached as the 0.15.0 Stable anchor (conservative: hides New keys).
    static CLI_VERSION_CACHE: std::cell::Cell<Option<(u32, u32, u32)>> =
        const { std::cell::Cell::new(None) };
}

/// First `major.minor.patch` triple found in `text` (e.g. `kotlin version
/// 0.14.1`); `None` when the output carries none.
pub(crate) fn parse_cli_version(text: &str) -> Option<(u32, u32, u32)> {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        let (seg1, rest) = (start, i);
        if i < b.len() && b[i] == b'.' {
            let s2 = i + 1;
            let mut j = s2;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            if j > s2 && j < b.len() && b[j] == b'.' {
                let s3 = j + 1;
                let mut k = s3;
                while k < b.len() && b[k].is_ascii_digit() {
                    k += 1;
                }
                if k > s3 {
                    let major = text[seg1..rest].parse().ok()?;
                    let minor = text[s2..j].parse().ok()?;
                    let patch = text[s3..k].parse().ok()?;
                    return Some((major, minor, patch));
                }
            }
        }
    }
    None
}

/// The CLI version used to gate `Since::New` keys: the project wrapper's
/// version pin first (see [`crate::wrapper`], zero spawn), then a probe of
/// the global `kotlin --version` via [`host::run_command`], cached; a failed
/// probe falls back to the 0.15.0 Stable anchor. Unit tests inject versions
/// directly through `module_yaml_completions_with_cli` instead.
pub fn cached_cli_version() -> (u32, u32, u32) {
    CLI_VERSION_CACHE.with(|cache| {
        if let Some(v) = cache.get() {
            return v;
        }
        let detected =
            host::run_command(&crate::cli::kotlin_host_command(&["--version"]), None, None)
                .ok()
                .and_then(|out| parse_cli_version(&format!("{}{}", out.stdout, out.stderr)))
                .unwrap_or((0, 15, 0));
        cache.set(Some(detected));
        detected
    })
}

/// The cached probe result only: never spawns a process, so it is safe
/// inside diagnostics budgets. `None` = the probe has not run yet.
pub fn cached_cli_version_cached_only() -> Option<(u32, u32, u32)> {
    CLI_VERSION_CACHE.with(|cache| cache.get())
}

/// CLI version for the completion key gates: the project wrapper's pin when
/// the wrapper scripts exist (they pin the exact CLI the project uses), else
/// the global probe cache.
pub fn cli_version_for(root: &str, read: &dyn Fn(&str) -> Option<String>) -> (u32, u32, u32) {
    if let Some(v) = crate::wrapper::detect(root, read).pinned_version() {
        return v;
    }
    cached_cli_version()
}

/// Test hook: clears the cached CLI version so a fresh probe (or fallback)
/// runs on the next `cached_cli_version`.
pub fn reset_cli_version_cache() {
    CLI_VERSION_CACHE.with(|cache| cache.set(None));
}

/// Completions for the current line of a module.yaml / project.yaml.
///
/// `line_prefix` is the text typed so far on the cursor line (from the line
/// start up to the caret); `at_line_start` is true when nothing but optional
/// indentation has been typed. The level is decided from the line prefix:
/// indentation only -> the sub-keys of the ancestor key path (`parent_path`,
/// top-level keys when empty); a `- ` list item -> `$catalog.` / `$libs.`
/// reference items in dependency sections, platform values under
/// `product.platforms`; `type` -> product types; a parent key with a colon
/// -> its second-level keys. Any other typed key prefix -> the full candidate
/// list at the resolved path (dot-qualified segments drill down; the frontend
/// filters by the typed word, so returning an empty list would kill the
/// popup).
pub fn module_yaml_completions(
    line_prefix: &str,
    at_line_start: bool,
    parent_path: &[String],
) -> Vec<CompletionItem> {
    module_yaml_completions_with_cli(line_prefix, at_line_start, parent_path, (0, 14, 1))
}

/// Same as [`module_yaml_completions`] with the CLI version injected (the
/// unit-test and lib-wiring entry point): `(0, 14, 1)` keeps the historical
/// Stable-only behavior; `(0, 16, 0)` surfaces `Since::New` keys.
pub fn module_yaml_completions_with_cli(
    line_prefix: &str,
    at_line_start: bool,
    parent_path: &[String],
    cli: (u32, u32, u32),
) -> Vec<CompletionItem> {
    module_yaml_completions_with_context(
        line_prefix,
        at_line_start,
        parent_path,
        cli,
        None,
        &[],
        None,
        None,
    )
}

/// Same as [`module_yaml_completions_with_cli`] with the module context
/// injected (P10-B/D3-1): `doc_text` carries the lines above the caret (for
/// the exclude-already-written-keys step), `module_platforms` the module's
/// `product.platforms` values (for the platform-applicability step) and
/// `product_type` the module's `product.type` value (for the official
/// `@ProductTypeSpecific` gate, 2026-12-17). `None`/empty keeps the
/// historical unfiltered behavior; the lib.rs wiring passes the real context.
pub fn module_yaml_completions_with_context(
    line_prefix: &str,
    at_line_start: bool,
    parent_path: &[String],
    cli: (u32, u32, u32),
    doc_text: Option<&str>,
    module_platforms: &[String],
    product_type: Option<&str>,
    chain: Option<(&str, &str, &dyn Fn(&str) -> Option<String>)>,
) -> Vec<CompletionItem> {
    let t = line_prefix.trim_start();
    // Leading whitespace of the caret line: the insert skeletons indent the
    // child structure relative to it (official Enter-handler indent = +2).
    let cursor_indent = line_prefix.len() - line_prefix.trim_start().len();
    let written: Vec<String> = doc_text
        .map(|doc| written_keys_under(doc, parent_path))
        .unwrap_or_default();
    let raw_top: Vec<String> = if parent_path.is_empty() {
        doc_text.map(written_raw_top_keys).unwrap_or_default()
    } else {
        Vec::new()
    };
    if at_line_start || t.is_empty() {
        return if parent_path.is_empty() {
            let mut items = top_key_items(
                cli,
                &written,
                &raw_top,
                product_type,
                module_platforms,
                cursor_indent,
            );
            nested_items_for_object(
                &[],
                cli,
                module_platforms,
                doc_text,
                product_type,
                cursor_indent,
                &mut items,
            );
            items
        } else {
            schema_subkeys(
                parent_path,
                cli,
                module_platforms,
                &written,
                product_type,
                cursor_indent,
                doc_text,
            )
        };
    }
    if t.starts_with('-') {
        // Platform values under `product.platforms`; catalog references in
        // dependency sections; unknown sections fall back to references.
        if parent_path.last().is_some_and(|k| k == "platforms")
            && parent_path.iter().any(|k| k == "product")
        {
            return PRODUCT_PLATFORMS
                .iter()
                .map(|k| item(k, CompletionKind::Value, Some("platform")))
                .collect();
        }
        let mut items: Vec<CompletionItem> = REF_PREFIXES
            .iter()
            .map(|p| item(p, CompletionKind::Constant, Some("catalog reference")))
            .collect();
        // SwiftPM dependency list-item keys (official
        // AmperSwiftPackageDependencyCompletionProvider): Since::New, CLI 0.15+,
        // dependencies/test-dependencies list items only.
        if new_keys_allowed(cli) && in_dependency_list_section(parent_path) {
            items.extend(swift_package_key_items(cursor_indent));
        }
        // Built-in aliases from the official BuiltInCatalog, filtered by the
        // feature gates evaluated on the current document (and, when wired,
        // its apply-template chain).
        match chain {
            Some((root, doc_path, read)) => {
                items.extend(builtin_alias_items_chain(
                    doc_text.unwrap_or(""),
                    root,
                    doc_path,
                    read,
                ));
            }
            None => items.extend(builtin_alias_items(doc_text)),
        }
        return items;
    }
    // `dependencies@…` variant typing.
    if let Some(rest) = t.strip_prefix("dependencies@") {
        let rest = rest.trim_start_matches(':').trim_start();
        return DEP_PLATFORM_VARIANTS
            .iter()
            .filter(|p| p.starts_with(rest))
            .map(|p| {
                item(
                    &format!("dependencies@{p}"),
                    CompletionKind::Property,
                    Some("platform variant"),
                )
            })
            .collect();
    }
    if t.starts_with("type") {
        return product_type_values();
    }
    let sett = "settings";
    if let Some(rest) = t.strip_prefix(sett) {
        let rest = rest.trim_start_matches(':').trim();
        // 点号限定前缀（`settings.kotlin.`、部分段 `settings.ko`）不在站点内
        // 整段推 path——entries_at 会落空返回空；落到下方通用分支逐段下钻。
        if !rest.contains('.') {
            let mut path = vec![sett.to_string()];
            if !rest.is_empty() {
                path.push(rest.to_string());
            }
            return schema_subkeys(
                &path,
                cli,
                module_platforms,
                &written,
                product_type,
                cursor_indent,
                doc_text,
            );
        }
    }
    if let Some(rest) = t.strip_prefix("product") {
        if let Some(after) = rest.strip_prefix(':') {
            let after_trim = after.trim_start();
            if after_trim.is_empty() {
                // Object value position: official handleObjectTypeCompletion
                // offers `{...}` + the @Shorthand property values
                // (product.type enum values).
                return object_value_items(&["product".to_string()]);
            }
            if let Some(inner) = after_trim.strip_prefix('{') {
                let inner = inner.trim();
                if inner.is_empty() {
                    return schema_subkeys(
                        &["product".to_string()],
                        cli,
                        module_platforms,
                        &written,
                        product_type,
                        cursor_indent,
                        doc_text,
                    );
                }
                if !inner.contains('.') {
                    return Vec::new();
                }
            } else if !after_trim.contains('.') {
                // Value content already typed (scalar shorthand/flow prefix):
                // the front-end filters the full candidate list, but our
                // schema-surface contract returns no key suggestions here.
                if !after_trim.starts_with("type") {
                    return Vec::new();
                }
                return product_type_values();
            }
        } else if rest.trim_start_matches('{').trim_start().is_empty() {
            return schema_subkeys(
                &["product".to_string()],
                cli,
                module_platforms,
                &written,
                product_type,
                cursor_indent,
                doc_text,
            );
        } else if rest.starts_with("type") {
            return product_type_values();
        } else if !rest.contains('.') {
            return Vec::new();
        }
        // 含点号的限定前缀（`product.platforms.` 等）落到通用分支下钻。
    }
    // 值位置：`key: `（冒号后无内容）→ 按键类型给枚举/布尔值/对象 shorthand。
    if let Some(colon) = t.find(':') {
        let key = t[..colon].trim();
        if !key.is_empty()
            && t[colon + 1..].trim().is_empty()
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '@' || c == '.')
        {
            return value_completions(parent_path, key, &[]);
        }
        // 冒号后已有内容（标量值写了一半、flow 映射）：值位不建议键，保持空。
        return Vec::new();
    }
    // 通用键名前缀补全：`t` 为正在输入的键名（未命中任何专用站点）。契约
    // （对齐官方 AmperSchemaCompletionProvider 路径查找 + 前端过滤）：宿主
    // 不做服务端过滤、打字每键重问插件；前端 completion.ts 以当前词
    // （WORD_BEFORE 点号断词）对 label 做大小写不敏感子序列过滤
    // （pruneItems），故这里返回该位置完整候选表——不按前缀过滤、不排除
    // 已写键、不做平台过滤（这三层都交前端/上下文场景处理）。产品类型门控
    // 例外：官方在路径模型层即按 specificToProducts 剪枝，且前端无从知道
    // product.type，故此处仍按真实类型过滤（键集语义，非前缀过滤）。
    let mut path: Vec<String> = parent_path.to_vec();
    let parts: Vec<&str> = t.split('.').collect();
    // 点号限定路径：除最后一段外的完整段逐段下钻——先归一（test-/@ 变体，
    // D3-3），再要求 entries_at 可解析才并入；不可解析即停，垃圾段不炸。
    for seg in &parts[..parts.len() - 1] {
        let seg = normalize_schema_path(&[(*seg).to_string()]);
        let Some(seg) = seg.first() else { break };
        path.push(seg.clone());
        let normalized = normalize_schema_path(&path);
        let refs: Vec<&str> = normalized.iter().map(String::as_str).collect();
        if entries_at(&refs).is_empty() {
            path.pop();
            break;
        }
    }
    if path.is_empty() {
        let mut items = top_key_items(cli, &[], &[], product_type, module_platforms, cursor_indent);
        nested_items_for_object(
            &[],
            cli,
            module_platforms,
            doc_text,
            product_type,
            cursor_indent,
            &mut items,
        );
        items
    } else {
        schema_subkeys(&path, cli, &[], &[], product_type, cursor_indent, doc_text)
    }
}

/// Completions for catalog references typed on the current line.
///
/// `typed` is the line prefix text; when it contains `$catalog.` or `$libs.`
/// the keys after it are filtered by prefix and returned as full reference
/// items (`$catalog.ktor`). No catalog keys (missing catalog.yaml) yields an
/// empty list silently.
pub fn catalog_completions(catalog_keys: &[String], typed: &str) -> Vec<CompletionItem> {
    for prefix in REF_PREFIXES {
        let Some(idx) = typed.find(prefix) else {
            continue;
        };
        let rest = &typed[idx + prefix.len()..];
        return catalog_keys
            .iter()
            .filter(|k| k.starts_with(rest))
            .map(|k| {
                let label = format!("{prefix}{k}");
                item(&label, CompletionKind::Constant, Some("catalog key"))
            })
            .collect();
    }
    Vec::new()
}

/// UTF-16 column of the `n`-th char boundary in `s` (clamped to the end).
fn utf16_col(s: &str, byte_idx: usize) -> u32 {
    let idx = s.floor_char_boundary(byte_idx.min(s.len()));
    s[..idx].encode_utf16().count() as u32
}

/// The catalog key referenced at `at`, together with the matched prefix
/// (`$catalog.` / `$libs.`) and the reference's UTF-16 column span, when the
/// cursor sits inside a `$catalog.key` / `$libs.key` occurrence on its line.
fn key_at(text: &str, at: Position) -> Option<(String, String, u32, u32)> {
    let line = text.lines().nth(at.line as usize)?;
    let mut u16_off = 0u32;
    let mut byte_off = 0usize;
    for ch in line.chars() {
        if u16_off + ch.len_utf16() as u32 > at.character {
            break;
        }
        u16_off += ch.len_utf16() as u32;
        byte_off += ch.len_utf8();
    }
    for prefix in REF_PREFIXES {
        // Scan occurrences of the prefix in the line (byte-wise).
        let mut from = 0;
        while let Some(rel) = line[from..].find(prefix) {
            let start = from + rel;
            let key_start = start + prefix.len();
            let key_end = line[key_start..]
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-'))
                .map(|r| key_start + r)
                .unwrap_or(line.len());
            if key_end > key_start && byte_off >= start && byte_off <= key_end {
                // The whole reference (`$catalog.xxx`) counts as the
                // clickable span: a cursor anywhere inside it resolves.
                let col = utf16_col(line, start);
                let key = line[key_start..key_end].to_string();
                let end_col = col + (prefix.len() + key.len()) as u32;
                return Some((prefix.to_string(), key, col, end_col));
            }
            from = key_end.max(key_start + 1);
        }
    }
    None
}

/// Candidate catalog files for the module.yaml at `doc_path`: `catalog.yaml`
/// or `libs.versions.toml` in the document's directory or any ancestor.
fn catalog_candidates(doc_path: &str) -> Vec<String> {
    let mut dirs: Vec<String> = Vec::new();
    let mut dir: Option<std::path::PathBuf> = std::path::Path::new(doc_path)
        .parent()
        .map(|p| p.to_path_buf());
    while let Some(d) = dir {
        dirs.push(d.to_string_lossy().replace('\\', "/"));
        dir = d.parent().map(|p| p.to_path_buf());
    }
    let mut out = Vec::new();
    for d in &dirs {
        out.push(format!("{d}/catalog.yaml"));
    }
    for d in &dirs {
        out.push(format!("{d}/libs.versions.toml"));
    }
    out
}

/// Candidates ordered by the reference prefix: a `$catalog.` reference looks
/// at `catalog.yaml` files first, a `$libs.` reference at `libs.versions.toml`
/// files first (the other file kind remains a fallback in both cases).
fn ordered_candidates(doc_path: &str, prefix: &str) -> Vec<String> {
    let mut out = catalog_candidates(doc_path);
    if prefix == "$libs." {
        // catalog_candidates returns [yaml…, toml…]; rotate for $libs.
        let split = out
            .iter()
            .position(|p| p.ends_with(".toml"))
            .unwrap_or(out.len());
        let tomls: Vec<String> = out.drain(split..).collect();
        let mut rotated = tomls;
        rotated.append(&mut out);
        out = rotated;
    }
    out
}

/// Location (0-based line, UTF-16 columns) of a YAML declaration of `key`:
/// any indented `key:` line, preferring one inside the top-level `catalog:`
/// section over same-named keys elsewhere (e.g. under `defaults:`), and an
/// exact key over a Gradle-folded alias (`androidx-activity-compose`
/// matches the `$libs.androidx.activity.compose` reference).
fn yaml_declaration(content: &str, key: &str) -> Option<(usize, u32, u32)> {
    let catalog_section_at = content
        .lines()
        .position(|l| l.trim() == "catalog:" && !l.starts_with(char::is_whitespace));
    let mut exact_in_section: Option<(usize, u32, u32)> = None;
    let mut exact_fallback: Option<(usize, u32, u32)> = None;
    let mut folded: Option<(usize, u32, u32)> = None;
    for (i, line) in content.lines().enumerate() {
        let trimmed = line.trim_start();
        let Some(colon) = trimmed.find(':') else {
            continue;
        };
        let name = &trimmed[..colon];
        if name.is_empty()
            || !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
        {
            continue;
        }
        let exact = name == key;
        if !exact && catalog_segments(name) != catalog_segments(key) {
            continue;
        }
        let col = utf16_col(line, line.len() - trimmed.len());
        let span = name.encode_utf16().count() as u32;
        let hit = (i, col, col + span);
        let in_catalog_section = catalog_section_at.map(|s| i > s).unwrap_or(false);
        if exact && in_catalog_section {
            if exact_in_section.is_none() {
                exact_in_section = Some(hit);
            }
        } else if exact {
            if exact_fallback.is_none() {
                exact_fallback = Some(hit);
            }
        } else if folded.is_none() {
            folded = Some(hit);
        }
    }
    exact_in_section.or(exact_fallback).or(folded)
}

/// Whether `name` looks like a version-catalog entry name (alnum plus the
/// catalog punctuation `.`, `-`, `_`; rejects comments or prose).
fn is_catalog_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
}

/// Gradle-style catalog alias segments: `-`, `_` and `.` inside an alias are
/// all segment separators, and a `$libs.`/`$catalog.` reference spells the
/// segments joined with dots. Official CLI semantics —
/// simple-gradle-version-catalog{.toml,.yaml,.result.txt} in the reference
/// sources resolve `my-lib` and `my_lib_with_underscores` from
/// `$libs.my.lib` / `$libs.my.lib.with.underscores`.
pub(crate) fn catalog_segments(name: &str) -> Vec<&str> {
    name.split(['-', '_', '.'])
        .filter(|s| !s.is_empty())
        .collect()
}

/// Exact alias match first, then Gradle-style segment folding
/// (`my-lib` matches the `$libs.my.lib` reference).
pub(crate) fn catalog_name_matches(name: &str, key: &str) -> bool {
    name == key || catalog_segments(name) == catalog_segments(key)
}

/// Location of a TOML declaration of `key` in a `libs.versions.toml`:
/// either an inline assignment `name = …` (the `[versions]` table style) or
/// a section header `[libraries.<key>]` / `[versions.<key>]`. Scanned
/// linearly; an exact alias match wins over a Gradle-folded one.
fn toml_declaration(content: &str, key: &str) -> Option<(usize, u32, u32)> {
    for (i, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            // Section header: [libraries.<key>] or [versions.<key>].
            if let Some(end) = trimmed.find(']') {
                let inner = &trimmed[1..end];
                let segs: Vec<&str> = inner.split('.').collect();
                if segs.len() >= 2
                    && (segs[0] == "libraries" || segs[0] == "versions")
                    && catalog_name_matches(&segs[1..].join("."), key)
                {
                    let col = utf16_col(line, line.len() - line.trim_start().len());
                    let span = trimmed[..=end].encode_utf16().count() as u32;
                    return Some((i, col, col + span));
                }
            }
            continue;
        }
        if trimmed.starts_with('#') {
            continue;
        }
        // Inline assignment: `name = …` (value may be a string or a table).
        if let Some(eq) = trimmed.find('=') {
            let name = trimmed[..eq].trim().trim_matches('"');
            if catalog_name_matches(name, key) && is_catalog_name(name) {
                let col = utf16_col(line, line.len() - line.trim_start().len());
                return Some((i, col, col + name.encode_utf16().count() as u32));
            }
        }
    }
    None
}

/// Locate the definition of the `$catalog.<key>` / `$libs.<key>` reference at
/// `at` in the document `text` (path `doc_path`): searches the catalog files
/// (resolved through `read`) above the document — `catalog.yaml` with YAML
/// `key:` declarations, `libs.versions.toml` with TOML `name = …` / section
/// declarations — and returns the declaring line's location (0-based line,
/// UTF-16 columns). Returns `None` when the cursor is not on a reference, no
/// catalog file exists, or the key is not declared.
pub fn catalog_definition(
    doc_path: &str,
    text: &str,
    at: Position,
    read: &dyn Fn(&str) -> Option<String>,
) -> Option<Location> {
    let (prefix, key, _start_col, _end_col) = key_at(text, at)?;
    for candidate in ordered_candidates(doc_path, &prefix) {
        let Some(content) = read(&candidate) else {
            continue;
        };
        let found = if candidate.ends_with(".toml") {
            toml_declaration(&content, &key)
        } else {
            yaml_declaration(&content, &key)
        };
        if let Some((i, col, end)) = found {
            return Some(Location {
                path: candidate,
                range: Range {
                    start: Position::new(i as u32, col),
                    end: Position::new(i as u32, end),
                },
            });
        }
    }
    None
}

/// The `//project-root-relative` path referenced at `at`: any `//`-prefixed
/// word on the line (`//templates/foo.module-template.yaml` in `apply`,
/// `//shared` in dependency lists — the official plugin navigates these
/// through AmperPathReference / AmperTemplateFileReference /
/// AmperModuleDependencyReference). Returns the path text and its UTF-16 span.
/// A `//` inside a URL scheme (`https://…`) is not a reference.
pub(crate) fn path_at(text: &str, at: Position) -> Option<(String, u32, u32)> {
    let line = text.lines().nth(at.line as usize)?;
    let mut u16_off = 0u32;
    let mut byte_off = 0usize;
    for ch in line.chars() {
        if u16_off + ch.len_utf16() as u32 > at.character {
            break;
        }
        u16_off += ch.len_utf16() as u32;
        byte_off += ch.len_utf8();
    }
    let is_path_char =
        |c: char| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '@');
    let mut from = 0;
    while let Some(rel) = line[from..].find("//") {
        let start = from + rel;
        // URL scheme guard: the `//` of `https://…` has a `:` directly before it.
        if start > 0 && line[..start].ends_with(':') {
            from = start + 2;
            continue;
        }
        let path_end = line[start..]
            .find(|c: char| !is_path_char(c))
            .map(|r| start + r)
            .unwrap_or(line.len());
        if path_end > start + 2 && byte_off >= start && byte_off <= path_end {
            let col = utf16_col(line, start);
            let word = line[start..path_end].to_string();
            let end_col = col + word.encode_utf16().count() as u32;
            return Some((word, col, end_col));
        }
        from = path_end.max(start + 2);
    }
    None
}

/// Definition of the `//…` project-root-relative path at `at` (`root` is the
/// project.yaml root, matching the `//path` resolution semantics): the file
/// itself when it exists, else `<dir>/module.yaml` for a module directory.
pub fn path_reference_definition(
    root: &str,
    text: &str,
    at: Position,
    read: &dyn Fn(&str) -> Option<String>,
) -> Option<Location> {
    let (path, _col, _end) = path_at(text, at)?;
    let rel = path.trim_start_matches('/');
    let base = root.trim_end_matches('/');
    let target = format!("{base}/{rel}");
    let module = format!("{target}/module.yaml");
    for candidate in [target, module] {
        if read(&candidate).is_some() {
            return Some(Location {
                path: candidate,
                range: Range {
                    start: Position::new(0, 0),
                    end: Position::new(0, 0),
                },
            });
        }
    }
    None
}

/// The in-progress `//project-root-relative` value the caret is typing
/// (`- //te` in `apply`, `- //sh` in a dependency list): the trailing
/// `//`-token of the line prefix when it contains no whitespace and is not
/// part of a URL scheme. `None` elsewhere — `/` is not a key-name character,
/// so a bare `//` token always sits in a value position.
pub fn path_value_draft(prefix: &str) -> Option<String> {
    let r = prefix.rfind("//")?;
    let token = &prefix[r..];
    if token.chars().any(char::is_whitespace) {
        return None;
    }
    // URL guard: the `//` of `https://…` follows the scheme colon directly.
    if r > 0 && prefix[..r].ends_with(':') {
        return None;
    }
    // Value-position context: the token must start the position — preceded by
    // whitespace (`- //`, `key: //`) or the line start.
    if r > 0 && !prefix[..r].ends_with(char::is_whitespace) {
        return None;
    }
    Some(token.to_string())
}

/// Completions for a `//…` value being typed (official
/// `AmperTemplateCompletionProvider` / `AmperModuleDirectoryCompletionProvider`):
/// in an `apply` section the project's `*.module-template.yaml` files, in a
/// dependency section the directories holding a `module.yaml`, and in
/// `project.yaml`'s `modules` list the module directories not already listed
/// (`AmperModuleDirectoryCompletionProvider` serves `isAmperProjectFile` +
/// tree path `modules.[]`, excluding files already in the project). All
/// candidates are `//<root-relative>` full candidates (front-end contract:
/// full candidate table, prefix filtering left to the front end; the typed
/// section here only narrows the leading `//` prefix, mirroring
/// `catalog_completions`).
/// `find` wraps `Project::find_files` (the project.read-granted file glob —
/// `host::fs::read_dir` needs `fs.read` grants and is unavailable inside the
/// project).
pub fn path_value_completions(
    parent_path: &[String],
    draft: &str,
    root: &str,
    doc_path: &str,
    doc_text: &str,
    find: &dyn Fn(&str, u32) -> Vec<String>,
) -> Vec<CompletionItem> {
    let last = parent_path.last().map(String::as_str).unwrap_or("");
    // `@platform` variants (`dependencies@android`) share the section semantics.
    let base = last.split('@').next().unwrap_or(last);
    enum Mode {
        Template,
        Module,
        ProjectModule,
    }
    let is_project_file = doc_path
        .rsplit(['/', '\\'])
        .next()
        .is_some_and(|f| f.eq_ignore_ascii_case("project.yaml"));
    let mode = if base == "apply" {
        Some((
            Mode::Template,
            "**/*.module-template.yaml",
            "module template",
        ))
    } else if base == "modules" && is_project_file {
        Some((Mode::ProjectModule, "**/module.yaml", "module directory"))
    } else if DEP_LIST_KEYS.contains(&base) {
        Some((Mode::Module, "**/module.yaml", "module directory"))
    } else {
        None
    };
    let Some((mode, glob, detail)) = mode else {
        return Vec::new();
    };
    // `project.yaml modules`: exclude module directories already listed
    // (official `projectContext.amperModuleFiles.contains(file)` check).
    let existing_modules: Vec<String> = if matches!(mode, Mode::ProjectModule) {
        let mut out = Vec::new();
        let mut in_modules = false;
        let mut mod_indent = 0usize;
        for raw in doc_text.lines() {
            let t = raw.trim_start();
            let indent = raw.len() - t.len();
            if !in_modules {
                if let Some(rest) = t.strip_prefix("modules:") {
                    in_modules = true;
                    mod_indent = indent;
                    let rest = rest.trim();
                    if rest.starts_with('[') {
                        let inner = rest.trim_start_matches('[').trim_end_matches(']');
                        for s in inner.split(',') {
                            let s = s.split('#').next().unwrap_or(s).trim();
                            let s = s.trim_matches('"').trim_matches('\'');
                            if !s.is_empty() {
                                out.push(s.to_string());
                            }
                        }
                        in_modules = false;
                    }
                }
                continue;
            }
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            if indent <= mod_indent {
                break;
            }
            if let Some(item) = t.strip_prefix('-') {
                let item = item.split('#').next().unwrap_or(item).trim();
                let item = item.trim_matches('"').trim_matches('\'');
                if !item.is_empty() {
                    out.push(item.to_string());
                }
            }
        }
        out
    } else {
        Vec::new()
    };
    let root = root.trim_end_matches('/');
    let typed = draft.trim_start_matches('/');
    find(glob, 500)
        .into_iter()
        .filter(|p| p != doc_path)
        .filter_map(|p| {
            let rel = p.strip_prefix(root)?.trim_start_matches('/');
            let rel = match mode {
                // The directory holding the module.yaml, not the file itself;
                // a module.yaml at the project root has no `//` reference.
                Mode::Module | Mode::ProjectModule => rel.strip_suffix("/module.yaml")?.to_string(),
                Mode::Template => {
                    // Defensive: the glob backend must have honored the
                    // pattern — skip anything that is not a template file
                    // regardless.
                    let file = rel.rsplit('/').next().unwrap_or(rel);
                    if file.ends_with(".module-template.yaml") {
                        rel.to_string()
                    } else {
                        return None;
                    }
                }
            };
            if rel.is_empty() {
                return None;
            }
            if matches!(mode, Mode::ProjectModule)
                && existing_modules.iter().any(|m| {
                    let m = m.strip_prefix("//").unwrap_or(m);
                    let m = m.strip_prefix("./").unwrap_or(m);
                    m.trim_end_matches('/') == rel
                })
            {
                return None;
            }
            Some(rel)
        })
        .filter(|rel| rel.starts_with(typed))
        .map(|rel| item(&format!("//{rel}"), CompletionKind::Constant, Some(detail)))
        .collect()
}

/// Keys *declared* in a catalog file (`catalog.yaml`): any `key:` line with
/// indentation, excluding the top-level section names themselves. These are
/// merged with the referenced keys for completion.
pub fn declared_catalog_keys(catalog_text: &str) -> Vec<String> {
    let mut keys = Vec::new();
    for line in catalog_text.lines() {
        if !line.starts_with(char::is_whitespace) {
            continue;
        }
        let trimmed = line.trim_start();
        let Some(colon) = trimmed.find(':') else {
            continue;
        };
        let key = &trimmed[..colon];
        if !key.is_empty()
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
            && !keys.iter().any(|k: &String| k == key)
        {
            keys.push(key.to_string());
        }
    }
    keys
}

/// Keys *declared* in a `libs.versions.toml` (Gradle-style version catalog):
/// the entry names of the `[libraries]` table, both the inline form
/// (`name = { module = … }`) and the section form (`[libraries.name]`).
/// These feed `$libs.` completion the same way `declared_catalog_keys`
/// feeds `$catalog.`.
pub fn declared_toml_library_keys(toml_text: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let mut in_libraries = false;
    for line in toml_text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_libraries = trimmed.starts_with("[libraries]");
            // `[libraries.name]` itself declares an entry.
            if let Some(name) = trimmed
                .trim_start_matches('[')
                .trim_end_matches(']')
                .strip_prefix("libraries.")
            {
                let name = name.trim().trim_matches('"');
                if is_catalog_name(name) && !keys.iter().any(|k: &String| k == name) {
                    keys.push(name.to_string());
                }
            }
            continue;
        }
        if !in_libraries || trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(eq) = trimmed.find('=') {
            let name = trimmed[..eq].trim().trim_matches('"');
            if is_catalog_name(name) && !keys.iter().any(|k: &String| k == name) {
                keys.push(name.to_string());
            }
        }
    }
    keys
}

// ---- 条件化内建目录补全模型（事实源 catalog.kt BuiltInCatalog）----

/// `settings:` 节内一个键的扫描结果：缩进、从 `settings` 起的点路径、
/// 键名与冒号后的原始值（已剥行尾注释）。
struct SettingsKv {
    indent: usize,
    path: Vec<String>,
    key: String,
    value: String,
}

/// `key: value` 切分（首个冒号；值剥行尾 ` #` 注释）。无冒号 → None。
fn split_yaml_kv(t: &str) -> Option<(String, String)> {
    let (k, v) = t.split_once(':')?;
    let mut value = v.trim();
    if let Some(pos) = value.find(" #") {
        value = value[..pos].trim();
    }
    Some((k.trim().to_string(), value.to_string()))
}

/// 逐行展开 `settings:` 节（块式映射；流式 `{ ... }` 不展开，按缺席处理）。
fn settings_kv_lines(text: &str) -> Vec<SettingsKv> {
    const SETTINGS_KEY: &str = "settings";
    let mut in_section = false;
    let mut stack: Vec<(usize, String)> = Vec::new();
    let mut out = Vec::new();
    for raw in text.lines() {
        let t = raw.trim_start();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let indent = raw.len() - t.len();
        let Some((key, value)) = split_yaml_kv(t) else {
            continue;
        };
        if indent == 0 {
            if in_section {
                break; // `settings:` 节结束（下一个顶层键）。
            }
            if key == SETTINGS_KEY && value.is_empty() {
                in_section = true;
                stack.clear();
            }
            continue;
        }
        if !in_section {
            continue;
        }
        while stack.last().is_some_and(|(i, _)| *i >= indent) {
            stack.pop();
        }
        let mut path: Vec<String> = stack.iter().map(|(_, k)| k.clone()).collect();
        path.push(key.clone());
        out.push(SettingsKv {
            indent,
            path,
            key,
            value,
        });
        stack.push((indent, out.last().unwrap().key.clone()));
    }
    out
}

/// feature 门控的文本判定结果（`settings:` 节扫描）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FeatureState {
    /// 单行式 `<feature>: enabled` 或块式内 `enabled: true`。
    Enabled,
    /// `enabled: false`——显式覆盖模板，直接否定。
    Disabled,
    /// 提及了 feature 但取值无法判定（解析异常）——调用方保守降级。
    Unknown,
    /// feature 未提及，或块内没有 `enabled` 行（CLI 深合并语义：缺省
    /// ≠ 显式关闭，模板链上的 `enabled: true` 仍应生效——dsm_mobile
    /// shared/module.yaml 实测形态）。
    Absent,
}

/// 扫描 `settings:` 节判定 `<feature>`（点路径，如 "kotlin.dataframe"）的
/// 启用状态。习语对齐 runconfigs 的 compose 判定：单行式 `<feature>: enabled`、
/// 块式 `<feature>:`（enabled true/false；缺省=未定，交由 apply 链续查）。
pub fn text_feature_state(text: &str, feature: &str) -> FeatureState {
    for kv in settings_kv_lines(text) {
        let joined = kv.path.join(".");
        if joined == feature {
            match kv.value.as_str() {
                "" => {} // 块式：看子键 enabled，缺省则保持 Absent。
                "enabled" => return FeatureState::Enabled,
                _ => return FeatureState::Unknown, // 其他内联值（版本串等）无法判定。
            }
        } else if joined == format!("{feature}.enabled") {
            match kv.value.as_str() {
                "true" => return FeatureState::Enabled,
                "false" => return FeatureState::Disabled,
                _ => return FeatureState::Unknown,
            }
        }
    }
    FeatureState::Absent // 未提及或块内缺省 → 链上可续查。
}

/// `settings:` 节内 `<feature>` 块的 `version:` 子键值（剥引号）；无 → None。
pub fn text_feature_version(text: &str, feature: &str) -> Option<String> {
    let kvs = settings_kv_lines(text);
    let depth = feature.split('.').count();
    for (i, kv) in kvs.iter().enumerate() {
        if kv.path.len() == depth && kv.path.join(".") == feature && kv.value.is_empty() {
            for next in &kvs[i + 1..] {
                if next.path.len() <= kv.path.len() {
                    break; // 离开 feature 块。
                }
                if next.path.len() == depth + 1 && next.key == "version" {
                    let v = next.value.trim_matches('"').trim_matches('\'');
                    return if v.is_empty() {
                        None
                    } else {
                        Some(v.to_string())
                    };
                }
            }
            return None;
        }
    }
    None
}

/// 版本比较 `<`：逐段取前导数字；带 qualifier 的版本（如 1.8.0-beta01）
/// 小于无 qualifier 的同数值版本（ComparableVersion 语义）。首段无数字 → None。
pub(crate) fn version_lt(value: &str, bound: &str) -> Option<bool> {
    fn parse(s: &str) -> Option<(Vec<u32>, bool)> {
        let mut nums = Vec::new();
        let mut qualified = false;
        for seg in s.split('.') {
            let digits: String = seg.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.is_empty() {
                if nums.is_empty() {
                    return None;
                }
                qualified = true;
                nums.push(0);
            } else {
                nums.push(digits.parse::<u32>().ok()?);
                if seg.len() > digits.len() {
                    qualified = true;
                }
            }
        }
        Some((nums, qualified))
    }
    let (a, a_qual) = parse(value)?;
    let (b, _) = parse(bound)?;
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return Some(x < y);
        }
    }
    Some(a_qual)
}

fn alias_item(name: &str) -> CompletionItem {
    item(
        &format!("${name}"),
        CompletionKind::Constant,
        Some("built-in catalogue alias"),
    )
}

/// 按门控过滤后的内建目录别名补全项。任一 feature 无法判定（Unknown）→
/// 保守降级：只提供无门控的 4 个 kotlin.* 别名；materialIcons 两条还需
/// compose 版本 < 1.8.0，版本解析不到或比较失败 → 排除。
fn builtin_alias_items_impl(
    gate: &dyn Fn(&str) -> Option<bool>,
    compose_version: &dyn Fn() -> Option<String>,
) -> Vec<CompletionItem> {
    use crate::catalog_data::BUILTIN_ALIASES;
    let mut gates: Vec<&str> = BUILTIN_ALIASES.iter().filter_map(|a| a.gate).collect();
    gates.sort_unstable();
    gates.dedup();
    if gates.iter().any(|g| gate(g).is_none()) {
        return BUILTIN_ALIASES
            .iter()
            .filter(|a| a.gate.is_none())
            .map(|a| alias_item(a.name))
            .collect();
    }
    BUILTIN_ALIASES
        .iter()
        .filter(|a| {
            let Some(g) = a.gate else {
                return true;
            };
            if !gate(g).unwrap_or(false) {
                return false;
            }
            match a.version_rule {
                None => true,
                Some((_, _, bound)) => matches!(
                    compose_version().and_then(|v| version_lt(&v, bound)),
                    Some(true)
                ),
            }
        })
        .map(|a| alias_item(a.name))
        .collect()
}

pub(crate) fn text_gate_bool(text: &str, feature: &str) -> Option<bool> {
    match text_feature_state(text, feature) {
        FeatureState::Enabled => Some(true),
        FeatureState::Disabled | FeatureState::Absent => Some(false),
        FeatureState::Unknown => None,
    }
}

/// 纯文本（无 apply 链）求值入口：`doc_text` 为当前文档全文。
pub fn builtin_alias_items(doc_text: Option<&str>) -> Vec<CompletionItem> {
    let text = doc_text.unwrap_or("");
    builtin_alias_items_impl(&|f| text_gate_bool(text, f), &|| {
        text_feature_version(text, "compose")
    })
}

/// feature 版本值的 apply 链查找：本体 → 沿 `apply:` 模板递归，首个命中
/// 即返回。`feature` 为 settings 点路径块名（"compose"、"kotlin.dataframe"…）。
pub(crate) fn feature_version_via_chain(
    text: &str,
    feature: &str,
    root: &str,
    dir: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    if let Some(v) = text_feature_version(text, feature) {
        return Some(v);
    }
    for entry in crate::runconfigs::apply_entries(text) {
        let path = crate::runconfigs::resolve_apply_path(root, dir, &entry);
        if path.is_empty() {
            continue;
        }
        if let Some(t) = read(&path) {
            let pdir = std::path::Path::new(&path)
                .parent()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            if let Some(v) = feature_version_via_chain(&t, feature, root, &pdir, read) {
                return Some(v);
            }
        }
    }
    None
}

/// apply 链感知、memoize 的门控求值器对（补全与诊断共用）：feature 判定
/// 先看本体再沿 `apply:` 模板递归；链上文件在求值器生命周期内不变，结果
/// 按 feature 名缓存——258 别名逐条重复全链 IPC 读会撞宿主 500ms 硬超时
/// （8fdcfc8 教训）。compose 版本求值同链、单值缓存。
pub(crate) fn chain_alias_gates<'a>(
    doc_text: &'a str,
    root: String,
    dir: String,
    read: &'a dyn Fn(&str) -> Option<String>,
) -> (
    impl Fn(&str) -> Option<bool> + 'a,
    impl Fn() -> Option<String> + 'a,
) {
    let gate_cache: std::cell::RefCell<std::collections::HashMap<String, Option<bool>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    let version_cache: std::cell::RefCell<Option<Option<String>>> = std::cell::RefCell::new(None);
    let (root_v, dir_v) = (root.clone(), dir.clone());
    (
        move |f: &str| {
            if let Some(v) = gate_cache.borrow().get(f) {
                return *v;
            }
            let mut visited = std::collections::HashSet::new();
            let v = crate::runconfigs::feature_state_via_chain(
                &root,
                &dir,
                doc_text,
                f,
                read,
                &mut visited,
            );
            gate_cache.borrow_mut().insert(f.to_string(), v);
            v
        },
        move || {
            let mut cached = version_cache.borrow_mut();
            if cached.is_none() {
                *cached = Some(feature_version_via_chain(
                    doc_text, "compose", &root_v, &dir_v, read,
                ));
            }
            cached.as_ref().and_then(|v| v.clone())
        },
    )
}

/// apply 链感知入口（lib.rs 接线）：`root` 项目根、`doc_path` 文档路径、
/// `read` 宿主读文件。feature 判定先看本体，再沿 apply 链；链上任一文件
/// 出现 Unknown → 保守降级。
pub fn builtin_alias_items_chain(
    doc_text: &str,
    root: &str,
    doc_path: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<CompletionItem> {
    let dir = std::path::Path::new(doc_path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let (gate, compose_version) = chain_alias_gates(doc_text, root.to_string(), dir, read);
    builtin_alias_items_impl(&gate, &compose_version)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(items: &[CompletionItem]) -> Vec<String> {
        items.iter().map(|i| i.label.clone()).collect()
    }

    #[test]
    fn key_path_truncates_by_cursor_indent() {
        // 真实文件形态（dsm_mobile/shared/module.yaml 尾部）：光标行自身缩进
        // 约束祖先栈——indent N 只保留缩进 < N 的祖先（同缩进=兄弟）。
        // 文件尾缩进 0 处输入顶层键时，旧实现把上方最深块链当上下文，顶层
        // 前缀/行首空补全落空（2026-12-17 dogfood 实测缺陷）。
        let text = "product:\n  type: kmp/lib\napply:\n  - //t.yaml\ndependencies:\n  - $libs.a\ntest-dependencies:\n  - $libs.b\nsettings:\n  kotlin:\n    version: 1.9\n  compose:\n    enabled: true\n";
        let end = text.lines().count();
        // 文件尾缩进 0：顶层键位 → 无祖先。
        assert!(key_path_at_indent(text, end, 0).is_empty());
        // 文件尾缩进 2：settings 子键层。
        assert_eq!(key_path_at_indent(text, end, 2), vec!["settings"]);
        // `kotlin:` 块内缩进 4（compose 行之前，line 11）：kotlin 子键层。
        assert_eq!(key_path_at_indent(text, 11, 4), vec!["settings", "kotlin"]);
        // 缩进 6（compilerPlugins 列表项）：完整链保留。
        assert_eq!(
            key_path_at_indent(text, end, 6),
            vec!["settings", "compose", "enabled"]
        );
        // 旧签名（无截断）保持最深链：hover 等既有调用不变。
        assert_eq!(
            key_path_at(text, end),
            vec!["settings", "compose", "enabled"]
        );
    }

    #[test]
    fn typed_prefix_at_file_end_indent_zero_gives_top_keys() {
        // 缺陷 ②③：文件尾缩进 0 输入 `de` / `prod` → 旧实现上下文解析成
        // 最深链而落空；截断后顶层键位给全量键表（前端按词过滤）。
        let doc = "product:\n  type: kmp/lib\napply:\n  - //t.yaml\ndependencies:\n  - $libs.a\ntest-dependencies:\n  - $libs.b\nsettings:\n  kotlin:\n    version: 1.9\n  compose:\n    enabled: true\n";
        let parent = key_path_at_indent(doc, doc.lines().count(), 0);
        assert!(parent.is_empty(), "{parent:?}");
        let de = labels(&module_yaml_completions_with_context(
            "de",
            false,
            &parent,
            (0, 14, 1),
            Some(doc),
            &[],
            None,
            None,
        ));
        assert!(
            de.contains(&"dependencies".to_string()),
            "de → dependencies: {de:?}"
        );
        let prod = labels(&module_yaml_completions_with_context(
            "prod",
            false,
            &parent,
            (0, 14, 1),
            Some(doc),
            &[],
            None,
            None,
        ));
        assert!(
            prod.contains(&"product".to_string()),
            "prod → product: {prod:?}"
        );
        let set = labels(&module_yaml_completions_with_context(
            "set",
            false,
            &parent,
            (0, 14, 1),
            Some(doc),
            &[],
            None,
            None,
        ));
        assert!(
            set.contains(&"settings".to_string()),
            "set → settings: {set:?}"
        );
    }

    #[test]
    fn dot_qualified_prefix_at_indent_zero_drills_down() {
        // 缺陷 ③：root 点号限定输入（`settings.ko`，'.' 断词后前端词为 ko）
        // → 截断后上下文为顶层，通用分支逐段下钻到 settings 子键全量。
        let doc = "product: kmp/lib\nsettings:\n  kotlin:\n    version: 1.9\n";
        let parent = key_path_at_indent(doc, doc.lines().count(), 0);
        assert!(parent.is_empty(), "{parent:?}");
        for prefix in ["settings.ko", "settings."] {
            let ls = labels(&module_yaml_completions_with_context(
                prefix,
                false,
                &parent,
                (0, 14, 1),
                Some(doc),
                &[],
                None,
                None,
            ));
            assert!(
                ls.contains(&"kotlin".to_string()),
                "{prefix} 下钻到 settings 子键: {ls:?}"
            );
        }
    }

    #[test]
    fn line_start_indent_zero_at_file_end_gives_unwritten_top_keys() {
        // 缺陷 ④（文件尾）：行首空 Ctrl+Space 缩进 0 → 顶层键表，且 D3-1
        // 已写键排除保持原行为（行首空场景传真实 written）。
        let doc = "product:\n  type: kmp/lib\napply:\n  - //t.yaml\ndependencies:\n  - $libs.a\ntest-dependencies:\n  - $libs.b\nsettings:\n  kotlin:\n    version: 1.9\n";
        let parent = key_path_at_indent(doc, doc.lines().count(), 0);
        assert!(parent.is_empty(), "{parent:?}");
        let ls = labels(&module_yaml_completions_with_context(
            "",
            true,
            &parent,
            (0, 14, 1),
            Some(doc),
            &[],
            None,
            None,
        ));
        assert!(
            ls.contains(&"repositories".to_string()),
            "未写顶层键在列: {ls:?}"
        );
        for written in [
            "product",
            "apply",
            "dependencies",
            "test-dependencies",
            "settings",
        ] {
            assert!(
                !ls.contains(&written.to_string()),
                "已写键 {written} 排除 (D3-1): {ls:?}"
            );
        }
    }

    #[test]
    fn blank_line_indent_two_inside_block_gives_parent_subkeys() {
        // 缺陷 ④（块中部空行）：空行处缩进 2（用户键入两个空格）→ 上下文
        // 截断为 [settings]，行首空触发给 settings 子键（已写键排除保持）。
        let doc = "settings:\n  compose:\n    enabled: true\n\n  kotlin:\n    version: 1.9\n";
        // line 3 为空行；光标缩进 2。
        let parent = key_path_at_indent(doc, 3, 2);
        assert_eq!(parent, vec!["settings"]);
        let ls = labels(&module_yaml_completions_with_context(
            "  ",
            true,
            &parent,
            (0, 14, 1),
            Some(doc),
            &[],
            None,
            None,
        ));
        assert!(ls.contains(&"jvm".to_string()), "settings 子键在列: {ls:?}");
        assert!(
            !ls.contains(&"compose".to_string()) && !ls.contains(&"kotlin".to_string()),
            "已写键排除 (D3-1): {ls:?}"
        );
    }

    #[test]
    fn key_path_walks_ancestor_indentation() {
        let text = "product:\n  type: kmp/lib\nsettings:\n  compose:\n    resources:\n      packageName: x\n";
        // Above the `packageName` line: settings -> compose -> resources.
        assert_eq!(
            key_path_at(text, 5),
            vec!["settings", "compose", "resources"]
        );
        // Above `compose:`: just settings.
        assert_eq!(key_path_at(text, 3), vec!["settings"]);
        // `dependencies@android:` is a valid key; list items are skipped.
        let deps = "dependencies:\n  - //app: exported\ndependencies@android:\n  - $libs.ktor\n";
        assert_eq!(key_path_at(deps, 3), vec!["dependencies@android"]);
    }

    #[test]
    fn nested_indent_gives_subkeys_by_path() {
        let items = module_yaml_completions(
            "    ",
            true,
            &["settings".to_string(), "compose".to_string()],
        );
        let ls = labels(&items);
        assert!(ls.contains(&"enabled".to_string()));
        assert!(ls.contains(&"resources".to_string()));
        let items = module_yaml_completions(
            "      ",
            true,
            &[
                "settings".to_string(),
                "compose".to_string(),
                "resources".to_string(),
            ],
        );
        let ls = labels(&items);
        assert!(ls.contains(&"packageName".to_string()));
        assert!(ls.contains(&"exposedAccessors".to_string()));
    }

    #[test]
    fn platforms_list_gives_platform_values() {
        let items = module_yaml_completions(
            "    - ",
            false,
            &["product".to_string(), "platforms".to_string()],
        );
        let ls = labels(&items);
        assert!(ls.contains(&"android".to_string()));
        assert!(ls.contains(&"ios".to_string()));
    }

    #[test]
    fn dependencies_variant_typing_suggests_platforms() {
        let items = module_yaml_completions("  dependencies@a", false, &[]);
        let ls = labels(&items);
        assert_eq!(ls, vec!["dependencies@android".to_string()]);
    }

    #[test]
    fn typed_prefix_under_settings_gives_full_context() {
        // 前端过滤契约：键名前缀输入时插件返回该位置完整候选表（宿主不做
        // 服务端过滤，前端 completion.ts 按当前词子序列过滤 pruneItems）。
        // 已写键不排除（与行首空场景相反）——用户输入前缀时可能正要补一个
        // 已存在的键，官方路径查找模型也不排除。
        let doc = "settings:\n  kotlin:\n    version: 1.9\n  compose:\n    enabled: true\n";
        let items = module_yaml_completions_with_context(
            "  kot",
            false,
            &["settings".to_string()],
            (0, 14, 1),
            Some(doc),
            &[],
            None,
            None,
        );
        let ls = labels(&items);
        assert!(
            ls.contains(&"kotlin".to_string()),
            "typed prefix must still offer already-written keys: {ls:?}"
        );
        assert!(ls.contains(&"jvm".to_string()), "{ls:?}");
        // 对照：行首空场景维持排除已写键（D3-1）。
        let items = module_yaml_completions_with_context(
            "  ",
            true,
            &["settings".to_string()],
            (0, 14, 1),
            Some(doc),
            &[],
            None,
            None,
        );
        let ls = labels(&items);
        assert!(
            !ls.contains(&"kotlin".to_string()),
            "at-line-start excludes written keys: {ls:?}"
        );
        assert!(ls.contains(&"jvm".to_string()), "{ls:?}");
    }

    #[test]
    fn typed_root_prefix_gives_top_keys() {
        // root 下输入部分键名：返回顶层全量交前端过滤（此前直接返回空，
        // 而官方插件在 root 也能补全）。
        let ls = labels(&module_yaml_completions("de", false, &[]));
        assert!(ls.contains(&"dependencies".to_string()), "{ls:?}");
        let ls = labels(&module_yaml_completions("prod", false, &[]));
        assert!(ls.contains(&"product".to_string()), "{ls:?}");
        let ls = labels(&module_yaml_completions("ue", false, &[]));
        assert!(ls.contains(&"settings".to_string()), "{ls:?}");
    }

    /// Insert skeletons mirror the official AmperPropertyInsertHandler family
    /// (bytecode evidence): object keys expand the child block (next line,
    /// indent + 2), list keys expand `key:` + `- ` list item, scalar keys
    /// stop after `key: ` (the official final line forms carry the trailing
    /// space — the handler skips `": "` when a colon is already present).
    #[test]
    fn insert_skeleton_top_keys_by_kind() {
        let find = |ls: &[CompletionItem], name: &str| {
            ls.iter()
                .find(|i| i.label == name)
                .unwrap_or_else(|| panic!("{name} missing"))
                .clone()
        };
        let items = module_yaml_completions("de", false, &[]);
        let deps = find(&items, "dependencies");
        assert!(deps.snippet, "key suggestions are snippets");
        assert_eq!(
            deps.insert_text, "dependencies:\n  - $0",
            "List key expands a list item"
        );
        let items = module_yaml_completions("prod", false, &[]);
        let product = find(&items, "product");
        assert_eq!(
            product.insert_text, "product:\n  $0",
            "Object key expands the child block"
        );
        // Scalar top-level key (Project tree `name` is hidden; `apply` is a
        // list too — use the typed-branch path for a scalar sample below).
    }

    #[test]
    fn insert_skeleton_scalar_and_indent() {
        // 嵌套上下文：`settings` 下 `kotlin` 是 Object（缩进 2 → 子骨架
        // 缩进 4）；scalar 子键带 `: ` 收尾。
        let items = module_yaml_completions_with_context(
            "  kot",
            false,
            &["settings".to_string()],
            (0, 14, 1),
            None,
            &[],
            None,
            None,
        );
        let kotlin = items
            .iter()
            .find(|i| i.label == "kotlin")
            .unwrap_or_else(|| {
                panic!(
                    "kotlin missing: {:?}",
                    items.iter().map(|i| &i.label).collect::<Vec<_>>()
                )
            });
        assert_eq!(
            kotlin.insert_text, "kotlin:\n    $0",
            "indent-2 caret line → child indent 4"
        );
        // scalar 子键：settings 下 `jvm`（Object → 骨架）之外找一个 Str 键。
        let scalar = items.iter().find(|i| i.insert_text.ends_with(": $0"));
        assert!(
            scalar.is_some(),
            "a scalar subkey keeps the `key: ` form: {:?}",
            items
                .iter()
                .map(|i| (&i.label, &i.insert_text))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn dot_qualified_prefix_drills_down() {
        // 点号限定前缀逐段下钻：完整段并入路径，最后一段（正在输入）交前端
        // 过滤。站点不再整段吞入导致 entries_at 落空。
        let items = module_yaml_completions("settings.ko", false, &[]);
        let ls = labels(&items);
        assert!(ls.contains(&"kotlin".to_string()), "{ls:?}");
        assert!(ls.contains(&"jvm".to_string()), "{ls:?}");
        let items = module_yaml_completions("settings.compose.re", false, &[]);
        let ls = labels(&items);
        assert!(ls.contains(&"resources".to_string()), "{ls:?}");
        // 尾点形态（`settings.`）= 该节点子键全量。
        let items = module_yaml_completions("settings.", false, &[]);
        let ls = labels(&items);
        assert!(
            ls.contains(&"kotlin".to_string()) && ls.contains(&"jvm".to_string()),
            "{ls:?}"
        );
    }

    #[test]
    fn garbage_prefix_still_gives_context_list() {
        // 契约：垃圾前缀也返回上下文全量（前端过滤后弹窗自然为空）；不可
        // 解析的限定段停在上层上下文，不炸不空。
        let ls = labels(&module_yaml_completions("zzz", false, &[]));
        assert!(
            !ls.is_empty(),
            "root garbage prefix falls back to the top-level table"
        );
        let items = module_yaml_completions("zzz", false, &["settings".to_string()]);
        let ls = labels(&items);
        assert!(
            ls.contains(&"jvm".to_string()),
            "nested garbage prefix gives the context subkeys: {ls:?}"
        );
    }

    #[test]
    fn colon_with_content_stays_empty() {
        // 冒号后已有内容是值位 / flow 形态：不建议键（保持历史行为）。
        let items = module_yaml_completions("settings: kot", false, &[]);
        assert!(items.is_empty());
        let items = module_yaml_completions(
            "  version: 1.",
            false,
            &["settings".to_string(), "kotlin".to_string()],
        );
        assert!(items.is_empty());
    }

    #[test]
    fn toml_library_keys_inline_and_section() {
        let toml = "[versions]\nktor = \"3.2.0\"\n\n[libraries]\nktor-client-mock = { module = \"io.ktor:ktor-client-mock\", version.ref = \"ktor\" }\nmy-lib = { module = \"y\" }\n\n[libraries.coil.compose]\nmodule = \"z\"\n";
        let keys = declared_toml_library_keys(toml);
        assert!(keys.contains(&"ktor-client-mock".to_string()));
        assert!(keys.contains(&"my-lib".to_string()));
        assert!(keys.contains(&"coil.compose".to_string()));
        // `[versions]` entries are not libraries.
        assert!(!keys.contains(&"ktor".to_string()));
        // Commented / non-name lines are ignored.
        assert_eq!(keys.len(), 3);
    }

    #[test]
    fn top_level_indent_gives_full_key_table() {
        // 0.14.1 默认口径：Stable 键全量给出（New 键按 Since 过滤，见
        // new_keys_filtered_on_0_14_and_shown_on_0_16）。hidden 键（D3-2）
        // 已由 all_top_keys 排除，期望集与实际列表天然一致。
        let items = module_yaml_completions("  ", true, &[]);
        let ls = labels(&items);
        for k in all_top_keys() {
            if !schema_data::top_keys(SchemaFile::Module)
                .into_iter()
                .chain(schema_data::top_keys(SchemaFile::Project))
                .any(|e| matches!(e.since, Since::New) && e.name == k)
            {
                assert!(ls.contains(&k.to_string()), "missing top key {k}");
            }
        }
        // Top-level modifier variants (dependencies/settings: test-<key>,
        // <key>@<platform>, test-<key>@<platform> for each known platform)
        // are appended on top of the base schema keys, followed by nested
        // dot-joined property lookups (official fillObjectProperties recursion).
        for expected in [
            "test-dependencies",
            "dependencies@android",
            "settings.jvm",
            "product.type",
            "settings.compose.resources",
        ] {
            assert!(
                ls.contains(&expected.to_string()),
                "missing top-level/nested completion {expected}: {ls:?}"
            );
        }
        let nested = items
            .iter()
            .find(|i| i.label == "product.type")
            .expect("nested product.type");
        assert!(
            nested
                .sort_text
                .as_deref()
                .is_some_and(|s| s.starts_with("~~")),
            "nested lookup must be sort-deprioritized: {:?}",
            nested.sort_text
        );
        assert!(
            nested.snippet && nested.insert_text.starts_with("product:\n    type: $0"),
            "snippet={} insert={:?}",
            nested.snippet,
            nested.insert_text
        );
    }

    #[test]
    fn maven_plugins_hidden_from_completion_but_legal() {
        // D3-2：mavenPlugins 官方 @HiddenFromCompletion——0.16 顶层补全也不
        // 建议（module/project 两层共用此顶层路径）；D2-1：schema 键表仍
        // 收录（诊断侧不得报 unknown-key）。hidden 标记由生成器产出
        // （project 层源自注解，module 层经 HIDDEN_OVERRIDES）。
        use crate::schema_data::SchemaFile;
        let top16 = module_yaml_completions_with_cli("  ", true, &[], (0, 16, 0));
        assert!(
            !top16.iter().any(|i| i.label == "mavenPlugins"),
            "HiddenFromCompletion keys must never be suggested: {:?}",
            labels(&top16)
        );
        let pm = crate::schema_data::top_keys(SchemaFile::Project)
            .into_iter()
            .find(|e| e.name == "mavenPlugins")
            .expect("D2-1: project.yaml mavenPlugins is a legal key for diagnostics");
        assert!(pm.hidden, "project mavenPlugins carries hidden flag");
        let mm = crate::schema_data::top_keys(SchemaFile::Module)
            .into_iter()
            .find(|e| e.name == "mavenPlugins")
            .expect("module.yaml mavenPlugins stays in the schema table");
        assert!(mm.hidden, "module mavenPlugins carries hidden flag (D3-2)");
    }

    #[test]
    fn under_deps_gives_catalog_refs() {
        let items = module_yaml_completions("  - ", false, &["dependencies".to_string()]);
        let ls = labels(&items);
        assert!(ls.contains(&"$catalog.".to_string()));
        assert!(ls.contains(&"$libs.".to_string()));
    }

    #[test]
    fn under_deps_offers_compose_builtins() {
        // compose 未启用 → 不提供 $compose.*（门控求值）。
        let items = module_yaml_completions("  - $compo", false, &["dependencies".to_string()]);
        let ls = labels(&items);
        assert!(!ls.iter().any(|l| l.starts_with("$compose.")));
    }

    fn alias_labels(doc: &str) -> Vec<String> {
        module_yaml_completions_with_context(
            "  - ",
            false,
            &["dependencies".to_string()],
            (0, 14, 1),
            Some(doc),
            &[],
            None,
            None,
        )
        .into_iter()
        .map(|i| i.label)
        .collect()
    }

    #[test]
    fn builtin_aliases_gated_by_compose() {
        let on = alias_labels("settings:\n  compose: enabled\n");
        assert!(on.contains(&"$compose.preview".to_string()));
        assert!(on.contains(&"$compose.uiTooling".to_string()));
        // catalog.kt 全量：测试夹具 yaml 里没有的条目也在列。
        assert!(on.contains(&"$compose.uiTest".to_string()));
        assert!(on.contains(&"$compose.uiBackHandler".to_string()));
        assert!(on.contains(&"$compose.desktop.common".to_string()));
        assert!(on.contains(&"$compose.desktop.currentOs".to_string()));
        assert!(on.contains(&"$compose.hotReload.runtimeApi".to_string()));
        let off = alias_labels("settings:\n  compose:\n    enabled: false\n");
        assert!(!off.iter().any(|l| l.starts_with("$compose.")));
        // 块式缺省（无 enabled 行）→ 未启用。
        let default_off = alias_labels("settings:\n  compose:\n    experimental: true\n");
        assert!(!default_off.iter().any(|l| l.starts_with("$compose.")));
    }

    #[test]
    fn diag_real_dsm_mobile() {
        let root = "C:/Users/chenjin/Desktop/workspaces/dsm_mobile";
        let doc = format!("{root}/shared/module.yaml");
        let read = |p: &str| std::fs::read_to_string(p).ok();
        // 依赖本机 dsm_mobile 夹具仓库；CI runner 无该目录时跳过。
        let Some(text) = read(&doc) else {
            return;
        };
        let items = builtin_alias_items_chain(&text, root, &doc, &read);
        let ls: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
        assert!(!ls.is_empty(), "EMPTY alias list");
        assert!(
            ls.iter().any(|l| l.starts_with("$compose.")),
            "no compose aliases: {ls:?}"
        );
    }

    #[test]
    fn builtin_aliases_resolve_via_apply_chain() {
        // dsm_mobile shared/module.yaml 实测形态：本体 `compose:` 块只有
        // resources 子键（无 enabled），模板里 enabled: true —— CLI 深合并
        // 语义下 compose 启用，$compose.* 必须提供。
        let module = "apply:\n  - //templates/compose.module-template.yaml\ndependencies:\n  - $compose.runtime\nsettings:\n  compose:\n    resources:\n      packageName: x\n";
        let files = std::collections::HashMap::from([(
            "/proj/templates/compose.module-template.yaml".to_string(),
            "settings:\n  compose:\n    enabled: true\n    version: \"1.12.2\"\n".to_string(),
        )]);
        let read = |p: &str| files.get(p).cloned();
        let items = builtin_alias_items_chain(module, "/proj", "/proj/shared/module.yaml", &read);
        let ls = items.iter().map(|i| i.label.clone()).collect::<Vec<_>>();
        assert!(ls.contains(&"$compose.runtime".to_string()));
    }

    #[test]
    fn builtin_aliases_unconditional_kotlin_always_offered() {
        for doc in ["", "settings:\n  ktor: enabled\n"] {
            let ls = alias_labels(doc);
            for a in [
                "$kotlin.test",
                "$kotlin.test.junit",
                "$kotlin.test.junit5",
                "$kotlin.reflect",
            ] {
                assert!(
                    ls.contains(&a.to_string()),
                    "unconditional {a} missing: {ls:?}"
                );
            }
        }
    }

    #[test]
    fn builtin_aliases_gated_by_ktor_and_nested_kotlin_features() {
        let on = alias_labels("settings:\n  ktor: enabled\n");
        assert!(on.contains(&"$ktor.client".to_string()));
        assert!(on.contains(&"$ktor.server.netty".to_string()));
        let off = alias_labels("");
        assert!(!off.iter().any(|l| l.starts_with("$ktor.")));

        let df = alias_labels("settings:\n  kotlin:\n    dataframe: enabled\n");
        assert!(df.contains(&"$kotlin.dataframe.json".to_string()));
        assert!(!df.contains(&"$kotlin.serialization.json".to_string()));
        let ser = alias_labels("settings:\n  kotlin:\n    serialization:\n      enabled: true\n");
        assert!(ser.contains(&"$kotlin.serialization.protobuf".to_string()));
        let rpc = alias_labels("settings:\n  kotlin:\n    rpc: enabled\n");
        assert!(rpc.contains(&"$kotlin.rpc.krpc.serialization.json".to_string()));
        let spring = alias_labels("settings:\n  springBoot: enabled\n");
        assert!(spring.contains(&"$spring.boot.starter.web".to_string()));
        let spring_off = alias_labels("");
        assert!(!spring_off.iter().any(|l| l.starts_with("$spring.")));
    }

    #[test]
    fn material_icons_gated_by_compose_version() {
        let old = alias_labels("settings:\n  compose:\n    enabled: true\n    version: 1.7.3\n");
        assert!(old.contains(&"$compose.materialIconsCore".to_string()));
        assert!(old.contains(&"$compose.materialIconsExtended".to_string()));
        let new = alias_labels("settings:\n  compose:\n    enabled: true\n    version: 1.8.0\n");
        assert!(!new.iter().any(|l| l.starts_with("$compose.materialIcons")));
        assert!(new.contains(&"$compose.ui".to_string()));
        // beta 里程碑 < 正式版（ComparableVersion 语义）。
        let beta =
            alias_labels("settings:\n  compose:\n    enabled: true\n    version: 1.8.0-beta01\n");
        assert!(beta.contains(&"$compose.materialIconsCore".to_string()));
        // 版本解析不到 → 排除两条。
        let nov = alias_labels("settings:\n  compose: enabled\n");
        assert!(!nov.iter().any(|l| l.starts_with("$compose.materialIcons")));
    }

    #[test]
    fn parse_failure_degrades_to_unconditional_only() {
        // 取值无法判定 → 保守降级：只给 4 个无条件 kotlin.*。
        let ls = alias_labels("settings:\n  compose: banana\n  ktor: whatever\n");
        assert!(ls.contains(&"$kotlin.reflect".to_string()));
        assert!(!ls.iter().any(|l| l.starts_with("$compose.")));
        assert!(!ls.iter().any(|l| l.starts_with("$ktor.")));
    }

    #[test]
    fn typed_catalog_prefix_filters_fixture_keys() {
        let keys = vec!["ktor".to_string(), "mylib".to_string()];
        let items = catalog_completions(&keys, "  - $catalog.k");
        assert_eq!(labels(&items), vec!["$catalog.ktor".to_string()]);
        let items = catalog_completions(&keys, "  - $libs.my");
        assert_eq!(labels(&items), vec!["$libs.mylib".to_string()]);
        // No match -> empty; empty catalog -> silently empty.
        assert!(catalog_completions(&keys, "  - $catalog.zzz").is_empty());
        assert!(catalog_completions(&[], "  - $catalog.k").is_empty());
    }

    #[test]
    fn product_type_values() {
        let items = module_yaml_completions("  type: ", false, &[]);
        // schema 为事实源：13 个 product 类型（含旧硬编码 3 个）。
        let ls = labels(&items);
        assert_eq!(ls.len(), 13, "schema product types: {ls:?}");
        for v in PRODUCT_TYPES {
            assert!(ls.contains(&v.to_string()), "missing {v}");
        }
        assert!(ls.contains(&"android/app".to_string()));
    }

    #[test]
    fn deprecated_enum_values_hinted_and_last() {
        // D2-3：product.type 的 lib 官方 deprecated（→kmp/lib）：保留在列
        // 表里（合法值），但 detail 给弃用提示且排到最后。
        let items = module_yaml_completions("  type: ", false, &["product".to_string()]);
        let lib = items
            .iter()
            .find(|i| i.label == "lib")
            .expect("lib stays suggested");
        assert_eq!(lib.detail.as_deref(), Some("deprecated: use `kmp/lib`"));
        assert_eq!(
            items.last().map(|i| i.label.as_str()),
            Some("lib"),
            "deprecated value sorts last"
        );
        // D2-2：layout 的 amper 官方已废弃：保留 + 提示 + 最后。
        let items = module_yaml_completions("  layout: ", false, &[]);
        let amper = items
            .iter()
            .find(|i| i.label == "amper")
            .expect("amper stays suggested");
        assert_eq!(
            amper.detail.as_deref(),
            Some("deprecated: use `default` or `maven-like`")
        );
        assert_eq!(items.last().map(|i| i.label.as_str()), Some("amper"));
    }

    // ---- Task 5: 深度补全下钻（schema_data 查询） ----

    #[test]
    fn nested_under_deps_gives_schema_subkeys() {
        // `dependencies:` 下换行：schema 子键（version、languageFeatures…），
        // 不再只有硬编码的少数键。
        let items = module_yaml_completions("  ", true, &["dependencies".to_string()]);
        let ls = labels(&items);
        assert!(ls.contains(&"version".to_string()), "deps subkeys: {ls:?}");
        assert!(ls.contains(&"scope".to_string()), "deps subkeys: {ls:?}");
        assert!(ls.contains(&"groupId".to_string()), "deps subkeys: {ls:?}");
        assert!(
            ls.len() > 2,
            "schema subkeys must exceed the old hardcoded list: {ls:?}"
        );
        // brief 原例的 languageFeatures 实际在 settings.kotlin 下（schema 口径）；
        // 它官方 @DeprecatedSchema(isError=true) → hidden，不建议（与 D3-2
        // 同口径）：断言稳定键在列、languageFeatures 不在列。
        let kotlin = module_yaml_completions(
            "    ",
            true,
            &["settings".to_string(), "kotlin".to_string()],
        );
        let ks = labels(&kotlin);
        assert!(
            ks.contains(&"progressiveMode".to_string()),
            "kotlin settings subkeys: {ks:?}"
        );
        assert!(
            !ks.contains(&"languageFeatures".to_string()),
            "deprecated languageFeatures must not be suggested: {ks:?}"
        );
    }

    #[test]
    fn enum_position_gives_schema_values() {
        // `type: ` 枚举位置：schema 的 13 个 product 类型（超出旧硬编码 3 个）。
        let items = module_yaml_completions("  type: ", false, &["product".to_string()]);
        let ls = labels(&items);
        assert!(ls.contains(&"jvm/app".to_string()));
        assert!(
            ls.contains(&"android/app".to_string()),
            "schema enum values: {ls:?}"
        );
        assert!(
            ls.len() > 3,
            "schema product types exceed the old 3: {ls:?}"
        );
    }

    #[test]
    fn bool_position_gives_true_false() {
        // 布尔键值位置给 true/false（schema Kind::Bool：settings.compose.enabled，
        // brief 原例；settings.kotlin.debug 同理）。
        let items = module_yaml_completions(
            "  debug: ",
            false,
            &["settings".to_string(), "kotlin".to_string()],
        );
        assert_eq!(
            labels(&items),
            vec!["true".to_string(), "false".to_string()]
        );
        let items = module_yaml_completions(
            "  enabled: ",
            false,
            &["settings".to_string(), "compose".to_string()],
        );
        assert_eq!(
            labels(&items),
            vec!["true".to_string(), "false".to_string()]
        );
        // 非布尔/非枚举键的值位置为空（普通字符串键不猜值）。
        let items = module_yaml_completions(
            "  version: ",
            false,
            &["settings".to_string(), "kotlin".to_string()],
        );
        assert!(items.is_empty());
    }

    #[test]
    fn new_keys_filtered_on_0_14_and_shown_on_0_16() {
        // CLI=0.14.1：0.15+ 新键不进补全列表（deps 下 swiftPackage 等）。
        let stable =
            module_yaml_completions_with_cli("  ", true, &["dependencies".to_string()], (0, 14, 1));
        let ls = labels(&stable);
        assert!(
            !ls.contains(&"swiftPackage".to_string()),
            "0.14.1 must hide New keys: {ls:?}"
        );
        assert!(
            !ls.contains(&"localSwiftPackage".to_string()),
            "0.14.1 must hide New keys: {ls:?}"
        );
        // CLI=0.16.0：新键追加到列表尾部且 detail 带 "0.15+" 标记。
        let fresh =
            module_yaml_completions_with_cli("  ", true, &["dependencies".to_string()], (0, 16, 0));
        let ls = labels(&fresh);
        let stable_pos = ls
            .iter()
            .position(|k| k == "version")
            .expect("stable key present");
        let new_pos = ls
            .iter()
            .position(|k| k == "swiftPackage")
            .expect("0.16 shows New keys");
        assert!(
            new_pos > stable_pos,
            "New keys append after stable ones: {ls:?}"
        );
        assert!(
            fresh
                .iter()
                .any(|i| i.label == "swiftPackage" && i.detail.as_deref() == Some("0.15+")),
            "New keys carry the 0.15+ marker"
        );
        // 顶层：mavenPlugins（Since::New 且 hidden，D3-2）永不出现；
        // all_top_keys 派生自 schema_data（过滤 hidden 与 New 键口径见各处）。
        let new_top: Vec<&str> = schema_data::top_keys(SchemaFile::Module)
            .into_iter()
            .filter(|e| matches!(e.since, Since::New) && !e.hidden)
            .map(|e| e.name)
            .collect();
        // all_top_keys 派生自 schema_data，含全部 New 键（Module+Project）；
        // 补全基础表恒剔除 New，0.16 另行追加 Module New 带标记版本。
        let new_in_all = all_top_keys()
            .into_iter()
            .filter(|k| {
                schema_data::top_keys(SchemaFile::Module)
                    .into_iter()
                    .chain(schema_data::top_keys(SchemaFile::Project))
                    .any(|e| matches!(e.since, Since::New) && e.name == *k)
            })
            .count();
        let top = module_yaml_completions_with_cli("  ", true, &[], (0, 14, 1));
        assert!(
            !top.iter().any(|i| i.label == "mavenPlugins"),
            "0.14.1 top list must hide New keys"
        );
        let _ = new_in_all;
        let top16 = module_yaml_completions_with_cli("  ", true, &[], (0, 16, 0));
        // 每个 schema Since::New 顶层键（mavenPlugins、pluginInfo）都以
        // "0.15+" 标记追加，Stable 集不变。
        assert!(!new_top.is_empty(), "schema must define New top keys");
        for name in &new_top {
            assert!(
                top16
                    .iter()
                    .any(|i| i.label == *name && i.detail.as_deref() == Some("0.15+")),
                "0.16 top list must append {name} with marker"
            );
        }
        assert!(
            !labels(&top).iter().any(|l| l.contains("swiftPackage")),
            "0.14.1 hides New nested keys"
        );
    }

    #[test]
    fn definition_finds_catalog_line() {
        let dir = std::env::temp_dir().join(format!("ktc-def-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("app")).unwrap();
        let catalog = "defaults:\n  jvm:\n    ktor: x\ncatalog:\n  ktor: io.ktor:ktor-server-core-jvm:3.2.0\n  mylib: y\n";
        std::fs::write(dir.join("catalog.yaml"), catalog).unwrap();
        let doc_path = dir
            .join("app/module.yaml")
            .to_string_lossy()
            .replace('\\', "/");
        let text = "dependencies:\n  - $catalog.ktor\n";
        // Cursor on the key: line 1, somewhere inside `$catalog.ktor`.
        let at = Position::new(1, 10);
        let read = |p: &str| std::fs::read_to_string(p).ok();
        let loc = catalog_definition(&doc_path, text, at, &read).expect("definition found");
        assert!(loc.path.replace('\\', "/").ends_with("/catalog.yaml"));
        assert_eq!(loc.range.start.line, 4);
        assert_eq!(loc.range.start.character, 2);
        assert_eq!(loc.range.end.character, 6);
        // Cursor not on a reference -> None.
        assert!(
            catalog_definition(&doc_path, "product: jvm/app\n", Position::new(0, 3), &read)
                .is_none()
        );
        // Key absent from catalog -> None.
        let text2 = "dependencies:\n  - $catalog.nope\n";
        assert!(catalog_definition(&doc_path, text2, Position::new(1, 10), &read).is_none());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn definition_without_catalog_file_is_none() {
        let read = |_p: &str| -> Option<String> { None };
        let text = "dependencies:\n  - $catalog.ktor\n";
        assert!(
            catalog_definition(
                "/nowhere/app/module.yaml",
                text,
                Position::new(1, 10),
                &read
            )
            .is_none()
        );
    }

    #[test]
    fn definition_toml_folds_gradle_alias_segments() {
        // Official Gradle-catalog semantics (simple-gradle-version-catalog.* in
        // the reference sources): `androidx-activity-compose` in the TOML is
        // referenced as `$libs.androidx.activity.compose`.
        let read = |p: &str| -> Option<String> {
            match p.replace('\\', "/").as_str() {
                "/proj/libs.versions.toml" => Some(
                    "[versions]\nandroidx-lifecycle = \"2.11.0\"\n\n[libraries]\nandroidx-activity-compose = { module = \"androidx.activity:activity-compose\", version.ref = \"androidx-lifecycle\" }\n".to_string(),
                ),
                _ => None,
            }
        };
        let doc_path = "/proj/androidApp/module.yaml";
        let text = "dependencies:\n  - $libs.androidx.activity.compose\n";
        let at = Position::new(1, 10);
        let loc = catalog_definition(doc_path, text, at, &read).expect("folded definition found");
        assert!(loc.path.replace('\\', "/").ends_with("/libs.versions.toml"));
        assert_eq!(loc.range.start.line, 4);
        assert_eq!(loc.range.start.character, 0);
        assert_eq!(
            loc.range.end.character,
            "androidx-activity-compose".encode_utf16().count() as u32
        );
        // Section-header form folds too.
        let read2 = |p: &str| -> Option<String> {
            match p.replace('\\', "/").as_str() {
                "/proj/libs.versions.toml" => Some(
                    "[libraries.androidx-activity-compose]\nmodule = \"androidx.activity:activity-compose\"\n".to_string(),
                ),
                _ => None,
            }
        };
        let loc2 =
            catalog_definition(doc_path, text, at, &read2).expect("section definition found");
        assert_eq!(loc2.range.start.line, 0);
        // Underscore alias folds to the dotted reference.
        let read3 = |p: &str| -> Option<String> {
            match p.replace('\\', "/").as_str() {
                "/proj/libs.versions.toml" => {
                    Some("[libraries]\nmy_lib_with_underscores = \"g:a:1\"\n".to_string())
                }
                _ => None,
            }
        };
        let text3 = "dependencies:\n  - $libs.my.lib.with.underscores\n";
        let loc3 = catalog_definition(doc_path, text3, Position::new(1, 8), &read3)
            .expect("underscore definition found");
        assert_eq!(loc3.range.start.line, 1);
    }

    #[test]
    fn definition_toml_fold_does_not_match_different_segments() {
        // `mylib` ([mylib]) and `my-lib` ([my, lib]) are distinct accessors.
        let read = |p: &str| -> Option<String> {
            match p.replace('\\', "/").as_str() {
                "/proj/libs.versions.toml" => Some("[libraries]\nmylib = \"g:a:1\"\n".to_string()),
                _ => None,
            }
        };
        let doc_path = "/proj/app/module.yaml";
        let text = "dependencies:\n  - $libs.my.lib\n";
        assert!(catalog_definition(doc_path, text, Position::new(1, 8), &read).is_none());
    }

    #[test]
    fn definition_yaml_catalog_folds_alias() {
        let read = |p: &str| -> Option<String> {
            match p.replace('\\', "/").as_str() {
                "/proj/catalog.yaml" => Some(
                    "catalog:\n  androidx-activity-compose: androidx.activity:activity-compose:1.13.0\n".to_string(),
                ),
                _ => None,
            }
        };
        let doc_path = "/proj/app/module.yaml";
        let text = "dependencies:\n  - $catalog.androidx.activity.compose\n";
        let loc = catalog_definition(doc_path, text, Position::new(1, 8), &read)
            .expect("folded yaml definition found");
        assert!(loc.path.replace('\\', "/").ends_with("/catalog.yaml"));
        assert_eq!(loc.range.start.line, 1);
    }

    #[test]
    fn path_reference_definition_resolves_template_and_module() {
        let read = |p: &str| -> Option<String> {
            match p.replace('\\', "/").as_str() {
                "/proj/project.yaml" => Some("modules:\n  - //app\n".to_string()),
                "/proj/templates/compose.module-template.yaml" => {
                    Some("product: jvm/app\n".to_string())
                }
                "/proj/shared/module.yaml" => Some("product: kmp/lib\n".to_string()),
                _ => None,
            }
        };
        // apply 模板行：光标在 //templates/compose.module-template.yaml 内。
        let text = "apply:\n  - //templates/compose.module-template.yaml\n";
        let loc = path_reference_definition("/proj", text, Position::new(1, 10), &read)
            .expect("template found");
        assert_eq!(
            loc.path.replace('\\', "/"),
            "/proj/templates/compose.module-template.yaml"
        );
        // 模块目录：//shared → shared/module.yaml。
        let text2 = "dependencies:\n  - //shared\n";
        let loc2 = path_reference_definition("/proj", text2, Position::new(1, 6), &read)
            .expect("module dir found");
        assert_eq!(loc2.path.replace('\\', "/"), "/proj/shared/module.yaml");
        // 目标不存在 → None。
        let text3 = "dependencies:\n  - //nowhere\n";
        assert!(path_reference_definition("/proj", text3, Position::new(1, 6), &read).is_none());
    }

    #[test]
    fn path_reference_definition_skips_url_scheme() {
        // repositories 的 URL 行（https://…）不是路径引用。
        let read = |_p: &str| -> Option<String> { None };
        let text = "repositories:\n  - id: mavenCentral\n    url: https://maven.aliyun.com/repository/public\n";
        assert!(path_reference_definition("/proj", text, Position::new(2, 15), &read).is_none());
    }

    #[test]
    fn path_value_draft_matches_value_positions() {
        // 值位输入态：trailing `//` token。
        assert_eq!(path_value_draft("- //te").as_deref(), Some("//te"));
        assert_eq!(path_value_draft("apply: //").as_deref(), Some("//"));
        assert_eq!(path_value_draft("//").as_deref(), Some("//"));
        // URL guard：`https://` 的 // 不触发。
        assert_eq!(path_value_draft("url: https://"), None);
        // 键位中间（非空白前置）：不触发。
        assert_eq!(path_value_draft("a//b"), None);
        // token 内含空白（非进行中输入）：不触发。
        assert_eq!(path_value_draft("- //te st"), None);
    }

    #[test]
    fn path_value_completions_by_section() {
        // The stub honors the glob like the real `Project::find_files` would.
        let find = |glob: &str, _limit: u32| -> Vec<String> {
            let mut out: Vec<String> = Vec::new();
            for p in [
                "/proj/common.module-template.yaml",
                "/proj/templates/shared.module-template.yaml",
                "/proj/androidApp/module.yaml",
                "/proj/shared/module.yaml",
                "/proj/module.yaml",
            ] {
                let hit: bool = if glob.ends_with(".module-template.yaml") {
                    p.ends_with(".module-template.yaml")
                } else if glob.ends_with("module.yaml") {
                    p.ends_with("/module.yaml")
                } else {
                    true
                };
                if hit {
                    out.push(p.to_string());
                }
            }
            out
        };
        // apply 站点：只列模板文件，被编辑文档自身排除。
        let items = path_value_completions(
            &["apply".to_string()],
            "//",
            "/proj",
            "/proj/templates/shared.module-template.yaml",
            "",
            &find,
        );
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, ["//common.module-template.yaml"]);
        // 依赖站点：只列模块目录（module.yaml 所在目录），项目根本身无 `//` 引用。
        let dep = DEP_LIST_KEYS[0].to_string();
        let items2 =
            path_value_completions(&[dep], "//", "/proj", "/proj/app/module.yaml", "", &find);
        let labels2: Vec<&str> = items2.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels2, ["//androidApp", "//shared"]);
        // 其他站点：不触发。
        assert!(
            path_value_completions(
                &["product".to_string()],
                "//",
                "/proj",
                "/proj/x",
                "",
                &find
            )
            .is_empty()
        );
        // typed 前缀（`//templates`）收窄到对应候选。
        let items3 = path_value_completions(
            &["apply".to_string()],
            "//templates",
            "/proj",
            "/proj/x",
            "",
            &find,
        );
        assert_eq!(items3.len(), 1);
        assert_eq!(items3[0].label, "//templates/shared.module-template.yaml");
        // project.yaml modules list: module directories not already listed,
        // root module excluded (official AmperModuleDirectoryCompletionProvider).
        let items4 = path_value_completions(
            &["modules".to_string()],
            "//",
            "/proj",
            "/proj/project.yaml",
            "modules:\n  - //androidApp\n",
            &find,
        );
        let labels4: Vec<&str> = items4.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels4, ["//shared"]);
    }

    #[test]
    fn definition_in_libs_versions_toml_inline_and_section() {
        let dir = std::env::temp_dir().join(format!("ktc-def-toml-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("app")).unwrap();
        let toml = "[versions]\nktor = \"3.2.0\"\n\n[libraries.ktor]\nmodule = \"io.ktor:ktor-server-core-jvm\"\n\n[libraries.mylib]\nmodule = \"y\"\n";
        std::fs::write(dir.join("libs.versions.toml"), toml).unwrap();
        let doc_path = dir
            .join("app/module.yaml")
            .to_string_lossy()
            .replace('\\', "/");
        let read = |p: &str| std::fs::read_to_string(p).ok();
        // Inline form: `$libs.ktor` resolves to the `[versions]` entry.
        let text = "dependencies:\n  - $libs.ktor\n";
        let loc = catalog_definition(&doc_path, text, Position::new(1, 12), &read)
            .expect("inline definition found");
        assert!(loc.path.replace('\\', "/").ends_with("/libs.versions.toml"));
        assert_eq!(loc.range.start.line, 1);
        assert_eq!(loc.range.start.character, 0, "toml entries are unindented");
        assert_eq!(loc.range.end.character, 4, "span covers `ktor`");
        // Section form: `$libs.mylib` resolves to the `[libraries.mylib]` header.
        let text2 = "dependencies:\n  - $libs.mylib\n";
        let loc = catalog_definition(&doc_path, text2, Position::new(1, 14), &read)
            .expect("section definition found");
        assert_eq!(loc.range.start.line, 6);
        assert_eq!(loc.range.start.character, 0);
        assert_eq!(
            loc.range.end.character, 17,
            "span covers `[libraries.mylib]`"
        );
        // Key absent from the catalog -> None.
        let text3 = "dependencies:\n  - $libs.nope\n";
        assert!(catalog_definition(&doc_path, text3, Position::new(1, 12), &read).is_none());
        std::fs::remove_dir_all(&dir).ok();
    }

    // ---- P10-B：过滤链 / 变体解析 / 文档 detail ----

    #[test]
    fn schema_path_normalizes_variant_suffixes() {
        // D3-3：@<platform> 后缀剥离 + test- / test_ 前缀解析到基键。
        let deps = crate::schema_keys::all_top_keys()
            .into_iter()
            .find(|k| {
                crate::schema_data::entries_at(&[k])
                    .iter()
                    .any(|e| e.name == "version")
            })
            .expect("dependency key present in schema");
        let variant = format!("{deps}@android");
        assert_eq!(
            normalize_schema_path(&[variant]),
            vec![deps],
            "@platform suffix stripped"
        );
        assert_eq!(normalize_schema_path(&[format!("test-{deps}")]), vec![deps]);
        assert_eq!(normalize_schema_path(&[format!("test_{deps}")]), vec![deps]);
        assert_eq!(
            normalize_schema_path(&["product".to_string(), "type@android".to_string()]),
            vec!["product".to_string(), "type".to_string()]
        );
    }

    #[test]
    fn variant_paths_resolve_schema_subkeys() {
        // D3-3：dependencies@<platform> 与 test- 前缀路径下钻到同一 schema 子键集。
        let deps = "dependencies".to_string();
        let base = module_yaml_completions("  ", true, std::slice::from_ref(&deps));
        let via_variant = module_yaml_completions("  ", true, &[format!("{deps}@android")]);
        let via_test = module_yaml_completions("  ", true, &[format!("test_{deps}")]);
        assert!(!base.is_empty(), "base subkeys exist");
        assert_eq!(
            labels(&base),
            labels(&via_variant),
            "variant path resolves to base subkeys"
        );
        assert_eq!(
            labels(&base),
            labels(&via_test),
            "test- prefixed path resolves to base subkeys"
        );
    }

    #[test]
    fn platform_bound_settings_keys_filtered_by_module_platforms() {
        // D3-1：settings 二级键按模块 platforms 过滤——android 键需 android
        // 平台、native 需 ios；platforms 未知（空）不过滤。
        let path = ["settings".to_string()];
        let all = module_yaml_completions_with_context(
            "    ",
            true,
            &path,
            (0, 14, 1),
            None,
            &[],
            None,
            None,
        );
        let jvm_only = module_yaml_completions_with_context(
            "    ",
            true,
            &path,
            (0, 14, 1),
            None,
            &["jvm".to_string()],
            None,
            None,
        );
        let jvm_android = module_yaml_completions_with_context(
            "    ",
            true,
            &path,
            (0, 14, 1),
            None,
            &["jvm".to_string(), "android".to_string()],
            None,
            None,
        );
        assert!(
            labels(&all).contains(&"android".to_string()),
            "unknown platforms keep all keys"
        );
        assert!(
            !labels(&jvm_only).contains(&"android".to_string()),
            "android key needs the android platform"
        );
        assert!(
            !labels(&jvm_only).contains(&"native".to_string()),
            "native needs ios"
        );
        assert!(labels(&jvm_only).contains(&"jvm".to_string()));
        assert!(labels(&jvm_android).contains(&"android".to_string()));
    }

    #[test]
    fn product_type_gates_plugininfo_and_specific_keys() {
        // @ProductTypeSpecific（官方 specificToProducts，2026-12-17 门控）：
        // pluginInfo 仅 jvm/amper-plugin 模块建议；mainClass 仅 jvm/app；
        // native 仅桌面三类型；未知类型（None）不过滤（与平台过滤同原则）。
        const PLUGININFO_KEY: &str = "pluginInfo";
        const MAIN_CLASS_KEY: &str = "mainClass";
        const NATIVE_KEY: &str = "native";
        const NEW_CLI: (u32, u32, u32) = (0, 16, 0);
        // 顶层（at_line_start，CLI 0.16）：kmp/lib 不含 pluginInfo。
        let kmp = labels(&module_yaml_completions_with_context(
            "",
            true,
            &[],
            NEW_CLI,
            None,
            &[],
            Some("kmp/lib"),
            None,
        ));
        assert!(
            !kmp.contains(&PLUGININFO_KEY.to_string()),
            "kmp/lib must not suggest pluginInfo: {kmp:?}"
        );
        // jvm/amper-plugin 模块建议 pluginInfo。
        let plugin = labels(&module_yaml_completions_with_context(
            "",
            true,
            &[],
            NEW_CLI,
            None,
            &[],
            Some("jvm/amper-plugin"),
            None,
        ));
        assert!(
            plugin.contains(&PLUGININFO_KEY.to_string()),
            "amper-plugin module must suggest pluginInfo: {plugin:?}"
        );
        // 未知类型（None）不过滤：pluginInfo 仍在列。
        let unknown = labels(&module_yaml_completions_with_context(
            "",
            true,
            &[],
            NEW_CLI,
            None,
            &[],
            None,
            None,
        ));
        assert!(
            unknown.contains(&PLUGININFO_KEY.to_string()),
            "unknown product type keeps all keys: {unknown:?}"
        );
        // settings.jvm 子键：jvm/app 出 mainClass，kmp/lib 不出。
        let jvm_path = ["settings".to_string(), "jvm".to_string()];
        let app = labels(&module_yaml_completions_with_context(
            "  ",
            true,
            &jvm_path,
            NEW_CLI,
            None,
            &[],
            Some("jvm/app"),
            None,
        ));
        assert!(
            app.contains(&MAIN_CLASS_KEY.to_string()),
            "jvm/app must suggest mainClass: {app:?}"
        );
        let kmp_jvm = labels(&module_yaml_completions_with_context(
            "  ",
            true,
            &jvm_path,
            NEW_CLI,
            None,
            &[],
            Some("kmp/lib"),
            None,
        ));
        assert!(
            !kmp_jvm.contains(&MAIN_CLASS_KEY.to_string()),
            "kmp/lib must not suggest mainClass: {kmp_jvm:?}"
        );
        // settings.native：macos/app 出，kmp/lib 不出（platforms 空不过滤平台，
        // 隔离 ptypes 语义；与 D3-1 平台过滤的并存由既有测试覆盖）。
        let settings_path = ["settings".to_string()];
        let macos = labels(&module_yaml_completions_with_context(
            "  ",
            true,
            &settings_path,
            NEW_CLI,
            None,
            &[],
            Some("macos/app"),
            None,
        ));
        assert!(
            macos.contains(&NATIVE_KEY.to_string()),
            "macos/app must suggest native: {macos:?}"
        );
        let kmp_settings = labels(&module_yaml_completions_with_context(
            "  ",
            true,
            &settings_path,
            NEW_CLI,
            None,
            &[],
            Some("kmp/lib"),
            None,
        ));
        assert!(
            !kmp_settings.contains(&NATIVE_KEY.to_string()),
            "kmp/lib must not suggest native: {kmp_settings:?}"
        );
        // typed 通用分支同样被门控（键集语义，官方模型层剪枝）。
        let typed_kmp = labels(&module_yaml_completions_with_context(
            "  nat",
            false,
            &settings_path,
            NEW_CLI,
            None,
            &[],
            Some("kmp/lib"),
            None,
        ));
        assert!(
            !typed_kmp.contains(&NATIVE_KEY.to_string()),
            "typed branch is gated too: {typed_kmp:?}"
        );
        let typed_macos = labels(&module_yaml_completions_with_context(
            "  nat",
            false,
            &settings_path,
            NEW_CLI,
            None,
            &[],
            Some("macos/app"),
            None,
        ));
        assert!(
            typed_macos.contains(&NATIVE_KEY.to_string()),
            "typed branch offers gated key on matching type: {typed_macos:?}"
        );
    }

    #[test]
    fn written_keys_excluded_from_suggestions() {
        // D3-1：排除已写键（doc_text 取光标之前的行）。
        let doc = "product:\n  type: jvm/app\ndependencies:\n  - $libs.ktor\n";
        let items = module_yaml_completions_with_context(
            "  ",
            true,
            &[],
            (0, 14, 1),
            Some(doc),
            &[],
            None,
            None,
        );
        let ls = labels(&items);
        assert!(
            !ls.contains(&"product".to_string()),
            "written top key excluded: {ls:?}"
        );
        assert!(
            !ls.contains(&"dependencies".to_string()),
            "written top key excluded: {ls:?}"
        );
        assert!(
            ls.contains(&"settings".to_string()),
            "unwritten key stays: {ls:?}"
        );
        // 已写的变体形态（@<platform> 前缀变体）同样排除基键建议。
        let doc2 = "dependencies@android:\n  - $libs.ktor\n";
        let items = module_yaml_completions_with_context(
            "  ",
            true,
            &[],
            (0, 14, 1),
            Some(doc2),
            &[],
            None,
            None,
        );
        assert!(
            !labels(&items).contains(&"dependencies".to_string()),
            "written variant hides base key"
        );
    }

    #[test]
    fn written_keys_under_normalizes_variants() {
        let doc = "dependencies@android:\n  - x\ntest_dependencies:\n  - y\n";
        let keys = written_keys_under(doc, &[]);
        assert!(
            keys.contains(&"dependencies".to_string()),
            "variant forms normalize to the base key: {keys:?}"
        );
        assert_eq!(keys.len(), 1, "deduped after normalization: {keys:?}");
    }

    #[test]
    fn subkey_completion_carries_schema_doc_detail() {
        // D3-4：非空 schema doc 填充补全 detail（与 hover 同一 doc 来源）。
        let settings = module_yaml_completions("    ", true, &["settings".to_string()]);
        let jvm = settings
            .iter()
            .find(|i| i.label == "jvm")
            .expect("settings.jvm present");
        assert!(
            jvm.detail
                .as_deref()
                .map(|d| !d.is_empty())
                .unwrap_or(false),
            "doc-bearing subkeys carry a non-empty detail: {jvm:?}"
        );
    }

    #[test]
    fn modifier_variants_for_dependencies_and_settings() {
        // Official addPropertyWithModifiers: @ModifierAware properties
        // (dependencies/settings) offer test-<key>, <key>@<platform> and
        // test-<key>@<platform>. Known platform list is used when the module
        // has no platforms context.
        let items = module_yaml_completions("  ", true, &[]);
        let ls = labels(&items);
        for expected in [
            "test-dependencies",
            "dependencies@android",
            "dependencies@ios",
            "dependencies@jvm",
            "test-dependencies@android",
            "test-dependencies@ios",
            "test-dependencies@jvm",
            "test-settings",
            "settings@android",
            "settings@ios",
            "settings@jvm",
            "test-settings@android",
            "test-settings@ios",
            "test-settings@jvm",
        ] {
            assert!(
                ls.contains(&expected.to_string()),
                "missing modifier variant {expected}: {ls:?}"
            );
        }
        // Only the two official modifier-aware keys get variants.
        assert!(!ls.contains(&"test-product".to_string()));
        assert!(!ls.contains(&"product@android".to_string()));
        assert!(!ls.contains(&"test-deps".to_string()));
        // Variants are key items with the base key's insert skeleton.
        let settings_variant = items.iter().find(|i| i.label == "settings@jvm").unwrap();
        assert_eq!(settings_variant.detail.as_deref(), Some("platform variant"));
        assert_eq!(settings_variant.insert_text, "settings@jvm:\n    $0");
        assert!(settings_variant.snippet);
        // Module platforms are expanded through the platform hierarchy and
        // merged with the known platform list.
        let contextual = labels(&module_yaml_completions_with_context(
            "  ",
            true,
            &[],
            (0, 14, 1),
            None,
            &["iosArm64".to_string()],
            Some("kmp/lib"),
            None,
        ));
        for expected in [
            "dependencies@iosArm64",
            "dependencies@ios",
            "dependencies@native",
            "dependencies@jvm",
            "test-settings@iosArm64",
        ] {
            assert!(
                contextual.contains(&expected.to_string()),
                "module platform modifier {expected}: {contextual:?}"
            );
        }
        // An exact variant already written is hidden; its siblings remain.
        let doc = "dependencies@android:\n  - x\n";
        let written = labels(&module_yaml_completions_with_context(
            "  ",
            true,
            &[],
            (0, 14, 1),
            Some(doc),
            &[],
            None,
            None,
        ));
        assert!(!written.contains(&"dependencies@android".to_string()));
        assert!(written.contains(&"dependencies@ios".to_string()));
        assert!(written.contains(&"test-dependencies".to_string()));
    }
}
