//! Outdated dependency detection and one-click upgrade (plugin-only feature).
//!
//! The official plugin and the Kotlin Toolchain CLI do not check for newer
//! library releases. This module adds that feature on top of the klibs.io
//! versions endpoint already used by [`crate::klibs`]:
//!
//! - literal GAVs in `module.yaml` dependency lists;
//! - catalog references (`$libs.<key>` / `$catalog.<key>`) in `module.yaml`
//!   dependency lists, resolved through the project's `libs.versions.toml`
//!   (`[libraries]` -> `version.ref` -> `[versions]`); references that do not
//!   resolve to a versioned catalog library (for example built-in aliases such
//!   as `$compose.preview`) are skipped silently;
//! - `[versions]` entries in `libs.versions.toml` (resolved to their
//!   `[libraries]` module coordinates);
//! - read-only inline hints (`↑ x.y.z`) and an Alt+Enter quick fix on the
//!   cursor line (`Upgrade to x.y.z`);
//! - a batch command + editor context-menu entry to upgrade every outdated
//!   entry in the current file;
//! - a status bar item whose click scans the whole project and shows the
//!   outdated count;
//! - a lightweight notification after a scan finds outdated entries. Manual
//!   checks (command / status bar) notify every time and confirm when
//!   everything is current; automatic checks (file opened/focused/saved) only
//!   notify for modules not yet reminded in this plugin process.
//!
//! Network discipline:
//! - Comparison results are cached in host storage (`UpdateCache`) with a
//!   24 h TTL. Hints, code actions and batch upgrades only read that cache;
//!   they never touch the network.
//! - Automatic checks (open/focus/save of `module.yaml` /
//!   `libs.versions.toml`) ask the API only for uncached or expired modules,
//!   one request at a time (the versions endpoint takes ~6 s per package), in
//!   a background task.
//! - Manual and status-bar checks force a refresh (bypass the TTL).
//! - Every request is bounded by the shared 10 s klibs timeout. Failures are
//!   logged to the plugin stderr, never notified and never cached.

use crate::klibs::{self, HttpClient, PackageOverview, REQUEST_TIMEOUT_MS};
use openidea_plugin::host;
use openidea_plugin::inlay_hints::{InlayHint, InlayKind};
use openidea_plugin::providers::CodeAction;
use openidea_plugin::{
    Error, Invocation, NotificationLevel, Position, Project, Range, StatusItem, TextEdit,
};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::time::{SystemTime, UNIX_EPOCH};

// ------------------------------------------------------------- constants ---

/// Manual command: forced refresh, focused config file or whole project.
pub const COMMAND_CHECK_ID: &str = "kt-check-updates";
/// Status bar command: forced refresh of the whole project.
pub const COMMAND_CHECK_ALL_ID: &str = "kt-check-updates-all";
/// Batch upgrade command for the focused config file.
pub const COMMAND_UPGRADE_ID: &str = "kt-upgrade-dependencies";

/// Status bar item id (must match `[[contributes.statusBar]]` in plugin.toml).
pub const STATUS_ITEM_ID: &str = "kotlin-toolchain.dependencies";
/// Neutral status bar text when the last project scan found nothing outdated.
pub const STATUS_NEUTRAL_TEXT: &str = "Dependencies";
const STATUS_NEUTRAL_TOOLTIP: &str =
    "Kotlin Toolchain: all dependencies are up to date — click to scan again";

/// Storage key of the `group:artifact -> UpdateInfo` JSON map.
pub const CACHE_KEY: &str = "kotlin-toolchain/outdated-cache";
/// Per-project buckets of saved check results, keyed by normalized project
/// root. Each bucket holds a snapshot of the modules the project itself
/// references (including relevant cache hits), so the MCP `outdated` tool
/// reads only this key and one project's results never surface in another
/// project's session; the global key above keeps serving the
/// inlay/hover/code-action lookup channel.
pub const PER_PROJECT_CACHE_KEY: &str = "kotlin-toolchain/outdated-cache-per-project";
/// `normalized project root -> UpdateCache`
pub type ProjectCacheMap = BTreeMap<String, UpdateCache>;

/// Normalizes a project root for use as a per-project cache key: backslashes
/// become forward slashes and trailing slashes are dropped.
pub fn normalize_root(root: &str) -> String {
    let mut s = root.replace('\\', "/");
    while s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    s
}
/// Cache lifetime: 24 hours.
pub const CACHE_TTL_MS: u64 = 24 * 60 * 60 * 1000;

/// Timer id used to debounce automatic checks triggered by file events.
pub const OUTDATED_TIMER_ID: &str = "kt-outdated-check";
/// Debounce for automatic checks (above the host's 250 ms minimum).
pub const OUTDATED_DEBOUNCE_MS: u32 = 500;
/// Task title shown while a network check runs.
const TASK_TITLE: &str = "Kotlin Toolchain: checking dependency updates";

// ------------------------------------------------------------ data types ---

/// Cached answer for one Maven module (`group:artifact`).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct UpdateInfo {
    /// Latest stable release found in the API order, `None` when the package
    /// has no stable release (a valid answer, cached to stop retrying).
    #[serde(default)]
    pub latest_stable: Option<String>,
    /// Release timestamp of `latest_stable`, when the API reported one.
    #[serde(default)]
    pub released_at_millis: Option<i64>,
    /// When the check ran (Unix milliseconds), used for the TTL.
    #[serde(default)]
    pub checked_at_ms: u64,
}

/// `group:artifact -> UpdateInfo`.
pub type UpdateCache = BTreeMap<String, UpdateInfo>;

/// Config file kinds this feature edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigKind {
    ModuleYaml,
    LibsToml,
}

/// File kind for a `module.yaml` or `libs.versions.toml` path (case-insensitive).
pub fn config_kind(path: &str) -> Option<ConfigKind> {
    let name = path.rsplit(['/', '\\']).next().unwrap_or("");
    if name.eq_ignore_ascii_case("module.yaml") {
        Some(ConfigKind::ModuleYaml)
    } else if name.eq_ignore_ascii_case("libs.versions.toml") {
        Some(ConfigKind::LibsToml)
    } else {
        None
    }
}

/// Where a catalog reference's version is edited (the TOML `[versions]`
/// entry of the project's `libs.versions.toml`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogTarget {
    /// Path of the `libs.versions.toml` that owns the version entry.
    pub path: String,
    /// `[versions]` key the library entry refers to (`version.ref`).
    pub version_key: String,
    /// 0-based line of the `[versions]` entry in the TOML file.
    pub line: u32,
    /// UTF-16 column range of the version text (inside the quotes).
    pub version_start: u32,
    pub version_end: u32,
}

/// One detected version occurrence in a config file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionRef {
    /// Catalog version key (TOML) or coordinate (YAML); for diagnostics.
    pub label: String,
    /// Resolved `group:artifact`; `None` for a `[versions]` entry that no
    /// `[libraries]` entry references (cannot be checked).
    pub module: Option<String>,
    /// Version text currently written in the file.
    pub current: String,
    /// 0-based line.
    pub line: u32,
    /// UTF-16 column range of the editable version text (inside quotes in
    /// TOML, the version segment of the GAV in YAML; for a catalog reference
    /// in `module.yaml` the reference token span).
    pub version_start: u32,
    pub version_end: u32,
    /// UTF-16 column where the inlay hint is anchored.
    pub hint_col: u32,
    /// Set when this occurrence is a catalog reference in `module.yaml`: the
    /// editable `[versions]` entry lives in another file (`libs.versions.toml`).
    pub catalog: Option<CatalogTarget>,
}

/// Summary of one update check.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScanSummary {
    /// Number of outdated occurrences in the scanned files.
    pub outdated: usize,
    /// Distinct outdated modules (`group:artifact`, latest stable version) in
    /// scan order, used for the summary notification.
    pub outdated_items: Vec<(String, String)>,
    /// Number of dependency config files scanned.
    pub files_scanned: usize,
    /// Number of modules that needed a network lookup (fresh or forced).
    pub modules_checked: usize,
    /// Number of modules whose lookup succeeded and updated the cache.
    pub modules_updated: usize,
}

/// In-process dedupe for automatic-check notifications: modules already
/// reminded since the plugin process started. A process restart may remind
/// once more, which is acceptable.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotifyState {
    notified_modules: BTreeSet<String>,
}

impl NotifyState {
    /// Automatic channel: true when the scan has outdated modules and at least
    /// one of them was never reminded before (covers the first 0 -> N case).
    /// Remembers the current modules when returning true.
    pub fn should_notify_auto(&mut self, items: &[(String, String)]) -> bool {
        if items.is_empty() {
            return false;
        }
        let has_new = items
            .iter()
            .any(|(module, _)| !self.notified_modules.contains(module));
        if !has_new {
            return false;
        }
        for (module, _) in items {
            self.notified_modules.insert(module.clone());
        }
        true
    }

    /// Records modules shown by a manual/status-bar notification so a later
    /// automatic check does not repeat the same reminder.
    pub fn record_notified(&mut self, items: &[(String, String)]) {
        for (module, _) in items {
            self.notified_modules.insert(module.clone());
        }
    }
}

/// Notification body for outdated dependencies: total count plus up to three
/// modules with their latest stable versions (`…` when truncated).
pub fn format_outdated_notification(outdated: usize, items: &[(String, String)]) -> String {
    let noun = if outdated == 1 {
        "dependency"
    } else {
        "dependencies"
    };
    let mut message = format!("{outdated} outdated {noun}");
    if items.is_empty() {
        return message;
    }
    let listed: Vec<String> = items
        .iter()
        .take(3)
        .map(|(module, latest)| format!("{module} (↑{latest})"))
        .collect();
    message.push_str(": ");
    message.push_str(&listed.join(", "));
    if items.len() > 3 {
        message.push_str(", …");
    }
    message
}

const NOTIFICATION_TITLE: &str = "Kotlin Toolchain";

pub type KResult<T> = klibs::KResult<T>;

// -------------------------------------------------------------- time/TTL ---

fn unix_ms() -> Option<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_millis() as u64)
}

/// Pure TTL check: a cache entry is fresh while `now - checked_at <= ttl`.
/// Future timestamps (clock skew) count as fresh.
pub fn cache_is_fresh(info: &UpdateInfo, now_ms: u64) -> bool {
    now_ms.saturating_sub(info.checked_at_ms) <= CACHE_TTL_MS
}

// --------------------------------------------------------------- storage ---

/// Reads the whole update cache; storage denied / malformed JSON -> empty.
pub fn load_cache() -> UpdateCache {
    match host::storage::get(CACHE_KEY) {
        Ok(Some(json)) => match serde_json::from_str::<UpdateCache>(&json) {
            Ok(cache) => cache,
            Err(e) => {
                eprintln!(
                    "[kc-outdated] load_cache parse failed ({} bytes): {e}",
                    json.len()
                );
                UpdateCache::new()
            }
        },
        Ok(None) => UpdateCache::new(),
        Err(e) => {
            eprintln!("[kc-outdated] load_cache storage get failed: {e}");
            UpdateCache::new()
        }
    }
}

/// Persists the cache. Best effort: storage unavailable / serialization
/// failure stays silent to the UI (nothing is written) but always logged.
pub fn save_cache(cache: &UpdateCache) -> bool {
    let entries = cache.len();
    match serde_json::to_string(cache) {
        Ok(json) => match host::storage::set(CACHE_KEY, &json) {
            Ok(()) => {
                eprintln!(
                    "[kc-outdated] save_cache ok entries={entries} bytes={}",
                    json.len()
                );
                true
            }
            Err(e) => {
                eprintln!("[kc-outdated] save_cache failed entries={entries}: {e}");
                false
            }
        },
        Err(e) => {
            eprintln!("[kc-outdated] save_cache serialize failed entries={entries}: {e}");
            false
        }
    }
}

/// Reads the per-project bucket for `root`, if any. Returns `None` when the
/// project has never been scanned (or storage denied / malformed JSON).
pub fn load_project_cache(root: &str) -> Option<UpdateCache> {
    let key = normalize_root(root);
    match host::storage::get(PER_PROJECT_CACHE_KEY) {
        Ok(Some(json)) => match serde_json::from_str::<ProjectCacheMap>(&json) {
            Ok(map) => map.get(&key).cloned(),
            Err(e) => {
                eprintln!(
                    "[kc-outdated] load_project_cache parse failed ({} bytes): {e}",
                    json.len()
                );
                None
            }
        },
        Ok(None) => None,
        Err(e) => {
            eprintln!("[kc-outdated] load_project_cache storage get failed: {e}");
            None
        }
    }
}

/// Persists the per-project bucket for `root` (whole-map read-modify-write):
/// `cache` must be the snapshot of the modules the project itself references
/// (see [`project_snapshot`]), never the global cache. Best effort like
/// `save_cache`: failures stay silent to the UI but logged.
pub fn save_project_cache(root: &str, cache: &UpdateCache) -> bool {
    let key = normalize_root(root);
    let mut map: ProjectCacheMap = match host::storage::get(PER_PROJECT_CACHE_KEY) {
        Ok(Some(json)) => match serde_json::from_str(&json) {
            Ok(map) => map,
            Err(e) => {
                eprintln!(
                    "[kc-outdated] save_project_cache parse failed ({} bytes): {e}",
                    json.len()
                );
                ProjectCacheMap::new()
            }
        },
        Ok(None) => ProjectCacheMap::new(),
        Err(e) => {
            eprintln!("[kc-outdated] save_project_cache storage get failed: {e}");
            return false;
        }
    };
    map.insert(key, cache.clone());
    let entries = map.len();
    match serde_json::to_string(&map) {
        Ok(json) => match host::storage::set(PER_PROJECT_CACHE_KEY, &json) {
            Ok(()) => {
                eprintln!(
                    "[kc-outdated] save_project_cache ok projects={entries} bytes={}",
                    json.len()
                );
                true
            }
            Err(e) => {
                eprintln!("[kc-outdated] save_project_cache failed projects={entries}: {e}");
                false
            }
        },
        Err(e) => {
            eprintln!("[kc-outdated] save_project_cache serialize failed: {e}");
            false
        }
    }
}

// ------------------------------------------------------------ version rule ---

/// Latest stable version from a klibs.io versions response, in API order
/// (same "first stable entry" rule as the picker in `klibs.rs`). Unlike the
/// picker's default fallback, a list without any stable release returns
/// `None`: an update prompt never points at a pre-release.
pub fn latest_stable_of(versions: &[PackageOverview]) -> Option<(String, Option<i64>)> {
    for item in versions {
        let Some(version) = item
            .version
            .as_deref()
            .map(str::trim)
            .filter(|v| klibs::is_stable_version(v))
        else {
            continue;
        };
        return Some((version.to_string(), item.released_at_millis));
    }
    None
}

/// Latest stable version for `current`, or `None` when no hint should show:
/// current is a pre-release / non-stable string, current equals the latest
/// stable, or current is newer than the latest stable.
pub fn outdated_latest(info: &UpdateInfo, current: &str) -> Option<String> {
    let latest = info.latest_stable.as_deref()?;
    if !klibs::is_stable_version(current) || !klibs::is_stable_version(latest) {
        return None;
    }
    (crate::wrappernet::compare_versions(current, latest) == Ordering::Less)
        .then(|| latest.to_string())
}

// ------------------------------------------------------- module.yaml parse ---

fn utf16_col(line: &str, byte_idx: usize) -> u32 {
    line[..byte_idx.min(line.len())].encode_utf16().count() as u32
}

fn valid_part(s: &str, allow_plus: bool) -> bool {
    !s.is_empty()
        && s.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') || (allow_plus && c == '+')
        })
}

/// Parse one dependency coordinate (`group:artifact:version`) starting at
/// `start_byte` in `line`; trailing comments and mapping suffixes
/// (`- GAV:`, `- GAV: {exported: true}`) are stripped.
fn parse_dep_coordinate(
    line: &str,
    line_idx: u32,
    start_byte: usize,
    raw: &str,
) -> Option<VersionRef> {
    let raw = crate::diagnostics_check::strip_comment(raw).trim_end();
    let raw = if let Some((head, _)) = raw.strip_suffix('}').and_then(|b| b.split_once(": {")) {
        head.trim_end()
    } else if let Some(head) = raw.strip_suffix(':') {
        head.trim_end()
    } else {
        raw
    };
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let (lead_quote, coord) = if raw.len() >= 2
        && ((raw.starts_with('"') && raw.ends_with('"'))
            || (raw.starts_with('\'') && raw.ends_with('\'')))
    {
        (1usize, &raw[1..raw.len() - 1])
    } else {
        (0usize, raw)
    };
    let segs: Vec<&str> = coord.split(':').collect();
    if segs.len() != 3 {
        return None;
    }
    if !valid_part(segs[0], false) || !valid_part(segs[1], false) || !valid_part(segs[2], true) {
        return None;
    }
    let version_rel = coord.rfind(':')? + 1;
    let base = start_byte + lead_quote;
    let version_start = utf16_col(line, base + version_rel);
    let version_end = utf16_col(line, base + version_rel + segs[2].len());
    Some(VersionRef {
        label: format!("{}:{}:{}", segs[0], segs[1], segs[2]),
        module: Some(format!("{}:{}", segs[0], segs[1])),
        current: segs[2].to_string(),
        line: line_idx,
        version_start,
        version_end,
        hint_col: version_end,
        catalog: None,
    })
}

/// Top-level `key: rest` split (column 0 only). Returns key and the value
/// slice with its byte offset in the line.
fn top_level_kv(line: &str) -> Option<(&str, &str, usize)> {
    if line.starts_with(' ') || line.starts_with('\t') {
        return None;
    }
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
        return None;
    }
    let colon = line.find(':')?;
    let key = line[..colon].trim();
    if key.is_empty() {
        return None;
    }
    Some((key, &line[colon + 1..], colon + 1))
}

/// One item of a `module.yaml` dependency list (block list or flow list),
/// with the item's trimmed content and its byte offset in the line.
struct DepItem<'a> {
    line_idx: u32,
    line: &'a str,
    start_byte: usize,
    content: &'a str,
}

/// Visits every dependency-list item under `dependencies` /
/// `test-dependencies` (and their `@platform` variants), block lists and
/// inline flow lists alike.
fn for_each_dep_item<'a>(text: &'a str, mut f: impl FnMut(DepItem<'a>)) {
    let mut in_dep = false;
    for (i, line) in text.lines().enumerate() {
        if let Some((key, rest, value_start)) = top_level_kv(line) {
            let bare = key
                .trim_matches(['"', '\''])
                .split('@')
                .next()
                .unwrap_or("")
                .trim();
            in_dep = bare == "dependencies" || bare == "test-dependencies";
            if in_dep
                && rest.trim_start().starts_with('[')
                && let Some(open_rel) = line[value_start..].find('[')
            {
                let open = value_start + open_rel;
                if let Some(close_rel) = line[open + 1..].find(']') {
                    let close = open + 1 + close_rel;
                    let inner = &line[open + 1..close];
                    let mut offset = open + 1;
                    for part in inner.split(',') {
                        let lead = part.len() - part.trim_start().len();
                        let content = part.trim();
                        if !content.is_empty() {
                            f(DepItem {
                                line_idx: i as u32,
                                line,
                                start_byte: offset + lead,
                                content,
                            });
                        }
                        offset += part.len() + 1;
                    }
                }
            }
            continue;
        }
        if !in_dep {
            continue;
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') || trimmed.is_empty() {
            continue;
        }
        let Some(after_dash) = trimmed.strip_prefix("- ") else {
            // A new top-level-ish scalar line ends the block; indented
            // nested options stay part of the current list item.
            if !line.starts_with(' ') && !line.starts_with('\t') {
                in_dep = false;
            }
            continue;
        };
        let dash_indent = line.len() - trimmed.len();
        let lead = after_dash.len() - after_dash.trim_start().len();
        let content = after_dash.trim_start();
        f(DepItem {
            line_idx: i as u32,
            line,
            start_byte: dash_indent + 2 + lead,
            content,
        });
    }
}

/// Extracts literal `group:artifact:version` dependency entries from
/// `module.yaml` (block lists under `dependencies` / `test-dependencies`
/// and their `@platform` variants, plus inline flow lists).
pub fn module_refs(text: &str) -> Vec<VersionRef> {
    let mut out = Vec::new();
    for_each_dep_item(text, |item| {
        if let Some(r) =
            parse_dep_coordinate(item.line, item.line_idx, item.start_byte, item.content)
        {
            out.push(r);
        }
    });
    out
}

/// File-backed catalog reference prefixes (`$libs.<key>` / `$catalog.<key>`).
/// Built-in catalog aliases (`$compose.`, `$kotlin.`, `$ktor.`, `$spring.`)
/// are not defined in `libs.versions.toml` and therefore never resolve here.
const FILE_CATALOG_PREFIXES: [&str; 2] = ["$catalog.", "$libs."];

/// One catalog reference occurrence in a `module.yaml` dependency list.
#[derive(Clone, Debug, PartialEq, Eq)]
struct CatalogRefOcc {
    key: String,
    line: u32,
    ref_start: u32,
    ref_end: u32,
}

fn parse_catalog_ref_item(
    line: &str,
    line_idx: u32,
    start_byte: usize,
    raw: &str,
) -> Option<CatalogRefOcc> {
    let raw = crate::diagnostics_check::strip_comment(raw).trim_end();
    let raw = if let Some((head, _)) = raw.strip_suffix('}').and_then(|b| b.split_once(": {")) {
        head.trim_end()
    } else if let Some(head) = raw.strip_suffix(':') {
        head.trim_end()
    } else {
        raw
    };
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let (lead_quote, token) = if raw.len() >= 2
        && ((raw.starts_with('"') && raw.ends_with('"'))
            || (raw.starts_with('\'') && raw.ends_with('\'')))
    {
        (1usize, &raw[1..raw.len() - 1])
    } else {
        (0usize, raw)
    };
    let (prefix, key) = FILE_CATALOG_PREFIXES
        .iter()
        .find_map(|p| token.strip_prefix(p).map(|k| (*p, k)))?;
    if key.is_empty() || !key.chars().all(crate::catalogrefs::is_key_char) {
        return None;
    }
    let ref_start = utf16_col(line, start_byte + lead_quote);
    let ref_end = ref_start + (prefix.len() + key.len()) as u32;
    Some(CatalogRefOcc {
        key: key.to_string(),
        line: line_idx,
        ref_start,
        ref_end,
    })
}

/// Catalog reference occurrences in the dependency lists of `module.yaml`.
fn module_catalog_ref_occurrences(text: &str) -> Vec<CatalogRefOcc> {
    let mut out = Vec::new();
    for_each_dep_item(text, |item| {
        if let Some(occ) =
            parse_catalog_ref_item(item.line, item.line_idx, item.start_byte, item.content)
        {
            out.push(occ);
        }
    });
    out
}

// ----------------------------------------------------- libs.versions.toml ---

struct RawTomlVersion {
    key: String,
    current: String,
    line: u32,
    version_start: u32,
    version_end: u32,
    hint_col: u32,
}

/// Value slice at `value` must start with a quote or a bare token. Returns
/// `(decoded, inner_start, inner_end, after_quote)` byte offsets relative to
/// `value`.
fn parse_toml_string_span(value: &str) -> Option<(String, usize, usize, usize)> {
    if let Some(rest) = value.strip_prefix('"') {
        let bytes = rest.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            match bytes[i] {
                b'\\' => i += 2,
                b'"' => {
                    let content = rest[..i].replace("\\\"", "\"").replace("\\\\", "\\");
                    return Some((content, 1, 1 + i, 1 + i + 1));
                }
                _ => i += 1,
            }
        }
        None
    } else if let Some(rest) = value.strip_prefix('\'') {
        let end = rest.find('\'')?;
        Some((rest[..end].to_string(), 1, 1 + end, 1 + end + 1))
    } else {
        let end = value
            .find(|c: char| c.is_whitespace() || c == '#')
            .unwrap_or(value.len());
        if end == 0 {
            None
        } else {
            Some((value[..end].to_string(), 0, end, end))
        }
    }
}

fn toml_string_value(raw: &str) -> Option<String> {
    parse_toml_string_span(raw.trim()).map(|(s, _, _, _)| s)
}

fn version_ref_value(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if let Some(inner) = raw.strip_prefix('{') {
        let inner = inner.strip_suffix('}')?;
        for part in inner.split(',') {
            if let Some((k, v)) = part.split_once('=')
                && k.trim() == "ref"
            {
                return toml_string_value(v);
            }
        }
        None
    } else {
        toml_string_value(raw)
    }
}

fn toml_version_entries(text: &str) -> Vec<RawTomlVersion> {
    let mut out = Vec::new();
    let mut section = String::new();
    for (i, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') {
            if let Some(end) = trimmed.find(']') {
                section = trimmed[1..end].trim().to_string();
            }
            continue;
        }
        if section != "versions" {
            continue;
        }
        let Some(eq) = line.find('=') else {
            continue;
        };
        let key = line[..eq]
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .to_string();
        if key.is_empty() {
            continue;
        }
        let after = &line[eq + 1..];
        let lead = after.len() - after.trim_start().len();
        let value_abs = eq + 1 + lead;
        let value = after.trim_start();
        if value.starts_with('{') {
            continue;
        }
        let Some((current, inner_start, inner_end, after_quote)) = parse_toml_string_span(value)
        else {
            continue;
        };
        out.push(RawTomlVersion {
            key,
            current,
            line: i as u32,
            version_start: utf16_col(line, value_abs + inner_start),
            version_end: utf16_col(line, value_abs + inner_end),
            hint_col: utf16_col(line, value_abs + after_quote),
        });
    }
    out
}

#[derive(Default)]
struct LibraryFields {
    module: Option<String>,
    group: Option<String>,
    name: Option<String>,
    version_ref: Option<String>,
}

impl LibraryFields {
    fn module(&self) -> Option<String> {
        if let Some(m) = &self.module {
            return Some(m.clone());
        }
        match (&self.group, &self.name) {
            (Some(g), Some(n)) => Some(format!("{g}:{n}")),
            _ => None,
        }
    }

    fn apply_inline(&mut self, key: &str, raw: &str) {
        let key = key.trim().trim_matches('"').trim_matches('\'');
        let raw = raw.trim();
        match key {
            "module" => self.module = toml_string_value(raw),
            "group" => self.group = toml_string_value(raw),
            "name" => self.name = toml_string_value(raw),
            "version.ref" => self.version_ref = toml_string_value(raw),
            "version" => {
                if let Some(r) = version_ref_value(raw) {
                    self.version_ref = Some(r);
                }
            }
            _ => {}
        }
    }
}

fn parse_library_attrs(inner: &str, fields: &mut LibraryFields) {
    for part in inner.split(',') {
        if let Some((k, v)) = part.split_once('=') {
            fields.apply_inline(k, v);
        }
    }
}

/// One `[libraries]` entry of `libs.versions.toml` (alias, module and
/// optional `version.ref`).
#[derive(Clone, Debug, PartialEq, Eq)]
struct TomlLibraryEntry {
    alias: String,
    module: Option<String>,
    version_ref: Option<String>,
}

fn toml_key_name(raw: &str) -> String {
    raw.trim().trim_matches('"').trim_matches('\'').to_string()
}

/// Collects `[libraries]` entries declared as inline tables
/// (`name = { module = "g:a", version.ref = "v" }`) or `[libraries.<name>]`
/// sub-tables, in file order.
fn toml_library_entries(text: &str) -> Vec<TomlLibraryEntry> {
    let mut out = Vec::new();
    let mut section = String::new();
    let mut table_alias: Option<String> = None;
    let mut table_fields: Option<LibraryFields> = None;
    let flush =
        |alias: Option<String>, fields: Option<LibraryFields>, out: &mut Vec<TomlLibraryEntry>| {
            let (Some(alias), Some(f)) = (alias, fields) else {
                return;
            };
            let module = f.module();
            if module.is_none() && f.version_ref.is_none() {
                return;
            }
            out.push(TomlLibraryEntry {
                alias,
                module,
                version_ref: f.version_ref,
            });
        };
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') {
            flush(table_alias.take(), table_fields.take(), &mut out);
            if let Some(end) = trimmed.find(']') {
                let inner = trimmed[1..end].trim();
                section = inner.to_string();
                if let Some(rest) = inner.strip_prefix("libraries.") {
                    table_alias = Some(toml_key_name(rest));
                    table_fields = Some(LibraryFields::default());
                }
            }
            continue;
        }
        if section == "libraries" {
            let Some(eq) = trimmed.find('=') else {
                continue;
            };
            let entry = trimmed[..eq].trim();
            if entry.is_empty() {
                continue;
            }
            let value = trimmed[eq + 1..].trim();
            if let Some(inner) = value.strip_prefix('{') {
                let Some(inner) = inner.strip_suffix('}') else {
                    continue;
                };
                let mut fields = LibraryFields::default();
                parse_library_attrs(inner, &mut fields);
                flush(Some(toml_key_name(entry)), Some(fields), &mut out);
            }
        } else if section.starts_with("libraries.") {
            let Some((k, v)) = trimmed.split_once('=') else {
                continue;
            };
            if let Some(fields) = table_fields.as_mut() {
                fields.apply_inline(k, v);
            }
        }
    }
    flush(table_alias.take(), table_fields.take(), &mut out);
    out
}

/// Collects `(version_key, module)` references declared by `[libraries]`
/// inline entries and `[libraries.<name>]` sub-tables, in file order.
fn library_version_refs(text: &str) -> Vec<(String, String)> {
    toml_library_entries(text)
        .into_iter()
        .filter_map(|entry| match (entry.version_ref, entry.module) {
            (Some(version_ref), Some(module)) => Some((version_ref, module)),
            _ => None,
        })
        .collect()
}

/// Extracts `[versions]` entries from `libs.versions.toml`, resolving each
/// entry to the first `[libraries]` module that references it.
pub fn toml_refs(text: &str) -> Vec<VersionRef> {
    let entries = toml_version_entries(text);
    let lib_refs = library_version_refs(text);
    entries
        .into_iter()
        .map(|e| {
            let module = lib_refs
                .iter()
                .find(|(version_key, _)| version_key == &e.key)
                .map(|(_, module)| module.clone());
            VersionRef {
                label: e.key,
                module,
                current: e.current,
                line: e.line,
                version_start: e.version_start,
                version_end: e.version_end,
                hint_col: e.hint_col,
                catalog: None,
            }
        })
        .collect()
}

/// One string field of a `[libraries]` entry: decoded value plus the UTF-16
/// column span of the text inside its quotes.
#[derive(Clone)]
struct LibraryToken {
    value: String,
    line: u32,
    start: u32,
    end: u32,
}

#[derive(Default)]
struct LibraryHoverFields {
    module: Option<LibraryToken>,
    group: Option<LibraryToken>,
    name: Option<LibraryToken>,
    version_ref: Option<String>,
    version_literal: Option<String>,
}

fn toml_string_token(line: &str, line_idx: u32, abs: usize, raw: &str) -> Option<LibraryToken> {
    let (value, inner_start, inner_end, _) = parse_toml_string_span(raw)?;
    Some(LibraryToken {
        value,
        line: line_idx,
        start: utf16_col(line, abs + inner_start),
        end: utf16_col(line, abs + inner_end),
    })
}

impl LibraryHoverFields {
    /// `raw` is the trimmed value slice; `abs` is its byte offset in `line`.
    fn apply(&mut self, line: &str, line_idx: u32, key: &str, raw: &str, abs: usize) {
        match toml_key_name(key).as_str() {
            "module" => {
                if let Some(t) = toml_string_token(line, line_idx, abs, raw) {
                    self.module = Some(t);
                }
            }
            "group" => {
                if let Some(t) = toml_string_token(line, line_idx, abs, raw) {
                    self.group = Some(t);
                }
            }
            "name" => {
                if let Some(t) = toml_string_token(line, line_idx, abs, raw) {
                    self.name = Some(t);
                }
            }
            "version.ref" => {
                if let Some(t) = toml_string_token(line, line_idx, abs, raw) {
                    self.version_ref = Some(t.value);
                }
            }
            "version" => {
                if raw.starts_with('{') {
                    if let Some(r) = version_ref_value(raw) {
                        self.version_ref = Some(r);
                    }
                } else if let Some(t) = toml_string_token(line, line_idx, abs, raw) {
                    self.version_literal = Some(t.value);
                }
            }
            _ => {}
        }
    }
}

fn flush_library_hover_refs(
    alias: &str,
    fields: LibraryHoverFields,
    versions: &[RawTomlVersion],
    out: &mut Vec<VersionRef>,
) {
    let (module, tokens): (String, Vec<(u32, u32, u32)>) = if let Some(t) = fields.module {
        let Some(module) = library_module_gav(&t.value) else {
            return;
        };
        (module, vec![(t.line, t.start, t.end)])
    } else if let (Some(g), Some(n)) = (fields.group, fields.name) {
        let Some(module) = library_module_gav(&format!("{}:{}", g.value, n.value)) else {
            return;
        };
        (
            module,
            vec![(g.line, g.start, g.end), (n.line, n.start, n.end)],
        )
    } else {
        return;
    };
    let current = fields
        .version_ref
        .and_then(|key| {
            versions
                .iter()
                .find(|v| v.key == key)
                .map(|v| v.current.clone())
        })
        .or(fields.version_literal)
        .unwrap_or_default();
    for (line, start, end) in tokens {
        out.push(VersionRef {
            label: alias.to_string(),
            module: Some(module.clone()),
            current: current.clone(),
            line,
            version_start: start,
            version_end: end,
            hint_col: end,
            catalog: None,
        });
    }
}

/// Hover spans for the `[libraries]` entries of `libs.versions.toml`: one
/// `VersionRef` per module coordinate token (`module = "group:artifact"`, or
/// the `group` / `name` values), carrying the version from `version.ref` /
/// `[versions]` or a literal `version` value when present. Used only by the
/// dependency hover card, so the outdated checks keep their existing
/// `[versions]`-only view.
pub fn toml_library_hover_refs(text: &str) -> Vec<VersionRef> {
    let versions = toml_version_entries(text);
    let mut out = Vec::new();
    let mut section = String::new();
    let mut table_alias: Option<String> = None;
    let mut table_fields: Option<LibraryHoverFields> = None;
    for (i, line) in text.lines().enumerate() {
        let line_idx = i as u32;
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') {
            if let (Some(alias), Some(fields)) = (table_alias.take(), table_fields.take()) {
                flush_library_hover_refs(&alias, fields, &versions, &mut out);
            }
            section.clear();
            if let Some(end) = trimmed.find(']') {
                let inner = trimmed[1..end].trim();
                section = inner.to_string();
                if let Some(rest) = inner.strip_prefix("libraries.") {
                    let alias = toml_key_name(rest);
                    if !alias.is_empty() {
                        table_alias = Some(alias);
                        table_fields = Some(LibraryHoverFields::default());
                    }
                }
            }
            continue;
        }
        let trim_lead = line.len() - line.trim_start().len();
        if section == "libraries" {
            let Some(eq) = trimmed.find('=') else {
                continue;
            };
            let alias = toml_key_name(&trimmed[..eq]);
            if alias.is_empty() {
                continue;
            }
            let after = &trimmed[eq + 1..];
            let value = after.trim();
            let lead = after.len() - after.trim_start().len();
            let value_abs = trim_lead + eq + 1 + lead;
            let Some(inner) = value.strip_prefix('{').and_then(|s| s.strip_suffix('}')) else {
                continue;
            };
            let inner_abs = value_abs + 1;
            let mut fields = LibraryHoverFields::default();
            let mut offset = 0usize;
            for part in inner.split(',') {
                if let Some((k, v)) = part.split_once('=') {
                    let v_lead = v.len() - v.trim_start().len();
                    let v_abs = inner_abs + offset + k.len() + 1 + v_lead;
                    fields.apply(line, line_idx, k, v.trim(), v_abs);
                }
                offset += part.len() + 1;
            }
            flush_library_hover_refs(&alias, fields, &versions, &mut out);
        } else if section.starts_with("libraries.") {
            let Some(eq) = trimmed.find('=') else {
                continue;
            };
            let after = &trimmed[eq + 1..];
            let lead = after.len() - after.trim_start().len();
            let value_abs = trim_lead + eq + 1 + lead;
            if let Some(fields) = table_fields.as_mut() {
                fields.apply(line, line_idx, &trimmed[..eq], after.trim(), value_abs);
            }
        }
    }
    if let (Some(alias), Some(fields)) = (table_alias.take(), table_fields.take()) {
        flush_library_hover_refs(&alias, fields, &versions, &mut out);
    }
    out
}

/// Extracts version references for a config file kind (literal GAVs only for
/// `module.yaml`; catalog references need a project context, see
/// [`extract_refs_for_path`]).
#[cfg(test)]
pub fn extract_refs(kind: ConfigKind, text: &str) -> Vec<VersionRef> {
    match kind {
        ConfigKind::ModuleYaml => module_refs(text),
        ConfigKind::LibsToml => toml_refs(text),
    }
}

fn parent_dir(path: &str) -> String {
    std::path::Path::new(path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default()
}

fn ancestor_dirs(start_dir: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut dir = std::path::PathBuf::from(start_dir);
    loop {
        let d = dir.to_string_lossy().replace('\\', "/");
        if d.is_empty() {
            break;
        }
        out.push(d);
        match dir.parent() {
            Some(p) if p != dir => dir = p.to_path_buf(),
            _ => break,
        }
    }
    out
}

/// Project catalog candidates for a module file: the project root's
/// `libs.versions.toml`, then `gradle/libs.versions.toml` (same two locations
/// the official Amper frontend resolves). The root is the nearest ancestor
/// with `project.yaml`, falling back to the nearest `module.yaml`/`catalog.yaml`
/// holder and finally the nearest directory with a catalog file.
fn catalog_toml_candidates(path: &str, read: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let start = parent_dir(path);
    let dirs = ancestor_dirs(&start);
    let mut root: Option<String> = None;
    for d in &dirs {
        if read(&format!("{d}/project.yaml")).is_some() {
            root = Some(d.clone());
            break;
        }
    }
    if root.is_none() {
        for d in &dirs {
            if read(&format!("{d}/module.yaml")).is_some()
                || read(&format!("{d}/catalog.yaml")).is_some()
            {
                root = Some(d.clone());
                break;
            }
        }
    }
    if root.is_none() {
        for d in &dirs {
            if read(&format!("{d}/libs.versions.toml")).is_some()
                || read(&format!("{d}/gradle/libs.versions.toml")).is_some()
            {
                root = Some(d.clone());
                break;
            }
        }
    }
    let root = root.unwrap_or(start);
    let root = root.trim_end_matches('/');
    vec![
        format!("{root}/libs.versions.toml"),
        format!("{root}/gradle/libs.versions.toml"),
    ]
}

fn find_catalog_toml(
    path: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Option<(String, String)> {
    for candidate in catalog_toml_candidates(path, read) {
        if let Some(text) = read(&candidate) {
            return Some((candidate, text));
        }
    }
    None
}

fn find_library<'a>(libraries: &'a [TomlLibraryEntry], key: &str) -> Option<&'a TomlLibraryEntry> {
    libraries.iter().find(|l| l.alias == key).or_else(|| {
        libraries
            .iter()
            .find(|l| crate::completion::catalog_name_matches(&l.alias, key))
    })
}

fn library_module_gav(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let mut segs = raw.split(':');
    let group = segs.next()?;
    let artifact = segs.next()?;
    if segs.next().is_some() || group.is_empty() || artifact.is_empty() {
        return None;
    }
    Some(format!("{group}:{artifact}"))
}

/// Resolves the catalog references (`$libs.<key>` / `$catalog.<key>`) in the
/// dependency lists of `module.yaml` through the project's
/// `libs.versions.toml`: reference -> `[libraries]` alias (exact or
/// Gradle-folded `-`/`_`/`.` segments) -> `version.ref` -> `[versions]`
/// entry -> module `group:artifact`. References without a resolvable versioned
/// catalog library (built-in aliases such as `$compose.preview`, template
/// aliases not in the TOML catalog, literal-version libraries, missing keys)
/// are skipped silently.
pub fn module_catalog_refs(
    path: &str,
    text: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<VersionRef> {
    let occurrences = module_catalog_ref_occurrences(text);
    if occurrences.is_empty() {
        return Vec::new();
    }
    let Some((toml_path, toml_text)) = find_catalog_toml(path, read) else {
        return Vec::new();
    };
    let versions = toml_version_entries(&toml_text);
    let libraries = toml_library_entries(&toml_text);
    let mut out = Vec::new();
    for occ in occurrences {
        let Some(library) = find_library(&libraries, &occ.key) else {
            continue;
        };
        let Some(module) = library.module.as_deref().and_then(library_module_gav) else {
            continue;
        };
        let Some(version_key) = library.version_ref.as_deref() else {
            continue;
        };
        let Some(version) = versions.iter().find(|v| v.key == version_key) else {
            continue;
        };
        out.push(VersionRef {
            label: version_key.to_string(),
            module: Some(module),
            current: version.current.clone(),
            line: occ.line,
            version_start: occ.ref_start,
            version_end: occ.ref_end,
            hint_col: occ.ref_end,
            catalog: Some(CatalogTarget {
                path: toml_path.clone(),
                version_key: version_key.to_string(),
                line: version.line,
                version_start: version.version_start,
                version_end: version.version_end,
            }),
        });
    }
    out
}

/// Extracts version references for a config file, including catalog
/// references in `module.yaml` resolved through `read` (project files).
pub fn extract_refs_for_path(
    path: &str,
    text: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<VersionRef> {
    match config_kind(path) {
        Some(ConfigKind::ModuleYaml) => {
            let mut refs = module_refs(text);
            refs.extend(module_catalog_refs(path, text, read));
            refs
        }
        Some(ConfigKind::LibsToml) => toml_refs(text),
        None => Vec::new(),
    }
}

// ---------------------------------------------------------- outdated view ---

/// Outdated occurrences paired with the latest stable version to upgrade to.
pub fn outdated_refs(refs: &[VersionRef], cache: &UpdateCache) -> Vec<(VersionRef, String)> {
    refs.iter()
        .filter_map(|r| {
            let module = r.module.as_deref()?;
            let info = cache.get(module)?;
            let latest = outdated_latest(info, &r.current)?;
            Some((r.clone(), latest))
        })
        .collect()
}

// --------------------------------------------------------------- network ---

/// Builds the cache entry from one klibs.io versions response.
pub fn update_info_from_versions(versions: &[PackageOverview], now_ms: u64) -> UpdateInfo {
    let latest = latest_stable_of(versions);
    UpdateInfo {
        latest_stable: latest.as_ref().map(|(v, _)| v.clone()),
        released_at_millis: latest.and_then(|(_, released)| released),
        checked_at_ms: now_ms,
    }
}

/// `GET /package/{group}/{artifact}/versions` -> cache entry. Errors stay
/// errors; callers log them and leave the cache untouched.
pub fn fetch_update_info(
    client: &dyn HttpClient,
    group: &str,
    artifact: &str,
    now_ms: u64,
) -> KResult<UpdateInfo> {
    let versions = klibs::package_versions(client, group, artifact)?;
    Ok(update_info_from_versions(&versions, now_ms))
}

/// Distinct modules that need a network lookup for `refs`. With `force`
/// every referenced module is checked; otherwise fresh cache entries are
/// skipped.
pub fn modules_to_fetch(
    refs: &[VersionRef],
    cache: &UpdateCache,
    force: bool,
    now_ms: u64,
) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for r in refs {
        let Some(module) = r.module.as_deref() else {
            continue;
        };
        let Some((group, artifact)) = module.split_once(':') else {
            continue;
        };
        let stale = cache.get(module).is_none_or(|e| !cache_is_fresh(e, now_ms));
        if (force || stale) && !out.iter().any(|(g, a)| g == group && a == artifact) {
            out.push((group.to_string(), artifact.to_string()));
        }
    }
    out
}

/// Sequentially fetches `modules` (one request at a time: the versions
/// endpoint takes ~6 s), reporting progress and renewing the task budget.
/// Individual failures are logged and skipped without caching anything.
pub fn fetch_modules(
    cache: &mut UpdateCache,
    modules: &[(String, String)],
    client: &dyn HttpClient,
    now_ms: u64,
    task: Option<&host::Task>,
) -> usize {
    let mut updated = 0usize;
    for (group, artifact) in modules {
        if task.is_some_and(|t| t.is_cancelled()) {
            break;
        }
        if let Some(t) = task {
            t.report(0, None, Some(&format!("Checking {group}:{artifact}…")));
        }
        match fetch_update_info(client, group, artifact, now_ms) {
            Ok(info) => {
                cache.insert(format!("{group}:{artifact}"), info);
                updated += 1;
            }
            Err(klibs::KlibsError::Cancelled) => break,
            Err(e) => {
                eprintln!("[kc-outdated] failed to check {group}:{artifact}: {e}");
            }
        }
        if let Some(t) = task {
            t.report(0, None, Some(&format!("Checked {group}:{artifact}")));
        }
    }
    updated
}

// --------------------------------------------------------------- scanning ---

/// Builds the per-project snapshot for one scan: only the distinct modules
/// referenced by the scanned files (`all_refs` entries with a resolved
/// `module`) that exist in the merged `cache` — fresh hits, stale hits and
/// entries fetched during this scan alike. Unreferenced global entries
/// (e.g. another project's libraries) never enter the snapshot.
pub fn project_snapshot(all_refs: &[VersionRef], cache: &UpdateCache) -> UpdateCache {
    let mut snapshot = UpdateCache::new();
    for r in all_refs {
        let Some(module) = r.module.as_deref() else {
            continue;
        };
        if let Some(info) = cache.get(module) {
            snapshot.insert(module.to_string(), info.clone());
        }
    }
    snapshot
}

/// Scans `files` with the given texts, refreshing stale (or, with `force`,
/// all) module versions through `client`, and returns the outdated count.
/// Starts a cancellable or background non-cancellable task only when at
/// least one module needs a network lookup. With a `project_root`, saves a
/// per-project snapshot of exactly the referenced modules (including cache
/// hits) whenever at least one config file was scanned — even when every
/// module was a fresh cache hit and nothing was fetched.
pub fn check_files(
    files: &[(String, String)],
    client: &dyn HttpClient,
    force: bool,
    cancellable: bool,
    now_ms: u64,
    read: &dyn Fn(&str) -> Option<String>,
    project_root: Option<&str>,
) -> ScanSummary {
    let mut cache = load_cache();
    let mut per_file: Vec<(String, Vec<VersionRef>)> = Vec::new();
    let mut files_scanned = 0usize;
    // Memoize catalog TOML reads across files so a project scan with many
    // modules reads each catalog file once (500 ms per-call budget).
    let memo: std::cell::RefCell<BTreeMap<String, Option<String>>> =
        std::cell::RefCell::new(BTreeMap::new());
    let read_cached = |p: &str| -> Option<String> {
        if let Some(text) = files
            .iter()
            .find(|(path, _)| path == p)
            .map(|(_, text)| text.clone())
        {
            return Some(text);
        }
        let cached = memo.borrow().get(p).cloned();
        if let Some(hit) = cached {
            return hit;
        }
        let value = read(p);
        memo.borrow_mut().insert(p.to_string(), value.clone());
        value
    };
    for (path, text) in files {
        if config_kind(path).is_none() {
            continue;
        }
        files_scanned += 1;
        let refs = extract_refs_for_path(path, text, &read_cached);
        per_file.push((path.clone(), refs));
    }
    let all_refs: Vec<VersionRef> = per_file
        .iter()
        .flat_map(|(_, refs)| refs.iter().cloned())
        .collect();
    let modules = modules_to_fetch(&all_refs, &cache, force, now_ms);
    let mut modules_updated = 0usize;
    let mut cache_saved = false;
    if !modules.is_empty() {
        let task = host::begin_task(TASK_TITLE, cancellable);
        modules_updated = fetch_modules(&mut cache, &modules, client, now_ms, Some(&task));
        if modules_updated > 0 {
            cache_saved = save_cache(&cache);
        }
    }
    // Per-project bucket for the MCP channel: whenever this scan covered at
    // least one config file, save the snapshot of the referenced modules
    // (new fetches and cache hits alike). Even a cache-hit-only scan or an
    // empty-refs scan rewrites the bucket, replacing any stale bucket left
    // by older plugin versions. The global cache above keeps its own rules.
    if files_scanned > 0
        && let Some(root) = project_root
    {
        let snapshot = project_snapshot(&all_refs, &cache);
        save_project_cache(root, &snapshot);
    }
    let mut outdated = 0usize;
    let mut outdated_items: Vec<(String, String)> = Vec::new();
    for (path, refs) in &per_file {
        let found = outdated_refs(refs, &cache);
        let n = found.len();
        outdated += n;
        for (r, latest) in found {
            let module = r.module.unwrap_or_else(|| r.label.clone());
            if !outdated_items.iter().any(|(m, _)| m == &module) {
                outdated_items.push((module, latest));
            }
        }
        eprintln!(
            "[kc-outdated] scan file={path} refs={} modules={} outdated={n}",
            refs.len(),
            refs.iter().filter(|r| r.module.is_some()).count()
        );
    }
    eprintln!(
        "[kc-outdated] scan done files={files_scanned} refs={} outdated={outdated} modules_checked={} modules_updated={modules_updated} cache_saved={cache_saved}",
        all_refs.len(),
        modules.len()
    );
    ScanSummary {
        outdated,
        outdated_items,
        files_scanned,
        modules_checked: modules.len(),
        modules_updated,
    }
}

/// Automatic channel: check the uncached/expired modules of one config file
/// (no status bar change, failures silent). Sends one summary notification
/// only when the scan has newly outdated modules not yet reminded in this
/// process; repeated opens of the same outdated file stay quiet.
pub fn auto_check_file(project: &Project, path: &str, notify_state: &mut NotifyState) {
    if config_kind(path).is_none() {
        return;
    }
    let Ok(text) = project.read_file(path) else {
        return;
    };
    let read = |p: &str| project.read_file(p).ok();
    let refs = extract_refs_for_path(path, &text, &read);
    if refs.is_empty() {
        return;
    }
    let path = path.replace('\\', "/");
    let files = vec![(path, text)];
    let client = klibs::NetClient {
        timeout_ms: REQUEST_TIMEOUT_MS,
    };
    let project_root = project.root().ok().map(|r| normalize_root(&r));
    let summary = check_files(
        &files,
        &client,
        false,
        false,
        unix_ms().unwrap_or(0),
        &read,
        project_root.as_deref(),
    );
    if notify_state.should_notify_auto(&summary.outdated_items) {
        let body = format_outdated_notification(summary.outdated, &summary.outdated_items);
        eprintln!(
            "[kc-outdated] notify kind=auto outdated={} modules={}",
            summary.outdated,
            summary.outdated_items.len()
        );
        host::notify(NotificationLevel::Info, NOTIFICATION_TITLE, &body);
    }
    refresh_hints_after_scan(&project, summary.modules_updated);
}

/// Asks the host to recompute this plugin's inlay hints again (API 1.27) in
/// every open editor of the declared languages (path `None`). The host
/// debounces the requests, so one call per completed scan is cheap. Only
/// fires when the scan actually updated the version cache (`updated > 0`):
/// with no cache change the cached hints are already correct. Best effort:
/// errors are logged, never surfaced.
fn refresh_hints_after_scan(project: &Project, updated: usize) {
    if updated == 0 {
        return;
    }
    match project.refresh_inlay_hints(None) {
        Ok(()) => eprintln!("[kc-outdated] inlay hint refresh requested after cache update"),
        Err(e) => eprintln!("[kc-outdated] inlay hint refresh failed: {e}"),
    }
}

/// Publishes the project scan result in the status bar (keeping the click
/// command so the item stays clickable).
pub fn publish_status(outdated: usize) {
    let (text, tooltip) = if outdated > 0 {
        (
            format!("⚠ {outdated}"),
            format!("Kotlin Toolchain: {outdated} outdated dependencies — click to scan again"),
        )
    } else {
        (
            STATUS_NEUTRAL_TEXT.to_string(),
            STATUS_NEUTRAL_TOOLTIP.to_string(),
        )
    };
    host::set_status_item(
        STATUS_ITEM_ID,
        &StatusItem {
            text,
            tooltip: Some(tooltip),
            command: Some(COMMAND_CHECK_ALL_ID.to_string()),
        },
    );
}

fn project_update_files(project: &Project) -> Vec<(String, String)> {
    let mut paths: Vec<String> = Vec::new();
    for glob in ["**/module.yaml", "**/libs.versions.toml"] {
        if let Ok(found) = project.find_files(glob, 500) {
            for p in found {
                let p = p.replace('\\', "/");
                if config_kind(&p).is_some() && !paths.contains(&p) {
                    paths.push(p);
                }
            }
        }
    }
    if let Ok(root) = project.root() {
        let root = root.replace('\\', "/");
        let root = root.trim_end_matches('/');
        for name in ["module.yaml", "libs.versions.toml"] {
            let p = format!("{root}/{name}");
            if !paths.contains(&p) && project.read_file(&p).is_ok() {
                paths.push(p);
            }
        }
    }
    paths.sort();
    paths
        .into_iter()
        .filter_map(|p| project.read_file(&p).ok().map(|text| (p, text)))
        .collect()
}

/// `kt-check-updates` / `kt-check-updates-all` implementation. Forced
/// refresh (bypasses the TTL):
/// - `always_project` or arg `project`: scan the whole project;
/// - an `arg` naming a config file, else the focused config editor: that file;
/// - otherwise: the whole project.
///
/// Manual/status-bar channel: always notifies once per scan (summary with the
/// outdated modules, or a confirmation when everything is up to date) and
/// records shown modules in `notify_state`.
pub fn check_updates_command(
    ctx: &Invocation,
    arg: Option<&str>,
    always_project: bool,
    update_status: bool,
    notify_state: &mut NotifyState,
) -> Result<Option<String>, Error> {
    let project = ctx
        .project()
        .ok_or("kt-check-updates needs an open project window")?;
    let arg = arg.map(str::trim).filter(|s| !s.is_empty());
    let mut project_scope = always_project || arg == Some("project");
    let mut explicit_path: Option<String> = None;
    if !project_scope {
        if let Some(a) = arg.filter(|a| config_kind(a).is_some()) {
            explicit_path = Some(a.replace('\\', "/"));
        } else if let Some(f) = ctx
            .editor()
            .map(|e| e.path().replace('\\', "/"))
            .filter(|p| config_kind(p).is_some())
        {
            explicit_path = Some(f);
        } else {
            project_scope = true;
        }
    }
    let files: Vec<(String, String)> = if project_scope {
        project_update_files(&project)
    } else {
        explicit_path
            .and_then(|p| project.read_file(&p).ok().map(|text| (p, text)))
            .into_iter()
            .collect()
    };
    let client = klibs::NetClient {
        timeout_ms: REQUEST_TIMEOUT_MS,
    };
    let read = |p: &str| project.read_file(p).ok();
    let project_root = project.root().ok().map(|r| normalize_root(&r));
    let summary = check_files(
        &files,
        &client,
        true,
        true,
        unix_ms().unwrap_or(0),
        &read,
        project_root.as_deref(),
    );
    if update_status {
        publish_status(summary.outdated);
    }
    refresh_hints_after_scan(&project, summary.modules_updated);
    let message = if summary.files_scanned == 0 {
        "No Kotlin Toolchain dependency files found in this project".to_string()
    } else if summary.outdated == 0 {
        "All dependencies are up to date".to_string()
    } else {
        format_outdated_notification(summary.outdated, &summary.outdated_items)
    };
    if summary.outdated > 0 {
        notify_state.record_notified(&summary.outdated_items);
    }
    host::notify(NotificationLevel::Info, NOTIFICATION_TITLE, &message);
    eprintln!(
        "[kc-outdated] notify kind=manual outdated={} modules={} files={}",
        summary.outdated,
        summary.outdated_items.len(),
        summary.files_scanned
    );
    Ok(Some(message))
}

// ------------------------------------------------------- upgrade/edit API ---

/// Applies non-overlapping edits from the bottom of the file up so earlier
/// positions stay valid.
pub fn apply_version_edits(text: &str, edits: &[TextEdit]) -> String {
    let mut sorted: Vec<&TextEdit> = edits.iter().collect();
    sorted.sort_by(|a, b| {
        (b.range.start.line, b.range.start.character)
            .cmp(&(a.range.start.line, a.range.start.character))
    });
    let mut out = text.to_string();
    for edit in sorted {
        out = klibs::apply_text_edit(&out, edit);
    }
    out
}

fn upgrade_edit(r: &VersionRef, latest: &str) -> TextEdit {
    TextEdit {
        range: Range::new(
            Position::new(r.line, r.version_start),
            Position::new(r.line, r.version_end),
        ),
        text: latest.to_string(),
    }
}

fn push_edit(edits_by_path: &mut Vec<(String, Vec<TextEdit>)>, path: &str, edit: TextEdit) {
    match edits_by_path.iter_mut().find(|(p, _)| p == path) {
        Some((_, edits)) => edits.push(edit),
        None => edits_by_path.push((path.to_string(), vec![edit])),
    }
}

/// Confirmation body for a batch upgrade that edits `libs.versions.toml`
/// version keys: lists every key with its new version and warns that all
/// modules referencing a key are affected.
pub fn catalog_upgrade_confirm_body(upgrades: &[(String, String)], toml_path: &str) -> String {
    let file_name = toml_path.rsplit('/').next().unwrap_or(toml_path);
    let mut body = format!(
        "The following version keys in {file_name} will be updated. All modules that reference a key will use the new version:"
    );
    for (key, latest) in upgrades {
        body.push_str(&format!("\n  {key} → {latest}"));
    }
    body.push_str("\n\nCancel leaves every file unchanged.");
    body
}

/// `kt-upgrade-dependencies`: rewrites every outdated occurrence in the
/// target file (arg path or focused `module.yaml` / `libs.versions.toml`)
/// to its cached latest stable version and writes the files back. Catalog
/// references in `module.yaml` edit the matching `libs.versions.toml`
/// `[versions]` entries; because such an edit affects every module that
/// references the key, the command asks for confirmation first and writes
/// nothing when the dialog is cancelled.
pub fn upgrade_command(ctx: &Invocation, arg: Option<&str>) -> Result<Option<String>, Error> {
    let project = ctx
        .project()
        .ok_or("kt-upgrade-dependencies needs an open project window")?;
    let target = arg
        .map(str::trim)
        .filter(|a| !a.is_empty() && config_kind(a).is_some())
        .map(|a| a.replace('\\', "/"))
        .or_else(|| {
            ctx.editor()
                .map(|e| e.path().replace('\\', "/"))
                .filter(|p| config_kind(p).is_some())
        });
    let Some(path) = target else {
        let message = "Open module.yaml or libs.versions.toml to upgrade its outdated dependencies";
        host::notify(NotificationLevel::Info, "Kotlin Toolchain", message);
        return Ok(None);
    };
    let Ok(text) = project.read_file(&path) else {
        let message = format!("Cannot read {path}");
        host::notify(NotificationLevel::Warning, "Kotlin Toolchain", &message);
        return Ok(None);
    };
    let Some(kind) = config_kind(&path) else {
        return Ok(None);
    };
    let read = |p: &str| project.read_file(p).ok();
    let refs = extract_refs_for_path(&path, &text, &read);
    let cache = load_cache();
    let outdated = outdated_refs(&refs, &cache);
    if outdated.is_empty() {
        let message = format!("No outdated dependencies to upgrade in {path}");
        host::notify(NotificationLevel::Info, "Kotlin Toolchain", &message);
        return Ok(Some(message));
    }
    // Group edits per target file. Several module.yaml references can share
    // one `[versions]` entry; emit its edit once.
    let mut edits_by_path: Vec<(String, Vec<TextEdit>)> = Vec::new();
    let mut catalog_upgrades: Vec<(String, String)> = Vec::new();
    let mut seen_catalog_targets: Vec<(String, u32, u32, u32)> = Vec::new();
    let mut confirm_target = String::new();
    for (r, latest) in &outdated {
        if let Some(target) = &r.catalog {
            let ident = (
                target.path.clone(),
                target.line,
                target.version_start,
                target.version_end,
            );
            if seen_catalog_targets.contains(&ident) {
                continue;
            }
            seen_catalog_targets.push(ident);
            if confirm_target.is_empty() {
                confirm_target = target.path.clone();
            }
            if !catalog_upgrades
                .iter()
                .any(|(key, _)| key == &target.version_key)
            {
                catalog_upgrades.push((target.version_key.clone(), latest.clone()));
            }
            push_edit(
                &mut edits_by_path,
                &target.path,
                TextEdit {
                    range: Range::new(
                        Position::new(target.line, target.version_start),
                        Position::new(target.line, target.version_end),
                    ),
                    text: latest.clone(),
                },
            );
        } else {
            push_edit(&mut edits_by_path, &path, upgrade_edit(r, latest));
        }
    }
    if kind == ConfigKind::ModuleYaml && !catalog_upgrades.is_empty() {
        let body = catalog_upgrade_confirm_body(&catalog_upgrades, &confirm_target);
        match host::confirm("Upgrade outdated dependencies", &body) {
            Ok(true) => {}
            Ok(false) => {
                eprintln!("[kc-outdated] upgrade cancelled path={path}");
                return Ok(None);
            }
            Err(e) => {
                eprintln!("[kc-outdated] upgrade confirm failed path={path}: {e}");
                return Ok(None);
            }
        }
    }
    // Read and compute every rewritten text before writing anything, so a
    // read failure leaves all files unchanged.
    let mut rewritten: Vec<(String, String)> = Vec::new();
    for (file_path, edits) in &edits_by_path {
        let file_text = if file_path == &path {
            text.clone()
        } else {
            match project.read_file(file_path) {
                Ok(file_text) => file_text,
                Err(e) => {
                    let message = format!("Cannot read {file_path}: {e}");
                    host::notify(NotificationLevel::Warning, "Kotlin Toolchain", &message);
                    return Ok(None);
                }
            }
        };
        rewritten.push((file_path.clone(), apply_version_edits(&file_text, edits)));
    }
    for (file_path, new_text) in &rewritten {
        if let Err(e) = project.write_file(file_path, new_text) {
            let message = format!("Could not write {file_path}: {e}");
            host::notify(NotificationLevel::Warning, "Kotlin Toolchain", &message);
            return Ok(None);
        }
    }
    let message = format!(
        "Upgraded {} outdated dependencies in {path}",
        outdated.len()
    );
    host::notify(NotificationLevel::Info, "Kotlin Toolchain", &message);
    Ok(Some(message))
}

// ---------------------------------------------------- code actions/hints ---

fn upgrade_action(path: &str, line: u32, start: u32, end: u32, latest: &str) -> CodeAction {
    CodeAction {
        title: format!("Upgrade to {latest}"),
        kind: Some("quickfix".into()),
        preferred: false,
        edits: vec![(
            path.to_string(),
            vec![TextEdit {
                range: Range::new(Position::new(line, start), Position::new(line, end)),
                text: latest.to_string(),
            }],
        )],
        data: None,
    }
}

fn line_bounds(selection: Range) -> (u32, u32) {
    if selection.start.line <= selection.end.line {
        (selection.start.line, selection.end.line)
    } else {
        (selection.end.line, selection.start.line)
    }
}

fn actions_for_outdated<I>(path: &str, outdated: I) -> Vec<CodeAction>
where
    I: IntoIterator<Item = (VersionRef, String)>,
{
    let mut out: Vec<CodeAction> = Vec::new();
    for (r, latest) in outdated {
        let action = if let Some(target) = &r.catalog {
            upgrade_action(
                &target.path,
                target.line,
                target.version_start,
                target.version_end,
                &latest,
            )
        } else {
            upgrade_action(path, r.line, r.version_start, r.version_end, &latest)
        };
        if !out.contains(&action) {
            out.push(action);
        }
    }
    out
}

fn upgrade_actions_for(path: &str, refs: &[VersionRef], selection: Range) -> Vec<CodeAction> {
    let cache = load_cache();
    let (lo, hi) = line_bounds(selection);
    let matching = outdated_refs(refs, &cache)
        .into_iter()
        .filter(|(r, _)| r.line >= lo && r.line <= hi);
    actions_for_outdated(path, matching)
}

/// Code actions for `module.yaml`: one `Upgrade to x.y.z` per outdated GAV or
/// catalog reference on the cursor line. Catalog references carry a
/// cross-file edit targeting the `[versions]` entry in `libs.versions.toml`.
pub fn code_actions_for_module(
    path: &str,
    text: &str,
    selection: Range,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<CodeAction> {
    if config_kind(path) != Some(ConfigKind::ModuleYaml) {
        return Vec::new();
    }
    let literal_refs = module_refs(text);
    let literal_n = literal_refs.len();
    let catalog_refs = module_catalog_refs(path, text, read);
    let catalog_n = catalog_refs.len();
    let mut refs = literal_refs;
    refs.extend(catalog_refs);
    let cache = load_cache();
    let (lo, hi) = line_bounds(selection);
    let outdated = outdated_refs(&refs, &cache);
    let outdated_n = outdated.len();
    let filtered: Vec<(VersionRef, String)> = outdated
        .into_iter()
        .filter(|(r, _)| r.line >= lo && r.line <= hi)
        .collect();
    let filtered_n = filtered.len();
    let actions = actions_for_outdated(path, filtered);
    eprintln!(
        "[kc-outdated] code_action path={path} sel={lo}..{hi} refs={} literal={literal_n} catalog={catalog_n} outdated={outdated_n} filtered={filtered_n} actions={}",
        refs.len(),
        actions.len()
    );
    actions
}

/// Code actions for `libs.versions.toml`: one `Upgrade to x.y.z` per outdated
/// `[versions]` entry on the cursor line.
pub fn code_actions_for_toml(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    if config_kind(path) != Some(ConfigKind::LibsToml) {
        return Vec::new();
    }
    upgrade_actions_for(path, &toml_refs(text), selection)
}

fn hints_for_refs(refs: &[VersionRef], cache: &UpdateCache) -> Vec<InlayHint> {
    outdated_refs(refs, cache)
        .into_iter()
        .map(|(r, latest)| {
            let module = r.module.unwrap_or_else(|| r.label.clone());
            InlayHint::new(Position::new(r.line, r.hint_col), format!("↑ {latest}"))
                .kind(InlayKind::Other)
                .tooltip(format!(
                    "Latest stable version of {module}: {latest} — Alt+Enter to upgrade"
                ))
                .padding_left()
        })
        .collect()
}

/// Cached inline hints for `module.yaml` (never fetches).
#[cfg(test)]
pub fn cached_module_hints(text: &str) -> Vec<InlayHint> {
    let cache = load_cache();
    hints_for_refs(&module_refs(text), &cache)
}

/// Cached inline hints for `libs.versions.toml` (never fetches).
#[cfg(test)]
pub fn cached_toml_hints(text: &str) -> Vec<InlayHint> {
    let cache = load_cache();
    hints_for_refs(&toml_refs(text), &cache)
}

/// Inlay provider entry with the `[kc-outdated]` diagnostics line: path,
/// config kind, cached entries, parsed refs and produced hints.
pub fn cached_hints_for(
    path: &str,
    kind: ConfigKind,
    text: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<InlayHint> {
    let cache = load_cache();
    let refs = match kind {
        ConfigKind::ModuleYaml => {
            let mut refs = module_refs(text);
            refs.extend(module_catalog_refs(path, text, read));
            refs
        }
        ConfigKind::LibsToml => toml_refs(text),
    };
    let hints = hints_for_refs(&refs, &cache);
    let kind_name = match kind {
        ConfigKind::LibsToml => "libs.versions.toml",
        ConfigKind::ModuleYaml => "module.yaml",
    };
    eprintln!(
        "[kc-outdated] inlay path={path} kind={kind_name} cache={} refs={} modules={} hints={}",
        cache.len(),
        refs.len(),
        refs.iter().filter(|r| r.module.is_some()).count(),
        hints.len()
    );
    hints
}

/// Pure hint builder used by tests (the cached entry points share
/// [`hints_for_refs`]).
#[cfg(test)]
pub fn module_hints_with_cache(text: &str, cache: &UpdateCache) -> Vec<InlayHint> {
    hints_for_refs(&module_refs(text), cache)
}

/// Pure TOML hint builder used by tests.
#[cfg(test)]
pub fn toml_hints_with_cache(text: &str, cache: &UpdateCache) -> Vec<InlayHint> {
    hints_for_refs(&toml_refs(text), cache)
}

// ----------------------------------------------------------------- tests ---

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::HttpResponse;
    use openidea_plugin::mock::MockHost;
    use std::cell::RefCell;

    fn versions_json(entries: &[(&str, Option<i64>)]) -> String {
        let items: Vec<serde_json::Value> = entries
            .iter()
            .enumerate()
            .map(|(i, (v, released))| {
                serde_json::json!({
                    "id": i,
                    "groupId": "g",
                    "artifactId": "a",
                    "version": v,
                    "releasedAtMillis": released,
                    "targetGroups": {"JVM": ["17"]}
                })
            })
            .collect();
        serde_json::to_string(&items).expect("serializes")
    }

    fn info(latest: Option<&str>, checked_at_ms: u64) -> UpdateInfo {
        UpdateInfo {
            latest_stable: latest.map(str::to_string),
            released_at_millis: Some(123),
            checked_at_ms,
        }
    }

    fn cache_with(module: &str, latest: &str) -> UpdateCache {
        let mut cache = UpdateCache::new();
        cache.insert(module.to_string(), info(Some(latest), 100));
        cache
    }

    fn fresh_cache_with(module: &str, latest: &str) -> UpdateCache {
        let mut cache = UpdateCache::new();
        cache.insert(
            module.to_string(),
            info(Some(latest), unix_ms().unwrap_or(0)),
        );
        cache
    }

    fn read_map(entries: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: BTreeMap<String, String> = entries
            .iter()
            .map(|(path, text)| (path.to_string(), text.to_string()))
            .collect();
        move |path: &str| map.get(path).cloned()
    }

    const CATALOG_TOML: &str = "[versions]\nokio = \"3.9.0\"\nandroidx-activity = \"1.9.0\"\nunused = \"1.0.0\"\n\n[libraries]\nokio = { module = \"com.squareup.okio:okio\", version.ref = \"okio\" }\nandroidx-activity-compose = { group = \"androidx.activity\", name = \"activity-compose\", version.ref = \"androidx-activity\" }\nliteral = \"com.example:literal:1.0\"\nbad = { module = \"com.example:bad\", version = \"1.0\" }\n\n[libraries.sub]\nmodule = \"com.example:sub\"\nversion.ref = \"okio\"\n";

    #[derive(Clone)]
    enum Recorded {
        Ok(String),
        Err(klibs::KlibsError),
    }

    struct FakeClient {
        urls: RefCell<Vec<String>>,
        responses: BTreeMap<String, Recorded>,
    }

    impl FakeClient {
        fn new() -> Self {
            Self {
                urls: RefCell::new(Vec::new()),
                responses: BTreeMap::new(),
            }
        }

        fn versions(&mut self, group: &str, artifact: &str, body: String) {
            self.responses.insert(
                format!("/package/{group}/{artifact}/versions"),
                Recorded::Ok(body),
            );
        }

        fn fail(&mut self, group: &str, artifact: &str, err: klibs::KlibsError) {
            self.responses.insert(
                format!("/package/{group}/{artifact}/versions"),
                Recorded::Err(err),
            );
        }
    }

    impl HttpClient for FakeClient {
        fn request(
            &self,
            _method: &str,
            url: &str,
            _body: Option<&str>,
        ) -> KResult<klibs::RawResponse> {
            let path = url.strip_prefix(klibs::API_BASE).unwrap_or(url);
            self.urls.borrow_mut().push(path.to_string());
            match self.responses.get(path) {
                Some(Recorded::Ok(body)) => Ok(klibs::RawResponse {
                    status: 200,
                    body: body.as_bytes().to_vec(),
                }),
                Some(Recorded::Err(e)) => Err(e.clone()),
                None => Err(klibs::KlibsError::Http {
                    status: 404,
                    detail: "not found".into(),
                }),
            }
        }
    }

    #[test]
    fn cache_ttl_is_fresh_inside_window_and_stale_after() {
        let entry = info(Some("2.0.0"), 1_000);
        assert!(cache_is_fresh(&entry, 1_000));
        assert!(cache_is_fresh(&entry, 1_000 + CACHE_TTL_MS));
        assert!(!cache_is_fresh(&entry, 1_000 + CACHE_TTL_MS + 1));
        // Future timestamps (clock skew) count as fresh.
        assert!(cache_is_fresh(&entry, 500));
    }

    #[test]
    fn format_outdated_notification_lists_up_to_three_modules() {
        let items = vec![
            ("com.squareup.okio:okio".to_string(), "3.19.0".to_string()),
            (
                "io.coil-kt.coil3:coil-compose".to_string(),
                "3.7.0".to_string(),
            ),
            (
                "org.jetbrains.kotlinx:kotlinx-datetime".to_string(),
                "0.9.1".to_string(),
            ),
            ("g:fourth".to_string(), "4.0.0".to_string()),
        ];
        assert_eq!(
            format_outdated_notification(3, &items[..3]),
            "3 outdated dependencies: com.squareup.okio:okio (↑3.19.0), io.coil-kt.coil3:coil-compose (↑3.7.0), org.jetbrains.kotlinx:kotlinx-datetime (↑0.9.1)"
        );
        assert_eq!(
            format_outdated_notification(4, &items),
            "4 outdated dependencies: com.squareup.okio:okio (↑3.19.0), io.coil-kt.coil3:coil-compose (↑3.7.0), org.jetbrains.kotlinx:kotlinx-datetime (↑0.9.1), …"
        );
        assert_eq!(
            format_outdated_notification(1, &items[..1]),
            "1 outdated dependency: com.squareup.okio:okio (↑3.19.0)"
        );
        assert_eq!(
            format_outdated_notification(0, &[]),
            "0 outdated dependencies"
        );
    }

    #[test]
    fn auto_notify_state_notifies_first_then_only_new_modules() {
        let mut state = NotifyState::default();
        assert!(!state.should_notify_auto(&[]));
        let a = vec![("g:a".to_string(), "2.0.0".to_string())];
        let ab = vec![
            ("g:a".to_string(), "2.0.0".to_string()),
            ("g:b".to_string(), "3.0.0".to_string()),
        ];
        assert!(state.should_notify_auto(&a), "first 0 -> N notifies");
        assert!(!state.should_notify_auto(&a), "repeat stays quiet");
        assert!(state.should_notify_auto(&ab), "new module notifies");
        assert!(!state.should_notify_auto(&ab));
        assert!(
            !state.should_notify_auto(&a),
            "already-reminded module stays quiet"
        );
        let mut manual_state = NotifyState::default();
        manual_state.record_notified(&a);
        assert!(
            !manual_state.should_notify_auto(&a),
            "manual reminder suppresses the automatic one"
        );
    }

    #[test]
    fn version_rule_skips_prerelease_equal_and_newer() {
        let entry = info(Some("1.2.4"), 0);
        assert_eq!(outdated_latest(&entry, "1.2.3").as_deref(), Some("1.2.4"));
        assert_eq!(outdated_latest(&entry, "1.2.3"), Some("1.2.4".to_string()));
        // Equal → no hint.
        assert_eq!(outdated_latest(&entry, "1.2.4"), None);
        // Newer than latest stable → no hint.
        assert_eq!(outdated_latest(&entry, "2.0.0"), None);
        // Current is a pre-release → no hint.
        assert_eq!(outdated_latest(&entry, "1.2.5-rc1"), None);
        assert_eq!(outdated_latest(&entry, "1.2.4-beta1"), None);
        // Multi-digit comparison.
        let ten = info(Some("1.10.0"), 0);
        assert_eq!(outdated_latest(&ten, "1.9.0"), Some("1.10.0".to_string()));
        // No stable release known → no hint.
        assert_eq!(outdated_latest(&info(None, 0), "1.0.0"), None);
        // Latest must also be stable (defensive).
        let pre_latest = info(Some("2.0.0-rc1"), 0);
        assert_eq!(outdated_latest(&pre_latest, "1.0.0"), None);
    }

    #[test]
    fn latest_stable_of_uses_first_stable_entry_and_release_time() {
        let versions: Vec<PackageOverview> = vec![
            PackageOverview {
                version: Some("3.3.5-rc1".into()),
                released_at_millis: Some(10),
                ..Default::default()
            },
            PackageOverview {
                version: Some("3.2.5".into()),
                released_at_millis: Some(20),
                ..Default::default()
            },
            PackageOverview {
                version: Some("3.3.5".into()),
                released_at_millis: Some(30),
                ..Default::default()
            },
        ];
        assert_eq!(
            latest_stable_of(&versions),
            Some(("3.2.5".to_string(), Some(20)))
        );
        let only_pre = vec![PackageOverview {
            version: Some("1.0.0-beta1".into()),
            released_at_millis: Some(1),
            ..Default::default()
        }];
        assert_eq!(latest_stable_of(&only_pre), None);
    }

    #[test]
    fn parses_module_literal_gavs_with_spans_and_skips_other_forms() {
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.5\n  - \"com.example:quoted:1.0.0\" # note\n  - org.jetbrains.kotlin:kotlin-test:2.0.0:\n    exported: true\n  - com.example:inline:1.1.0: {exported: true}\n  - $libs.ktor\n  - $catalog.other\n  - //shared\n  - io.ktor:no-version\ntest-dependencies:\n  - junit:junit:4.13.2\n";
        let refs = module_refs(text);
        assert_eq!(
            refs.iter().map(|r| r.label.as_str()).collect::<Vec<_>>(),
            vec![
                "io.ktor:ktor-client-core:3.2.5",
                "com.example:quoted:1.0.0",
                "org.jetbrains.kotlin:kotlin-test:2.0.0",
                "com.example:inline:1.1.0",
                "junit:junit:4.13.2",
            ]
        );
        let first = &refs[0];
        assert_eq!(first.line, 2);
        assert_eq!(first.module.as_deref(), Some("io.ktor:ktor-client-core"));
        assert_eq!(first.current, "3.2.5");
        let line = text.lines().nth(2).unwrap();
        let vstart = line.find("3.2.5").unwrap();
        assert_eq!(
            first.version_start,
            line[..vstart].encode_utf16().count() as u32
        );
        assert_eq!(first.version_end, first.version_start + 5);
        let quoted = &refs[1];
        let qline = text.lines().nth(3).unwrap();
        let qv = qline.find("1.0.0").unwrap();
        assert_eq!(
            quoted.version_start,
            qline[..qv].encode_utf16().count() as u32
        );
        assert_eq!(quoted.version_end, quoted.version_start + 5);
        // Flow list form.
        let flow = module_refs("dependencies: [g:a:1.0, b:c:2.0]\n");
        assert_eq!(flow.len(), 2);
        assert_eq!(flow[1].current, "2.0");
    }

    #[test]
    fn parses_toml_versions_and_resolves_library_modules() {
        let text = "# header\n[versions]\nunused = \"1.0.0\"\nt = \"2.0.0\" # comment\n\n[libraries.table]\nmodule = \"com.example:table\"\nversion.ref = \"t\"\n\n[libraries]\nktor = { module = \"io.ktor:ktor-client-core\", version.ref = \"ktor\" }\n";
        let refs = toml_refs(text);
        let keys: Vec<&str> = refs.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(keys, vec!["unused", "t"]);
        assert_eq!(refs[0].module, None);
        assert_eq!(refs[1].module.as_deref(), Some("com.example:table"));
        assert_eq!(refs[1].current, "2.0.0");
        let line = text.lines().find(|l| l.starts_with("t = ")).unwrap();
        let v = line.find("2.0.0").unwrap();
        assert_eq!(
            refs[1].version_start,
            line[..v].encode_utf16().count() as u32
        );
        // Hint sits after the closing quote.
        assert_eq!(refs[1].hint_col, refs[1].version_end + 1);
        // `[versions]` entries without a `[libraries]` reference resolve to
        // None; a quoted `[versions]` key parses too.
        let quoted = toml_refs("[versions]\n\"q\" = '1.0.0'\n");
        assert_eq!(quoted.len(), 1);
        assert_eq!(quoted[0].label, "q");
        assert_eq!(quoted[0].current, "1.0.0");
        assert_eq!(quoted[0].module, None);
    }

    #[test]
    fn toml_library_hover_refs_cover_inline_and_subtable_coordinates() {
        let text = "[versions]\nokio = \"3.9.0\"\n\n[libraries]\nokio = { module = \"com.squareup.okio:okio\", version.ref = \"okio\" }\ngroup-lib = { group = \"g\", name = \"n\", version = \"1.2.0\" }\nother = { module = \"a:b\", version.ref = \"missing\" }\n\n[libraries.sub]\nmodule = \"com.example:sub\"\nversion.ref = \"okio\"\n";
        let refs = toml_library_hover_refs(text);
        assert_eq!(refs.len(), 5, "{refs:?}");
        // Inline module coordinate token (inside quotes).
        assert_eq!(refs[0].line, 4);
        assert_eq!(refs[0].module.as_deref(), Some("com.squareup.okio:okio"));
        assert_eq!(refs[0].current, "3.9.0");
        let line = text.lines().nth(4).unwrap();
        let start = line.find("com.squareup.okio:okio").unwrap();
        let start_col = line[..start].encode_utf16().count() as u32;
        assert_eq!(refs[0].version_start, start_col);
        assert_eq!(
            refs[0].version_end,
            start_col + "com.squareup.okio:okio".len() as u32
        );
        // group / name form yields one hover span per value.
        assert_eq!(refs[1].line, 5);
        assert_eq!(refs[1].module.as_deref(), Some("g:n"));
        assert_eq!(refs[1].current, "1.2.0");
        assert_eq!(refs[2].line, 5);
        assert_eq!(refs[2].module.as_deref(), Some("g:n"));
        let line5 = text.lines().nth(5).unwrap();
        let g = line5.find("\"g\"").unwrap() + 1;
        let n = line5.find("\"n\"").unwrap() + 1;
        assert_eq!(refs[1].version_start, g as u32);
        assert_eq!(refs[2].version_start, n as u32);
        // Unresolved version.ref still gives the module token (no version).
        assert_eq!(refs[3].line, 6);
        assert_eq!(refs[3].module.as_deref(), Some("a:b"));
        assert_eq!(refs[3].current, "");
        // `[libraries.<name>]` sub-table module line resolves through `[versions]`.
        assert_eq!(refs[4].line, 9);
        assert_eq!(refs[4].module.as_deref(), Some("com.example:sub"));
        assert_eq!(refs[4].current, "3.9.0");
        let line9 = text.lines().nth(9).unwrap();
        let m = line9.find("com.example:sub").unwrap();
        assert_eq!(
            refs[4].version_start,
            line9[..m].encode_utf16().count() as u32
        );
    }

    #[test]
    fn toml_refs_resolve_inline_libraries_in_same_file() {
        let text = "[versions]\nktor = \"3.2.5\"\nq = '1.0.0'\n\n[libraries]\nktor-core = { module = \"io.ktor:ktor-client-core\", version.ref = \"ktor\" }\nq-lib = { group = \"g\", name = \"n\", version = { ref = \"q\" } }\n\n[libraries.table]\nmodule = \"com.example:table\"\nversion.ref = \"q\"\n";
        let refs = toml_refs(text);
        assert_eq!(refs.len(), 2);
        let ktor = refs.iter().find(|r| r.label == "ktor").unwrap();
        assert_eq!(ktor.module.as_deref(), Some("io.ktor:ktor-client-core"));
        let q = refs.iter().find(|r| r.label == "q").unwrap();
        // First reference in file order wins (`q-lib` group/name form).
        assert_eq!(q.module.as_deref(), Some("g:n"));
    }

    #[test]
    fn upgrade_edits_replace_only_outdated_versions_and_preserve_layout() {
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.5\n  - com.example:up-to-date:2.0.0\n  - io.ktor:ktor-server-core:3.2.5\n";
        let refs = module_refs(text);
        let mut cache = cache_with("io.ktor:ktor-client-core", "3.3.0");
        cache.insert("com.example:up-to-date".into(), info(Some("2.0.0"), 100));
        cache.insert("io.ktor:ktor-server-core".into(), info(Some("3.3.0"), 100));
        let outdated = outdated_refs(&refs, &cache);
        assert_eq!(outdated.len(), 2);
        let edits: Vec<TextEdit> = outdated
            .iter()
            .map(|(r, latest)| upgrade_edit(r, latest))
            .collect();
        let out = apply_version_edits(text, &edits);
        assert_eq!(
            out,
            "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.3.0\n  - com.example:up-to-date:2.0.0\n  - io.ktor:ktor-server-core:3.3.0\n"
        );
    }

    #[test]
    fn toml_upgrade_edits_keep_quotes_and_comments() {
        let text = "[versions]\nktor = \"3.2.5\" # keep\njunit = '4.13.2'\nunused = \"1.0.0\"\n\n[libraries]\na = { module = \"io.ktor:ktor-client-core\", version.ref = \"ktor\" }\nb = { module = \"junit:junit\", version.ref = \"junit\" }\n";
        let refs = toml_refs(text);
        let mut cache = cache_with("io.ktor:ktor-client-core", "3.3.0");
        cache.insert("junit:junit".into(), info(Some("4.13.2"), 100));
        let outdated = outdated_refs(&refs, &cache);
        assert_eq!(outdated.len(), 1);
        let edit = upgrade_edit(&outdated[0].0, &outdated[0].1);
        let out = apply_version_edits(text, &[edit]);
        assert!(out.contains("ktor = \"3.3.0\" # keep"), "{out}");
        assert!(out.contains("junit = '4.13.2'"), "{out}");
        assert!(out.contains("unused = \"1.0.0\""), "{out}");
    }

    #[test]
    fn code_actions_carry_direct_edits_and_filter_by_cursor_line() {
        let mock = MockHost::install().with_capabilities(&["storage"]);
        save_cache(&cache_with("io.ktor:ktor-client-core", "3.3.0"));
        let text =
            "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.5\n  - g:b:1.0.0\n";
        let line2 = Range::new(Position::new(2, 0), Position::new(2, 0));
        let no_read = |_: &str| None;
        let actions = code_actions_for_module("/proj/module.yaml", text, line2, &no_read);
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].title, "Upgrade to 3.3.0");
        assert_eq!(actions[0].kind.as_deref(), Some("quickfix"));
        assert!(actions[0].data.is_none());
        assert_eq!(actions[0].edits.len(), 1);
        assert_eq!(actions[0].edits[0].0, "/proj/module.yaml");
        let edit = &actions[0].edits[0].1[0];
        assert_eq!(edit.text, "3.3.0");
        assert_eq!(edit.range.start.line, 2);
        // `  - io.ktor:ktor-client-core:` is 29 UTF-16 columns; version starts at 29.
        assert_eq!(edit.range.start.character, 29);
        assert_eq!(edit.range.end.character, 34);
        // Cursor on another line → no action.
        let line3 = Range::new(Position::new(3, 0), Position::new(3, 0));
        assert!(code_actions_for_module("/proj/module.yaml", text, line3, &no_read).is_empty());
        // Wrong file name → no action.
        assert!(code_actions_for_module("/proj/other.yaml", text, line2, &no_read).is_empty());

        let toml = "[versions]\nktor = \"3.2.5\"\n\n[libraries]\na = { module = \"io.ktor:ktor-client-core\", version.ref = \"ktor\" }\n";
        let line1 = Range::new(Position::new(1, 0), Position::new(1, 0));
        let actions = code_actions_for_toml("/proj/libs.versions.toml", toml, line1);
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].title, "Upgrade to 3.3.0");
        assert_eq!(actions[0].edits[0].0, "/proj/libs.versions.toml");
        let edit = &actions[0].edits[0].1[0];
        // `ktor = "` is 8 columns; the version starts at column 8.
        assert_eq!(edit.range.start, Position::new(1, 8));
        assert_eq!(edit.range.end, Position::new(1, 13));
        assert_eq!(edit.text, "3.3.0");
        let _ = mock;
    }

    #[test]
    fn inlay_hints_show_upgrade_on_outdated_lines_only() {
        let cache = cache_with("io.ktor:ktor-client-core", "3.3.0");
        let text = "dependencies:\n  - io.ktor:ktor-client-core:3.2.5\n  - g:unknown:1.0.0\n  - io.ktor:ktor-client-core:3.3.0\n  - io.ktor:ktor-client-core:3.4.0\n";
        let hints = module_hints_with_cache(text, &cache);
        assert_eq!(hints.len(), 1, "{hints:?}");
        assert_eq!(hints[0].label, "↑ 3.3.0");
        assert_eq!(hints[0].position.line, 1);
        assert_eq!(hints[0].position.character, 34);
        assert!(hints[0].padding_left);
        assert_eq!(hints[0].kind, InlayKind::Other);
        assert!(hints[0].tooltip.as_deref().unwrap().contains("3.3.0"));

        let toml = "[versions]\nktor = \"3.2.5\"\n\n[libraries]\na = { module = \"io.ktor:ktor-client-core\", version.ref = \"ktor\" }\n";
        let hints = toml_hints_with_cache(toml, &cache);
        assert_eq!(hints.len(), 1, "{hints:?}");
        assert_eq!(hints[0].label, "↑ 3.3.0");
        // Hint sits after the closing quote (column 14).
        assert_eq!(hints[0].position, Position::new(1, 14));
    }

    #[test]
    fn cached_hints_read_storage_and_never_fetch() {
        let mock = MockHost::install().with_capabilities(&["storage"]);
        save_cache(&cache_with("io.ktor:ktor-client-core", "3.3.0"));
        let text = "dependencies:\n  - io.ktor:ktor-client-core:3.2.5\n";
        let hints = cached_module_hints(text);
        assert_eq!(hints.len(), 1);
        assert_eq!(hints[0].label, "↑ 3.3.0");
        let toml = "[versions]\nktor = \"3.2.5\"\n\n[libraries]\na = { module = \"io.ktor:ktor-client-core\", version.ref = \"ktor\" }\n";
        assert_eq!(cached_toml_hints(toml).len(), 1);
        assert!(mock.requests().is_empty(), "hints never touch the network");
        assert!(mock.notifications().is_empty());
        assert!(mock.timers().is_empty());
        assert!(mock.tasks().is_empty());
    }

    #[test]
    fn modules_to_fetch_honors_ttl_and_force_and_dedupes() {
        let refs = module_refs("dependencies:\n  - g:a:1.0.0\n  - g:a:1.0.1\n  - g:b:1.0.0\n");
        let mut cache = cache_with("g:a", "2.0.0");
        cache.insert("g:b".into(), info(Some("2.0.0"), 100));
        let now = 100 + CACHE_TTL_MS;
        assert!(modules_to_fetch(&refs, &cache, false, now).is_empty());
        assert_eq!(
            modules_to_fetch(&refs, &cache, true, now),
            vec![
                ("g".to_string(), "a".to_string()),
                ("g".to_string(), "b".to_string())
            ]
        );
        // Stale entry (one ms past the TTL) is refetched.
        let stale_now = 100 + CACHE_TTL_MS + 1;
        assert_eq!(
            modules_to_fetch(&refs, &cache, false, stale_now),
            vec![
                ("g".to_string(), "a".to_string()),
                ("g".to_string(), "b".to_string())
            ]
        );
        // A ref without resolved module is ignored.
        let unresolved = vec![VersionRef {
            label: "unused".into(),
            module: None,
            current: "1.0.0".into(),
            line: 0,
            version_start: 0,
            version_end: 5,
            hint_col: 7,
            catalog: None,
        }];
        assert!(modules_to_fetch(&unresolved, &cache, true, now).is_empty());
    }

    #[test]
    fn fetch_modules_skips_failures_without_writing_cache() {
        let _mock = MockHost::install().with_capabilities(&["storage"]);
        let mut client = FakeClient::new();
        client.versions(
            "g",
            "a",
            versions_json(&[("2.0.0", Some(2)), ("1.0.0", Some(1))]),
        );
        client.fail("g", "bad", klibs::KlibsError::Network("boom".into()));
        let mut cache = UpdateCache::new();
        let modules = vec![
            ("g".to_string(), "a".to_string()),
            ("g".to_string(), "bad".to_string()),
        ];
        let updated = fetch_modules(&mut cache, &modules, &client, 500, None);
        assert_eq!(updated, 1);
        assert_eq!(
            cache.get("g:a"),
            Some(&UpdateInfo {
                latest_stable: Some("2.0.0".into()),
                released_at_millis: Some(2),
                checked_at_ms: 500,
            })
        );
        assert!(!cache.contains_key("g:bad"), "failure writes nothing");
        assert_eq!(
            client.urls.borrow().as_slice(),
            [
                "/package/g/a/versions".to_string(),
                "/package/g/bad/versions".to_string()
            ],
            "requests run sequentially"
        );
    }

    #[test]
    fn fetch_update_info_ignores_http_errors() {
        let mut client = FakeClient::new();
        client.versions("g", "a", versions_json(&[("2.0.0", None)]));
        let info = fetch_update_info(&client, "g", "a", 42).expect("ok");
        assert_eq!(info.latest_stable.as_deref(), Some("2.0.0"));
        assert_eq!(info.checked_at_ms, 42);
        let mut client = FakeClient::new();
        client.fail(
            "g",
            "x",
            klibs::KlibsError::Http {
                status: 500,
                detail: "".into(),
            },
        );
        assert!(fetch_update_info(&client, "g", "x", 42).is_err());
    }

    #[test]
    fn auto_check_fetches_missing_modules_and_notifies_once_per_outdated_set() {
        let mock =
            MockHost::install().with_capabilities(&["project.read", "storage", "net:api.klibs.io"]);
        mock.set_project_root(Some("/proj"));
        let text = "product: jvm/app\ndependencies:\n  - g:a:1.0.0\n  - g:cached:1.0.0\n";
        mock.add_file("/proj/module.yaml", text);
        save_cache(&fresh_cache_with("g:cached", "2.0.0"));
        let calls = std::rc::Rc::new(RefCell::new(0usize));
        let calls_inner = calls.clone();
        mock.on_fetch(move |req: &openidea_plugin::HttpRequest| {
            *calls_inner.borrow_mut() += 1;
            assert!(req.url.contains("/package/g/a/versions"), "{}", req.url);
            Ok(HttpResponse {
                status: 200,
                headers: Vec::new(),
                body: versions_json(&[("1.5.0", Some(2)), ("1.0.0", Some(1))]).into_bytes(),
            })
        });
        let project = mock.invocation().project().expect("project");
        let mut state = NotifyState::default();
        auto_check_file(&project, "/proj/module.yaml", &mut state);
        assert_eq!(*calls.borrow(), 1, "fresh cache entry is not refetched");
        let notes = mock.notifications();
        assert_eq!(notes.len(), 1, "first 0 -> N transition notifies once");
        assert_eq!(notes[0].title, "Kotlin Toolchain");
        assert_eq!(
            notes[0].body,
            "2 outdated dependencies: g:a (↑1.5.0), g:cached (↑2.0.0)"
        );
        assert!(
            mock.status_items().is_empty(),
            "no status bar update from auto path"
        );
        let cache = load_cache();
        assert_eq!(
            cache.get("g:a").and_then(|e| e.latest_stable.as_deref()),
            Some("1.5.0")
        );
        // Second call: all entries fresh → no network and no repeated note.
        auto_check_file(&project, "/proj/module.yaml", &mut state);
        assert_eq!(*calls.borrow(), 1);
        assert_eq!(mock.notifications().len(), 1);
    }

    #[test]
    fn auto_check_failure_is_silent_and_leaves_cache_untouched() {
        let mock =
            MockHost::install().with_capabilities(&["project.read", "storage", "net:api.klibs.io"]);
        mock.set_project_root(Some("/proj"));
        let text = "product: jvm/app\ndependencies:\n  - g:a:1.0.0\n";
        mock.add_file("/proj/module.yaml", text);
        save_cache(&cache_with("g:other", "9.0.0"));
        let before = load_cache();
        mock.on_fetch(|_req: &openidea_plugin::HttpRequest| {
            Err(openidea_plugin::Error::Failed("network down".into()))
        });
        let project = mock.invocation().project().expect("project");
        let mut state = NotifyState::default();
        auto_check_file(&project, "/proj/module.yaml", &mut state);
        assert!(mock.notifications().is_empty());
        assert!(mock.notifications_with_actions().is_empty());
        assert!(mock.status_items().is_empty());
        assert_eq!(load_cache(), before, "failed fetch must not write garbage");
        assert!(!load_cache().contains_key("g:a"));
    }

    #[test]
    fn auto_check_skips_files_without_dependency_refs() {
        let mock =
            MockHost::install().with_capabilities(&["project.read", "storage", "net:api.klibs.io"]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/module.yaml", "product: jvm/app\n");
        let project = mock.invocation().project().expect("project");
        let mut state = NotifyState::default();
        auto_check_file(&project, "/proj/module.yaml", &mut state);
        assert!(mock.requests().is_empty());
        assert!(mock.tasks().is_empty());
        assert!(mock.notifications().is_empty());
    }

    #[test]
    fn auto_check_notifies_again_only_when_a_new_module_is_outdated() {
        let mock = MockHost::install().with_capabilities(&["project.read", "storage"]);
        mock.set_project_root(Some("/proj"));
        mock.add_file(
            "/proj/module.yaml",
            "product: jvm/app\ndependencies:\n  - g:a:1.0.0\n",
        );
        save_cache(&fresh_cache_with("g:a", "2.0.0"));
        let project = mock.invocation().project().expect("project");
        let mut state = NotifyState::default();
        auto_check_file(&project, "/proj/module.yaml", &mut state);
        assert_eq!(mock.notifications().len(), 1);
        auto_check_file(&project, "/proj/module.yaml", &mut state);
        assert_eq!(mock.notifications().len(), 1, "same set is not repeated");
        mock.add_file(
            "/proj/module.yaml",
            "product: jvm/app\ndependencies:\n  - g:a:1.0.0\n  - g:b:1.0.0\n",
        );
        let mut cache = fresh_cache_with("g:a", "2.0.0");
        cache.insert("g:b".into(), info(Some("3.0.0"), unix_ms().unwrap_or(0)));
        save_cache(&cache);
        auto_check_file(&project, "/proj/module.yaml", &mut state);
        let notes = mock.notifications();
        assert_eq!(notes.len(), 2, "new module triggers one summary");
        assert_eq!(
            notes[1].body,
            "2 outdated dependencies: g:a (↑2.0.0), g:b (↑3.0.0)"
        );
        auto_check_file(&project, "/proj/module.yaml", &mut state);
        assert_eq!(mock.notifications().len(), 2);
    }

    #[test]
    fn auto_check_does_not_notify_when_nothing_is_outdated() {
        let mock = MockHost::install().with_capabilities(&["project.read", "storage"]);
        mock.set_project_root(Some("/proj"));
        mock.add_file(
            "/proj/module.yaml",
            "product: jvm/app\ndependencies:\n  - g:a:2.0.0\n",
        );
        save_cache(&fresh_cache_with("g:a", "2.0.0"));
        let project = mock.invocation().project().expect("project");
        let mut state = NotifyState::default();
        auto_check_file(&project, "/proj/module.yaml", &mut state);
        assert!(mock.notifications().is_empty());
    }

    #[test]
    fn manual_check_notifies_every_scan_and_confirms_when_up_to_date() {
        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "storage",
            "net:api.klibs.io",
        ]);
        mock.set_project_root(Some("/proj"));
        mock.add_file(
            "/proj/module.yaml",
            "product: jvm/app\ndependencies:\n  - g:a:1.0.0\n",
        );
        mock.on_fetch(|_req: &openidea_plugin::HttpRequest| {
            Ok(HttpResponse {
                status: 200,
                headers: Vec::new(),
                body: versions_json(&[("2.0.0", Some(2))]).into_bytes(),
            })
        });
        let mut state = NotifyState::default();
        let first = check_updates_command(&mock.invocation(), None, false, false, &mut state)
            .expect("command ok");
        assert_eq!(
            first.as_deref(),
            Some("1 outdated dependency: g:a (↑2.0.0)")
        );
        let second = check_updates_command(&mock.invocation(), None, false, false, &mut state)
            .expect("command ok");
        assert_eq!(second, first);
        assert_eq!(
            mock.notifications().len(),
            2,
            "manual channel notifies on every N > 0 scan"
        );
        let project = mock.invocation().project().expect("project");
        auto_check_file(&project, "/proj/module.yaml", &mut state);
        assert_eq!(
            mock.notifications().len(),
            2,
            "manual reminder suppresses the automatic one"
        );
        mock.add_file(
            "/proj/module.yaml",
            "product: jvm/app\ndependencies:\n  - g:a:2.0.0\n",
        );
        let up_to_date = check_updates_command(&mock.invocation(), None, false, false, &mut state)
            .expect("command ok");
        assert_eq!(
            up_to_date.as_deref(),
            Some("All dependencies are up to date")
        );
        let notes = mock.notifications();
        assert_eq!(notes.len(), 3);
        assert_eq!(notes[2].body, "All dependencies are up to date");
        // A fresh process (empty dedupe state) reminds again on automatic check.
        mock.add_file(
            "/proj/module.yaml",
            "product: jvm/app\ndependencies:\n  - g:a:1.0.0\n",
        );
        let mut fresh = NotifyState::default();
        auto_check_file(&project, "/proj/module.yaml", &mut fresh);
        assert_eq!(mock.notifications().len(), 4);
    }

    #[test]
    fn scan_with_cache_update_requests_inlay_hint_refresh() {
        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "storage",
            "net:api.klibs.io",
        ]);
        mock.set_project_root(Some("/proj"));
        mock.add_file(
            "/proj/module.yaml",
            "product: jvm/app\ndependencies:\n  - g:a:1.0.0\n",
        );
        mock.on_fetch(|_req: &openidea_plugin::HttpRequest| {
            Ok(HttpResponse {
                status: 200,
                headers: Vec::new(),
                body: versions_json(&[("2.0.0", Some(2))]).into_bytes(),
            })
        });
        let mut state = NotifyState::default();
        let project = mock.invocation().project().expect("project");
        // Manual scan fetches a new version -> cache updated -> refresh asked
        // for all open editors (path none).
        check_updates_command(&mock.invocation(), None, false, false, &mut state)
            .expect("command ok");
        let refreshes = mock.inlay_hint_refreshes();
        assert_eq!(refreshes.len(), 1, "one refresh per scan");
        assert_eq!(refreshes[0].0, "/proj", "project root recorded");
        assert_eq!(
            refreshes[0].1, None,
            "path none = all declared-language editors"
        );
        // Automatic channel: cache still fresh -> no fetch -> no refresh.
        auto_check_file(&project, "/proj/module.yaml", &mut state);
        assert_eq!(
            mock.inlay_hint_refreshes().len(),
            1,
            "cache-hit scan must not refresh"
        );
        // Force a cache change through the automatic channel: an expired cache
        // entry makes the automatic scan fetch again -> cache updated ->
        // refresh asked again.
        mock.add_file(
            "/proj/module.yaml",
            "product: jvm/app\ndependencies:\n  - g:a:3.0.0\n",
        );
        save_cache(&cache_with("g:a", "3.0.0"));
        auto_check_file(&project, "/proj/module.yaml", &mut state);
        assert_eq!(mock.inlay_hint_refreshes().len(), 2);
    }

    #[test]
    fn scan_without_cache_update_does_not_refresh_inlay_hints() {
        let mock = MockHost::install().with_capabilities(&["project.read", "storage"]);
        mock.set_project_root(Some("/proj"));
        mock.add_file(
            "/proj/module.yaml",
            "product: jvm/app\ndependencies:\n  - g:a:2.0.0\n",
        );
        save_cache(&fresh_cache_with("g:a", "2.0.0"));
        let project = mock.invocation().project().expect("project");
        let mut state = NotifyState::default();
        auto_check_file(&project, "/proj/module.yaml", &mut state);
        assert!(
            mock.inlay_hint_refreshes().is_empty(),
            "pure cache-hit scans must not touch editors"
        );
    }

    #[test]
    fn file_open_event_arms_debounced_auto_check_and_timer_runs_it() {
        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "storage",
            "events",
            "net:api.klibs.io",
        ]);
        mock.set_project_root(Some("/proj"));
        let text = "product: jvm/app\ndependencies:\n  - g:a:1.0.0\n";
        mock.add_file("/proj/module.yaml", text);
        mock.on_fetch(|_req: &openidea_plugin::HttpRequest| {
            Ok(HttpResponse {
                status: 200,
                headers: Vec::new(),
                body: versions_json(&[("2.0.0", Some(2))]).into_bytes(),
            })
        });
        let mut m = crate::Main::default();
        use openidea_plugin::Plugin as _;
        let open = openidea_plugin::Event::FileOpened("/proj/module.yaml".into());
        m.handle_events(std::slice::from_ref(&open), &mock.invocation());
        assert_eq!(
            mock.timers().get(OUTDATED_TIMER_ID),
            Some(&OUTDATED_DEBOUNCE_MS)
        );
        let ev = mock.fire_timer(OUTDATED_TIMER_ID).expect("timer fired");
        m.handle_events(std::slice::from_ref(&ev), &mock.invocation());
        let notes = mock.notifications();
        assert_eq!(notes.len(), 1, "timer-driven check notifies once");
        assert_eq!(notes[0].body, "1 outdated dependency: g:a (↑2.0.0)");
        assert_eq!(
            load_cache()
                .get("g:a")
                .and_then(|e| e.latest_stable.as_deref()),
            Some("2.0.0")
        );
        // Reopening the same outdated file does not repeat the notification.
        m.handle_events(std::slice::from_ref(&open), &mock.invocation());
        let ev = mock
            .fire_timer(OUTDATED_TIMER_ID)
            .expect("timer fired again");
        m.handle_events(std::slice::from_ref(&ev), &mock.invocation());
        assert_eq!(mock.notifications().len(), 1);
        // A file without dependency references never arms the timer.
        mock.add_file("/proj/plain/module.yaml", "product: jvm/app\n");
        let plain = openidea_plugin::Event::FileOpened("/proj/plain/module.yaml".into());
        m.handle_events(std::slice::from_ref(&plain), &mock.invocation());
        assert!(!mock.timers().contains_key(OUTDATED_TIMER_ID));
    }

    #[test]
    fn check_command_force_refreshes_focused_file_and_notifies() {
        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "storage",
            "net:api.klibs.io",
        ]);
        mock.set_project_root(Some("/proj"));
        let text = "product: jvm/app\ndependencies:\n  - g:a:1.0.0\n";
        mock.add_file("/proj/module.yaml", text);
        // Fresh cache would normally skip the network; the manual command forces it.
        save_cache(&cache_with("g:a", "2.0.0"));
        mock.on_fetch(|_req: &openidea_plugin::HttpRequest| {
            Ok(HttpResponse {
                status: 200,
                headers: Vec::new(),
                body: versions_json(&[("1.2.0", Some(2)), ("1.0.0", Some(1))]).into_bytes(),
            })
        });
        mock.open_editor("/proj/module.yaml", "yaml", text, &[(2, 0, 2, 0)]);
        let mut state = NotifyState::default();
        let result = check_updates_command(&mock.invocation(), None, false, false, &mut state)
            .expect("command ok");
        assert_eq!(
            result.as_deref(),
            Some("1 outdated dependency: g:a (↑1.2.0)")
        );
        let cache = load_cache();
        assert_eq!(
            cache.get("g:a").and_then(|e| e.latest_stable.as_deref()),
            Some("1.2.0"),
            "manual command bypasses TTL and rewrites cache"
        );
        let notes = mock.notifications();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].title, "Kotlin Toolchain");
        assert_eq!(notes[0].body, "1 outdated dependency: g:a (↑1.2.0)");
        assert!(
            mock.status_items().is_empty(),
            "focused-file scan does not update project status"
        );
    }

    #[test]
    fn check_all_command_scans_whole_project_and_updates_status_bar() {
        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "storage",
            "net:api.klibs.io",
        ]);
        mock.set_project_root(Some("/proj"));
        mock.add_file(
            "/proj/module.yaml",
            "product: jvm/app\ndependencies:\n  - g:a:1.0.0\n",
        );
        mock.add_file(
            "/proj/sub/module.yaml",
            "product: jvm/lib\ndependencies:\n  - g:c:1.0.0\n",
        );
        mock.add_file(
            "/proj/libs.versions.toml",
            "[versions]\nktor = \"3.2.5\"\n\n[libraries]\ncore = { module = \"io.ktor:ktor-core\", version.ref = \"ktor\" }\n",
        );
        mock.on_fetch(|req: &openidea_plugin::HttpRequest| {
            if req.url.contains("/package/io.ktor/ktor-core/versions") {
                Ok(HttpResponse {
                    status: 200,
                    headers: Vec::new(),
                    body: versions_json(&[("3.3.0", Some(3))]).into_bytes(),
                })
            } else if req.url.contains("/package/g/a/versions") {
                Ok(HttpResponse {
                    status: 200,
                    headers: Vec::new(),
                    body: versions_json(&[("2.0.0", Some(2))]).into_bytes(),
                })
            } else {
                Ok(HttpResponse {
                    status: 200,
                    headers: Vec::new(),
                    body: versions_json(&[("1.0.0", Some(1))]).into_bytes(),
                })
            }
        });
        let mut state = NotifyState::default();
        let result = check_updates_command(&mock.invocation(), None, true, true, &mut state)
            .expect("command ok");
        assert_eq!(
            result.as_deref(),
            Some("2 outdated dependencies: io.ktor:ktor-core (↑3.3.0), g:a (↑2.0.0)")
        );
        let item = mock
            .status_items()
            .get(STATUS_ITEM_ID)
            .expect("status item updated")
            .clone();
        assert_eq!(item.text, "⚠ 2");
        assert_eq!(item.command.as_deref(), Some(COMMAND_CHECK_ALL_ID));
        let notes = mock.notifications();
        assert_eq!(notes.len(), 1, "status bar scan sends one summary");
        assert_eq!(
            notes[0].body,
            "2 outdated dependencies: io.ktor:ktor-core (↑3.3.0), g:a (↑2.0.0)"
        );
        // Update the project files to the latest versions; a second scan with
        // all modules now up to date shows the neutral state and confirms it.
        mock.add_file(
            "/proj/module.yaml",
            "product: jvm/app\ndependencies:\n  - g:a:2.0.0\n",
        );
        mock.add_file(
            "/proj/sub/module.yaml",
            "product: jvm/lib\ndependencies:\n  - g:c:1.0.0\n",
        );
        mock.add_file(
            "/proj/libs.versions.toml",
            "[versions]\nktor = \"3.3.0\"\n\n[libraries]\ncore = { module = \"io.ktor:ktor-core\", version.ref = \"ktor\" }\n",
        );
        let result = check_updates_command(&mock.invocation(), None, true, true, &mut state)
            .expect("command ok");
        assert_eq!(result.as_deref(), Some("All dependencies are up to date"));
        let items = mock.status_items();
        let item = items.get(STATUS_ITEM_ID).expect("status item updated");
        assert_eq!(item.text, STATUS_NEUTRAL_TEXT);
        assert_eq!(item.command.as_deref(), Some(COMMAND_CHECK_ALL_ID));
        let notes = mock.notifications();
        assert_eq!(notes.len(), 2, "manual up-to-date scan confirms");
        assert_eq!(notes[1].body, "All dependencies are up to date");
    }

    #[test]
    fn manual_command_without_focused_file_scans_project_and_updates_status() {
        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "storage",
            "net:api.klibs.io",
        ]);
        mock.set_project_root(Some("/proj"));
        mock.add_file(
            "/proj/module.yaml",
            "product: jvm/app\ndependencies:\n  - g:a:1.0.0\n",
        );
        mock.on_fetch(|_req: &openidea_plugin::HttpRequest| {
            Ok(HttpResponse {
                status: 200,
                headers: Vec::new(),
                body: versions_json(&[("2.0.0", Some(2))]).into_bytes(),
            })
        });
        let mut state = NotifyState::default();
        let result = check_updates_command(&mock.invocation(), None, false, true, &mut state)
            .expect("command ok");
        assert_eq!(
            result.as_deref(),
            Some("1 outdated dependency: g:a (↑2.0.0)")
        );
        assert_eq!(
            mock.status_items()
                .get(STATUS_ITEM_ID)
                .map(|i| i.text.as_str()),
            Some("⚠ 1")
        );
        let notes = mock.notifications();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].body, "1 outdated dependency: g:a (↑2.0.0)");
    }

    #[test]
    fn upgrade_command_rewrites_module_yaml_and_notifies() {
        let mock =
            MockHost::install().with_capabilities(&["project.read", "project.write", "storage"]);
        mock.set_project_root(Some("/proj"));
        let text = "product: jvm/app\ndependencies:\n  - g:a:1.0.0\n  - g:b:1.0.0\n";
        mock.add_file("/proj/module.yaml", text);
        let mut cache = cache_with("g:a", "2.0.0");
        cache.insert("g:b".into(), info(Some("1.0.0"), 100));
        save_cache(&cache);
        let result = upgrade_command(&mock.invocation(), Some("/proj/module.yaml")).expect("ok");
        assert!(
            result
                .as_deref()
                .unwrap_or("")
                .contains("Upgraded 1 outdated dependencies")
        );
        let project = mock.invocation().project().expect("project");
        assert_eq!(
            project.read_file("/proj/module.yaml").expect("read"),
            "product: jvm/app\ndependencies:\n  - g:a:2.0.0\n  - g:b:1.0.0\n"
        );
        assert_eq!(mock.notifications().len(), 1);
        assert!(
            mock.requests().is_empty(),
            "upgrade uses the cached latest stable versions"
        );
    }

    #[test]
    fn upgrade_command_rewrites_toml_versions_entry_and_is_idempotent() {
        let mock =
            MockHost::install().with_capabilities(&["project.read", "project.write", "storage"]);
        mock.set_project_root(Some("/proj"));
        let text = "[versions]\nktor = \"3.2.5\"\n\n[libraries]\ncore = { module = \"io.ktor:ktor-core\", version.ref = \"ktor\" }\n";
        mock.add_file("/proj/libs.versions.toml", text);
        save_cache(&cache_with("io.ktor:ktor-core", "3.3.0"));
        upgrade_command(&mock.invocation(), Some("/proj/libs.versions.toml")).expect("ok");
        let project = mock.invocation().project().expect("project");
        assert_eq!(
            project.read_file("/proj/libs.versions.toml").expect("read"),
            "[versions]\nktor = \"3.3.0\"\n\n[libraries]\ncore = { module = \"io.ktor:ktor-core\", version.ref = \"ktor\" }\n"
        );
        // No updates left → second run says nothing to upgrade.
        let result =
            upgrade_command(&mock.invocation(), Some("/proj/libs.versions.toml")).expect("ok");
        assert!(
            result
                .as_deref()
                .unwrap_or("")
                .contains("No outdated dependencies to upgrade")
        );
        assert_eq!(
            project.read_file("/proj/libs.versions.toml").expect("read"),
            "[versions]\nktor = \"3.3.0\"\n\n[libraries]\ncore = { module = \"io.ktor:ktor-core\", version.ref = \"ktor\" }\n"
        );
    }

    #[test]
    fn upgrade_command_without_target_notifies_and_touches_nothing() {
        let mock =
            MockHost::install().with_capabilities(&["project.read", "project.write", "storage"]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/module.yaml", "product: jvm/app\n");
        let result = upgrade_command(&mock.invocation(), None).expect("ok");
        assert!(result.is_none());
        assert_eq!(mock.notifications().len(), 1);
        assert!(mock.notifications()[0].body.contains("Open module.yaml"));
    }

    #[test]
    fn manifest_declares_status_bar_commands_menus_and_toml_inlay_hints() {
        let manifest = include_str!("../plugin.toml");
        assert!(
            manifest.contains("[[contributes.statusBar]]"),
            "static status bar item declared"
        );
        assert!(manifest.contains("id = \"kotlin-toolchain.dependencies\""));
        assert!(manifest.contains("command = \"kt-check-updates-all\""));
        assert!(manifest.contains("id = \"kt-check-updates\""));
        assert!(manifest.contains("id = \"kt-check-updates-all\""));
        assert!(manifest.contains("id = \"kt-upgrade-dependencies\""));
        assert!(manifest.contains("title = \"Kotlin Toolchain: Check Outdated Dependencies\""));
        assert!(manifest.contains("title = \"Kotlin Toolchain: Upgrade Outdated Dependencies\""));
        assert_eq!(
            manifest
                .matches("command = \"kt-upgrade-dependencies\"")
                .count(),
            2,
            "editor context menu entries for module.yaml and libs.versions.toml"
        );
        // The toml provider offers inlay hints, hover cards and code actions.
        let toml_provider = manifest
            .split("[[contributes.providers]]")
            .find(|block| block.contains("languages = [\"toml\"]"))
            .expect("toml provider block");
        assert!(
            toml_provider.contains("\"inlay-hints\"") && toml_provider.contains("\"hover\""),
            "toml provider must declare inlay-hints and hover: {toml_provider}"
        );
    }

    #[test]
    fn providers_wire_code_actions_and_inlay_hints_through_main() {
        let mock = MockHost::install().with_capabilities(&["storage"]);
        save_cache(&cache_with("io.ktor:ktor-client-core", "3.3.0"));
        let mut m = crate::Main::default();
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.5\n";
        let doc = openidea_plugin::providers::Document {
            path: "/proj/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        };
        use openidea_plugin::providers::Providers as _;
        let actions = m.code_actions(&doc, Range::new(Position::new(2, 0), Position::new(2, 0)));
        assert!(
            actions.iter().any(|a| a.title == "Upgrade to 3.3.0"),
            "{actions:?}"
        );
        use openidea_plugin::inlay_hints::InlayHints as _;
        let hints = m.inlay_hints(&doc, Range::new(Position::new(0, 0), Position::new(3, 0)));
        assert!(hints.iter().any(|h| h.label == "↑ 3.3.0"), "{hints:?}");

        let toml = "[versions]\nktor = \"3.2.5\"\n\n[libraries]\ncore = { module = \"io.ktor:ktor-client-core\", version.ref = \"ktor\" }\n";
        let toml_doc = openidea_plugin::providers::Document {
            path: "/proj/libs.versions.toml".into(),
            language: "toml".into(),
            version: 1,
            text: toml.into(),
        };
        let actions = m.code_actions(
            &toml_doc,
            Range::new(Position::new(1, 0), Position::new(1, 0)),
        );
        assert!(
            actions.iter().any(|a| a.title == "Upgrade to 3.3.0"),
            "{actions:?}"
        );
        let hints = m.inlay_hints(
            &toml_doc,
            Range::new(Position::new(0, 0), Position::new(5, 0)),
        );
        assert!(hints.iter().any(|h| h.label == "↑ 3.3.0"), "{hints:?}");
        assert!(mock.requests().is_empty());
    }

    #[test]
    fn catalog_refs_resolve_toml_libraries_version_refs_and_skip_unresolved() {
        let text = "product: jvm/app\ndependencies:\n  - $libs.okio\n  - $catalog.androidx.activity.compose\n  - $libs.literal\n  - $libs.bad\n  - $compose.preview\n  - $libs.missing\n  - $libs.unused\n  - $libs.sub\n  - module:lib\ntest-dependencies:\n  - $libs.okio # keep\n";
        let read = read_map(&[("/proj/libs.versions.toml", CATALOG_TOML)]);
        let refs = module_catalog_refs("/proj/module.yaml", text, &read);
        assert_eq!(refs.len(), 4, "{refs:?}");
        let okio = &refs[0];
        assert_eq!(okio.label, "okio");
        assert_eq!(okio.module.as_deref(), Some("com.squareup.okio:okio"));
        assert_eq!(okio.current, "3.9.0");
        assert_eq!(okio.line, 2);
        // `  - $libs.okio` — `$` at col 4, token ends at col 14.
        assert_eq!((okio.version_start, okio.version_end), (4, 14));
        assert_eq!(okio.hint_col, 14);
        let target = okio.catalog.as_ref().expect("catalog target");
        assert_eq!(target.path, "/proj/libs.versions.toml");
        assert_eq!(target.version_key, "okio");
        assert_eq!(target.line, 1);
        // `okio = "3.9.0"`: version text starts after the opening quote (col 8).
        assert_eq!((target.version_start, target.version_end), (8, 13));

        let androidx = &refs[1];
        assert_eq!(androidx.label, "androidx-activity");
        assert_eq!(
            androidx.module.as_deref(),
            Some("androidx.activity:activity-compose")
        );
        assert_eq!(androidx.current, "1.9.0");
        assert_eq!(androidx.line, 3);
        assert_eq!(
            androidx.catalog.as_ref().unwrap().version_key,
            "androidx-activity"
        );

        // `[libraries.sub]` sub-table resolves too.
        let sub = &refs[2];
        assert_eq!(sub.module.as_deref(), Some("com.example:sub"));
        assert_eq!(sub.current, "3.9.0");
        assert_eq!(sub.line, 9);
        assert_eq!(sub.catalog.as_ref().unwrap().version_key, "okio");

        // Same key referenced from test-dependencies gets its own hint line.
        let test_ref = &refs[3];
        assert_eq!(test_ref.line, 12);
        assert_eq!(test_ref.hint_col, 14);
        // Trailing comment does not leak into the token span.
        assert_eq!((test_ref.version_start, test_ref.version_end), (4, 14));

        // No catalog file at all -> silent empty result.
        let missing = |_: &str| None;
        assert!(module_catalog_refs("/proj/module.yaml", text, &missing).is_empty());
    }

    #[test]
    fn catalog_toml_resolves_from_project_root_and_gradle_subdir() {
        let text = "dependencies:\n  - $libs.okio\n";
        // Root found through project.yaml; catalog falls back to gradle/.
        let read = read_map(&[
            ("/work/project.yaml", "modules: [app]\n"),
            ("/work/gradle/libs.versions.toml", CATALOG_TOML),
        ]);
        let refs = module_catalog_refs("/work/app/module.yaml", text, &read);
        assert_eq!(refs.len(), 1, "{refs:?}");
        assert_eq!(
            refs[0].catalog.as_ref().unwrap().path,
            "/work/gradle/libs.versions.toml"
        );
        // Root libs.versions.toml wins over gradle/.
        let read_root = read_map(&[
            ("/work/project.yaml", "modules: [app]\n"),
            ("/work/libs.versions.toml", CATALOG_TOML),
            (
                "/work/gradle/libs.versions.toml",
                "[versions]\nokio = \"1.0.0\"\n",
            ),
        ]);
        let refs = module_catalog_refs("/work/app/module.yaml", text, &read_root);
        assert_eq!(
            refs[0].catalog.as_ref().unwrap().path,
            "/work/libs.versions.toml"
        );
    }

    #[test]
    fn catalog_hints_repeat_per_reference_line_and_merge_with_literal_gavs() {
        let _mock = MockHost::install().with_capabilities(&["storage"]);
        let mut cache = cache_with("com.squareup.okio:okio", "3.19.0");
        cache.insert("g:a".into(), info(Some("2.0.0"), 100));
        save_cache(&cache);
        let text = "product: jvm/app\ndependencies:\n  - $libs.okio\n  - $libs.okio\n  - $compose.preview\n  - g:a:1.0.0\n";
        let read = read_map(&[("/proj/libs.versions.toml", CATALOG_TOML)]);
        let hints = cached_hints_for("/proj/module.yaml", ConfigKind::ModuleYaml, text, &read);
        assert_eq!(hints.len(), 3, "{hints:?}");
        let okio_hints: Vec<_> = hints.iter().filter(|h| h.label == "↑ 3.19.0").collect();
        assert_eq!(okio_hints.len(), 2, "same key on two lines hints twice");
        assert_eq!(okio_hints[0].position, Position::new(2, 14));
        assert_eq!(okio_hints[1].position, Position::new(3, 14));
        assert!(okio_hints[0].padding_left);
        assert!(okio_hints[0].tooltip.as_deref().unwrap().contains("3.19.0"));
        // Literal GAV path from Batch 1 stays alongside catalog hints.
        assert!(
            hints
                .iter()
                .any(|h| h.label == "↑ 2.0.0" && h.position.line == 5)
        );
    }

    #[test]
    fn catalog_code_action_edits_the_toml_versions_entry_cross_file() {
        let _mock = MockHost::install().with_capabilities(&["storage"]);
        save_cache(&cache_with("com.squareup.okio:okio", "3.19.0"));
        let text = "product: jvm/app\ndependencies:\n  - $libs.okio\n";
        let read = read_map(&[("/proj/libs.versions.toml", CATALOG_TOML)]);
        let line2 = Range::new(Position::new(2, 0), Position::new(2, 0));
        let actions = code_actions_for_module("/proj/module.yaml", text, line2, &read);
        assert_eq!(actions.len(), 1, "{actions:?}");
        assert_eq!(actions[0].title, "Upgrade to 3.19.0");
        assert_eq!(actions[0].edits.len(), 1);
        assert_eq!(actions[0].edits[0].0, "/proj/libs.versions.toml");
        let edit = &actions[0].edits[0].1[0];
        assert_eq!(edit.range.start, Position::new(1, 8));
        assert_eq!(edit.range.end, Position::new(1, 13));
        assert_eq!(edit.text, "3.19.0");
        // Cursor on another line -> no action.
        let line1 = Range::new(Position::new(1, 0), Position::new(1, 0));
        assert!(code_actions_for_module("/proj/module.yaml", text, line1, &read).is_empty());
    }

    #[test]
    fn catalog_provider_code_actions_and_hints_wire_through_main() {
        let mock = MockHost::install().with_capabilities(&["project.read", "storage"]);
        mock.set_project_root(Some("/proj"));
        let text = "product: jvm/app\ndependencies:\n  - $libs.okio\n";
        mock.add_file("/proj/module.yaml", text);
        mock.add_file("/proj/libs.versions.toml", CATALOG_TOML);
        save_cache(&cache_with("com.squareup.okio:okio", "3.19.0"));
        let mut m = crate::Main::default();
        let doc = openidea_plugin::providers::Document {
            path: "/proj/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        };
        use openidea_plugin::providers::Providers as _;
        let actions = m.code_actions(&doc, Range::new(Position::new(2, 0), Position::new(2, 0)));
        let upgrade = actions
            .iter()
            .find(|a| a.title == "Upgrade to 3.19.0")
            .expect("catalog quick fix");
        assert_eq!(upgrade.edits[0].0, "/proj/libs.versions.toml");
        use openidea_plugin::inlay_hints::InlayHints as _;
        let hints = m.inlay_hints(&doc, Range::new(Position::new(0, 0), Position::new(3, 0)));
        assert!(
            hints
                .iter()
                .any(|h| h.label == "↑ 3.19.0" && h.position.line == 2),
            "{hints:?}"
        );
        assert!(mock.requests().is_empty());
    }

    /// The host silently drops code-action answers slower than its 50 ms
    /// edit budget (`Limits::edit_soft`), so the module.yaml code-action path
    /// must keep host project reads small even on a project with templates,
    /// a catalog and a project.yaml above the module directory.
    #[test]
    fn code_actions_keep_host_reads_small_on_catalog_ref_line() {
        use openidea_plugin::providers::Providers as _;
        let mock = MockHost::install().with_capabilities(&["project.read", "storage"]);
        let root = "C:/mock/proj";
        mock.set_project_root(Some(root));
        let module = "product:\n  type: kmp/lib\n  platforms: [android]\napply:\n  - //templates/compose.module-template.yaml\n  - //templates/klibs.module-template.yaml\ndependencies:\n  - $libs.okio\n";
        mock.add_file(&format!("{root}/project.yaml"), "modules:\n  - shared\n");
        mock.add_file(
            &format!("{root}/templates/compose.module-template.yaml"),
            "settings:\n  compose:\n    enabled: true\n",
        );
        mock.add_file(
            &format!("{root}/templates/klibs.module-template.yaml"),
            "dependencies:\n  - $compose.runtime\n",
        );
        mock.add_file(&format!("{root}/shared/module.yaml"), module);
        mock.add_file(
            &format!("{root}/libs.versions.toml"),
            "[versions]\nokio = \"3.18.2\"\n\n[libraries]\nokio = { module = \"com.squareup.okio:okio\", version.ref = \"okio\" }\n",
        );
        mock.add_file(&format!("{root}/kotlin.bat"), "wrapper");
        mock.add_file(&format!("{root}/kotlin"), "wrapper");
        save_cache(&cache_with("com.squareup.okio:okio", "3.19.0"));
        let mut m = crate::Main::default();
        let path = format!("{root}/shared/module.yaml");
        let line = module
            .lines()
            .position(|l| l.contains("$libs.okio"))
            .unwrap() as u32;
        let doc = openidea_plugin::providers::Document {
            path: path.clone(),
            language: "yaml".into(),
            version: 1,
            text: module.into(),
        };
        let _ = crate::quickfix::take_read_doc_calls();
        let actions = m.code_actions(
            &doc,
            Range::new(Position::new(line, 0), Position::new(line, 0)),
        );
        let reads = crate::quickfix::take_read_doc_calls();
        eprintln!("[read_budget] providers.code_actions host reads={reads}");
        assert!(
            actions.iter().any(|a| a.title == "Upgrade to 3.19.0"),
            "{actions:?}"
        );
        assert!(reads <= 7, "too many host reads in code_actions: {reads}");
        let _ = crate::quickfix::take_read_doc_calls();
        use openidea_plugin::file_actions::FileActions as _;
        let _ = m.file_actions(
            &doc,
            Range::new(Position::new(line, 0), Position::new(line, 0)),
        );
        let file_reads = crate::quickfix::take_read_doc_calls();
        eprintln!("[read_budget] file_actions host reads={file_reads}");
        assert!(
            file_reads <= 6,
            "too many host reads in file_actions: {file_reads}"
        );
    }

    #[test]
    fn catalog_upgrade_confirm_body_lists_keys_and_affected_modules_note() {
        let body = catalog_upgrade_confirm_body(
            &[
                ("okio".into(), "3.19.0".into()),
                ("coil".into(), "3.7.0".into()),
            ],
            "/proj/libs.versions.toml",
        );
        assert!(body.contains("okio → 3.19.0"), "{body}");
        assert!(body.contains("coil → 3.7.0"), "{body}");
        assert!(body.contains("libs.versions.toml"), "{body}");
        assert!(body.contains("All modules that reference a key"), "{body}");
    }

    #[test]
    fn upgrade_command_confirms_catalog_edits_and_cancel_leaves_everything_unchanged() {
        let mock =
            MockHost::install().with_capabilities(&["project.read", "project.write", "storage"]);
        mock.set_project_root(Some("/proj"));
        let module =
            "product: jvm/app\ndependencies:\n  - $libs.okio\n  - $libs.okio\n  - g:a:1.0.0\n";
        let toml = "[versions]\nokio = \"3.9.0\"\ng = \"1.0.0\"\n\n[libraries]\nokio = { module = \"com.squareup.okio:okio\", version.ref = \"okio\" }\na = { module = \"g:a\", version.ref = \"g\" }\n";
        mock.add_file("/proj/module.yaml", module);
        mock.add_file("/proj/libs.versions.toml", toml);
        let mut cache = cache_with("com.squareup.okio:okio", "3.19.0");
        cache.insert("g:a".into(), info(Some("2.0.0"), 100));
        save_cache(&cache);
        let project = mock.invocation().project().expect("project");

        // Cancel: no file is written, including the literal GAV line.
        mock.answer_next_prompt(None);
        let result = upgrade_command(&mock.invocation(), Some("/proj/module.yaml")).expect("ok");
        assert!(result.is_none());
        assert_eq!(project.read_file("/proj/module.yaml").unwrap(), module);
        assert_eq!(project.read_file("/proj/libs.versions.toml").unwrap(), toml);
        assert!(mock.notifications().is_empty());

        // Confirm: the toml version entries and the literal GAV line update;
        // two references sharing one version key write the entry once.
        mock.answer_next_prompt(Some(&["ok"]));
        let result = upgrade_command(&mock.invocation(), Some("/proj/module.yaml")).expect("ok");
        let message = result.expect("message");
        assert_eq!(
            message,
            "Upgraded 3 outdated dependencies in /proj/module.yaml"
        );
        assert_eq!(
            project.read_file("/proj/libs.versions.toml").unwrap(),
            "[versions]\nokio = \"3.19.0\"\ng = \"1.0.0\"\n\n[libraries]\nokio = { module = \"com.squareup.okio:okio\", version.ref = \"okio\" }\na = { module = \"g:a\", version.ref = \"g\" }\n",
            "each [versions] entry is edited exactly once; literal GAVs do not touch unrelated toml keys"
        );
        assert_eq!(
            project.read_file("/proj/module.yaml").unwrap(),
            "product: jvm/app\ndependencies:\n  - $libs.okio\n  - $libs.okio\n  - g:a:2.0.0\n"
        );
        assert_eq!(mock.notifications().len(), 1);
    }

    #[test]
    fn auto_check_catalog_only_module_yaml_notifies_with_counts() {
        let mock = MockHost::install().with_capabilities(&["project.read", "storage"]);
        mock.set_project_root(Some("/proj"));
        mock.add_file(
            "/proj/module.yaml",
            "product: jvm/app\ndependencies:\n  - $libs.okio\n  - $libs.okio\n",
        );
        mock.add_file(
            "/proj/libs.versions.toml",
            "[versions]\nokio = \"3.9.0\"\n\n[libraries]\nokio = { module = \"com.squareup.okio:okio\", version.ref = \"okio\" }\n",
        );
        save_cache(&fresh_cache_with("com.squareup.okio:okio", "3.19.0"));
        let project = mock.invocation().project().expect("project");
        let mut state = NotifyState::default();
        auto_check_file(&project, "/proj/module.yaml", &mut state);
        let notes = mock.notifications();
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert_eq!(
            notes[0].body,
            "2 outdated dependencies: com.squareup.okio:okio (↑3.19.0)"
        );
        assert!(mock.requests().is_empty(), "fresh cache needs no network");
    }

    #[test]
    fn project_scan_status_and_notification_count_include_catalog_refs() {
        let mock =
            MockHost::install().with_capabilities(&["project.read", "storage", "net:api.klibs.io"]);
        mock.set_project_root(Some("/proj"));
        mock.add_file(
            "/proj/module.yaml",
            "product: jvm/app\ndependencies:\n  - $libs.okio\n  - $libs.okio\n",
        );
        mock.add_file(
            "/proj/libs.versions.toml",
            "[versions]\nokio = \"3.9.0\"\n\n[libraries]\nokio = { module = \"com.squareup.okio:okio\", version.ref = \"okio\" }\n",
        );
        mock.on_fetch(|_req: &openidea_plugin::HttpRequest| {
            Ok(HttpResponse {
                status: 200,
                headers: Vec::new(),
                body: versions_json(&[("3.19.0", Some(2)), ("3.9.0", Some(1))]).into_bytes(),
            })
        });
        let mut state = NotifyState::default();
        let result = check_updates_command(&mock.invocation(), None, true, true, &mut state)
            .expect("command ok");
        // Two module.yaml catalog refs + the toml [versions] entry itself.
        assert_eq!(
            result.as_deref(),
            Some("3 outdated dependencies: com.squareup.okio:okio (↑3.19.0)")
        );
        assert_eq!(
            mock.status_items()
                .get(STATUS_ITEM_ID)
                .map(|i| i.text.as_str()),
            Some("⚠ 3"),
            "status bar count includes catalog references"
        );
        let notes = mock.notifications();
        assert_eq!(notes.len(), 1);
        assert_eq!(
            notes[0].body,
            "3 outdated dependencies: com.squareup.okio:okio (↑3.19.0)"
        );
    }

    #[test]
    fn file_open_event_arms_auto_check_for_catalog_only_module_yaml() {
        let mock = MockHost::install().with_capabilities(&["project.read", "storage", "events"]);
        mock.set_project_root(Some("/proj"));
        mock.add_file(
            "/proj/module.yaml",
            "product: jvm/app\ndependencies:\n  - $libs.okio\n",
        );
        mock.add_file(
            "/proj/libs.versions.toml",
            "[versions]\nokio = \"3.9.0\"\n\n[libraries]\nokio = { module = \"com.squareup.okio:okio\", version.ref = \"okio\" }\n",
        );
        save_cache(&fresh_cache_with("com.squareup.okio:okio", "3.19.0"));
        let mut m = crate::Main::default();
        use openidea_plugin::Plugin as _;
        let open = openidea_plugin::Event::FileOpened("/proj/module.yaml".into());
        m.handle_events(std::slice::from_ref(&open), &mock.invocation());
        assert_eq!(
            mock.timers().get(OUTDATED_TIMER_ID),
            Some(&OUTDATED_DEBOUNCE_MS),
            "catalog-only module.yaml arms the debounced check"
        );
        let ev = mock.fire_timer(OUTDATED_TIMER_ID).expect("timer fired");
        m.handle_events(std::slice::from_ref(&ev), &mock.invocation());
        let notes = mock.notifications();
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert_eq!(
            notes[0].body,
            "1 outdated dependency: com.squareup.okio:okio (↑3.19.0)"
        );
    }

    #[test]
    fn storage_cache_round_trips_json() {
        let _mock = MockHost::install().with_capabilities(&["storage"]);
        let mut cache = UpdateCache::new();
        cache.insert(
            "g:a".into(),
            UpdateInfo {
                latest_stable: Some("2.0.0".into()),
                released_at_millis: Some(99),
                checked_at_ms: 100,
            },
        );
        assert!(save_cache(&cache));
        assert_eq!(load_cache(), cache);
    }

    /// A scan with a project root also fills that project's per-project
    /// bucket; the lookup channel (global key) keeps its entries.
    #[test]
    fn check_files_writes_the_per_project_bucket() {
        let mock = MockHost::install().with_capabilities(&["storage"]);
        let text = "product: jvm/app\ndependencies:\n  - g:a:1.0.0\n";
        let files = vec![("/proj/app/module.yaml".to_string(), text.to_string())];
        let mut client = FakeClient::new();
        client.versions(
            "g",
            "a",
            versions_json(&[("1.5.0", Some(2)), ("1.0.0", Some(1))]),
        );
        let read = |_p: &str| None;
        let summary = check_files(
            &files,
            &client,
            true,
            true,
            1700000000000,
            &read,
            Some("/proj"),
        );
        assert_eq!(summary.outdated, 1);

        let bucket = load_project_cache("/proj").expect("bucket saved for /proj");
        assert_eq!(
            bucket.get("g:a").and_then(|e| e.latest_stable.as_deref()),
            Some("1.5.0")
        );
        // Root normalization: same project, different spelling.
        assert_eq!(load_project_cache("/proj/"), Some(bucket.clone()));
        assert_eq!(load_project_cache("\\proj\\"), Some(bucket));
        assert!(
            load_project_cache("/other").is_none(),
            "other projects have no bucket"
        );
        // Lookup channel unchanged.
        assert!(load_cache().contains_key("g:a"));
    }

    /// Without a project root (unit-test / edge channel) the per-project key
    /// stays untouched.
    #[test]
    fn check_files_without_project_root_writes_no_bucket() {
        let _mock = MockHost::install().with_capabilities(&["storage"]);
        let text = "product: jvm/app\ndependencies:\n  - g:a:1.0.0\n";
        let files = vec![("/proj/app/module.yaml".to_string(), text.to_string())];
        let mut client = FakeClient::new();
        client.versions(
            "g",
            "a",
            versions_json(&[("1.5.0", Some(2)), ("1.0.0", Some(1))]),
        );
        let read = |_p: &str| None;
        let summary = check_files(&files, &client, true, true, 1700000000000, &read, None);
        assert_eq!(summary.outdated, 1);
        assert!(
            load_cache().contains_key("g:a"),
            "global lookup cache still saved"
        );
        let _ = openidea_plugin::host::storage::get(PER_PROJECT_CACHE_KEY);
        assert!(
            openidea_plugin::host::storage::get(PER_PROJECT_CACHE_KEY)
                .ok()
                .flatten()
                .is_none(),
            "no per-project bucket written"
        );
    }

    /// Snapshot builder keeps only the referenced modules present in the
    /// cache: fresh and stale hits alike; unrelated global entries drop out.
    #[test]
    fn project_snapshot_only_keeps_referenced_modules() {
        let refs = module_refs("dependencies:\n  - g:b:1.0.0\n  - g:missing:1.0.0\n");
        let mut cache = UpdateCache::new();
        cache.insert("g:a".into(), info(Some("2.0.0"), 100));
        cache.insert("g:b".into(), info(Some("3.0.0"), 100));
        let snapshot = project_snapshot(&refs, &cache);
        assert_eq!(snapshot.len(), 1);
        assert_eq!(
            snapshot.get("g:b").and_then(|e| e.latest_stable.as_deref()),
            Some("3.0.0")
        );
        assert!(!snapshot.contains_key("g:a"), "unreferenced entry dropped");
        assert!(
            !snapshot.contains_key("g:missing"),
            "no cache entry, no slot"
        );

        // A stale (past-TTL) cached hit stays in the snapshot: it is a real
        // answer for a referenced module.
        let mut stale = fresh_cache_with("g:b", "3.0.0");
        stale.insert("g:a".into(), info(Some("9.0.0"), 100));
        let stale_refs = module_refs("dependencies:\n  - g:b:1.0.0\n");
        let now = unix_ms().unwrap_or(0) + CACHE_TTL_MS + 1;
        assert!(!cache_is_fresh(&stale["g:b"], now));
        assert_eq!(project_snapshot(&stale_refs, &stale).len(), 1);

        // Refs with no resolved module contribute nothing.
        let unresolved = vec![VersionRef {
            label: "unused".into(),
            module: None,
            current: "1.0.0".into(),
            line: 0,
            version_start: 0,
            version_end: 5,
            hint_col: 7,
            catalog: None,
        }];
        assert!(project_snapshot(&unresolved, &stale).is_empty());
    }

    /// Registry #1202: project B's first successful scan must not copy
    /// project A's entries into B's bucket — the bucket holds exactly the
    /// modules B's scanned files reference, fetched or cache-hit.
    #[test]
    fn check_files_writes_project_snapshot_from_its_own_references() {
        let _mock = MockHost::install().with_capabilities(&["storage"]);
        let module_a = "product: jvm/app\ndependencies:\n  - g:only-a:1.0.0\n  - g:hit:1.0.0\n";
        let module_b = "product: jvm/app\ndependencies:\n  - g:only-b:1.0.0\n  - g:hit:1.0.0\n";
        let mut client = FakeClient::new();
        client.versions(
            "g",
            "only-a",
            versions_json(&[("2.0.0", Some(2)), ("1.0.0", Some(1))]),
        );
        client.versions(
            "g",
            "only-b",
            versions_json(&[("3.0.0", Some(3)), ("1.0.0", Some(1))]),
        );
        // g:hit was already checked earlier (fresh cache entry, no fetch).
        let mut warm = fresh_cache_with("g:hit", "5.0.0");
        warm.insert("g:stale-a".into(), info(Some("9.0.0"), 100));
        warm.insert("g:old-a".into(), info(Some("8.0.0"), 100));
        save_cache(&warm);

        let read = |_p: &str| None;
        // Project A scans first.
        let files_a = vec![("/p/a/module.yaml".to_string(), module_a.to_string())];
        let summary_a = check_files(
            &files_a,
            &client,
            false,
            true,
            unix_ms().unwrap_or(0),
            &read,
            Some("/p/a"),
        );
        assert_eq!(summary_a.outdated, 2);
        let bucket_a = load_project_cache("/p/a").expect("bucket A saved");
        assert_eq!(
            bucket_a
                .get("g:only-a")
                .and_then(|e| e.latest_stable.as_deref()),
            Some("2.0.0")
        );
        assert!(
            bucket_a.contains_key("g:hit"),
            "relevant cache hit included"
        );
        assert!(!bucket_a.contains_key("g:stale-a"));
        assert!(!bucket_a.contains_key("g:old-a"));

        // Project B scans second; the global cache now also holds g:only-a.
        let files_b = vec![("/p/b/module.yaml".to_string(), module_b.to_string())];
        let summary_b = check_files(
            &files_b,
            &client,
            false,
            true,
            unix_ms().unwrap_or(0),
            &read,
            Some("/p/b"),
        );
        assert_eq!(summary_b.outdated, 2);
        let bucket_b = load_project_cache("/p/b").expect("bucket B saved");
        assert!(
            !bucket_b.contains_key("g:only-a"),
            "A's freshly fetched module must not leak into B: {bucket_b:?}"
        );
        assert!(
            !bucket_b.contains_key("g:stale-a") && !bucket_b.contains_key("g:old-a"),
            "no other global entry leaks into B: {bucket_b:?}"
        );
        assert_eq!(
            bucket_b
                .get("g:only-b")
                .and_then(|e| e.latest_stable.as_deref()),
            Some("3.0.0")
        );
        assert!(bucket_b.contains_key("g:hit"));
        // Bucket A keeps exactly A's references.
        let bucket_a = load_project_cache("/p/a").expect("bucket A intact");
        assert!(!bucket_a.contains_key("g:only-b"));
        // Global lookup channel unchanged (serves both projects).
        let global = load_cache();
        assert!(global.contains_key("g:only-a") && global.contains_key("g:only-b"));
    }

    /// A cache-hit-only scan (no network, nothing fetched) still writes the
    /// project snapshot, so the MCP bucket reflects the current references.
    #[test]
    fn check_files_cache_hit_only_scan_writes_the_project_bucket() {
        let mock = MockHost::install().with_capabilities(&["storage"]);
        save_cache(&fresh_cache_with("g:hit", "5.0.0"));
        let files = vec![(
            "/p/b/module.yaml".to_string(),
            "dependencies:\n  - g:hit:1.0.0\n".to_string(),
        )];
        let read = |_p: &str| None;
        let summary = check_files(
            &files,
            &FakeClient::new(),
            false,
            true,
            unix_ms().unwrap_or(0),
            &read,
            Some("/p/b"),
        );
        assert_eq!(summary.modules_updated, 0, "everything was a cache hit");
        let bucket = load_project_cache("/p/b").expect("bucket saved without fetches");
        assert_eq!(bucket.len(), 1);
        assert_eq!(
            bucket.get("g:hit").and_then(|e| e.latest_stable.as_deref()),
            Some("5.0.0")
        );
        assert!(mock.tasks().is_empty(), "no fetch, no task");
    }

    /// H1 guard: the cache write and read path also works while a
    /// `host::begin_task` scope is active (where `check_files` saves).
    #[test]
    fn cache_round_trips_inside_task_scope() {
        let _mock = MockHost::install().with_capabilities(&["storage"]);
        let cache = cache_with("g:a", "2.0.0");
        {
            let _task = host::begin_task("test task", false);
            assert!(
                save_cache(&cache),
                "storage writes are allowed in task scope"
            );
            assert_eq!(load_cache(), cache);
        }
        assert_eq!(load_cache(), cache);
    }

    /// Real-file regression ring (never runs in CI): reads the live
    /// `dsm_mobile/libs.versions.toml` (CRLF, Chinese comments, inline table
    /// libraries with quoted module/version.ref and a literal-version entry)
    /// and checks config kind, parsed ref keys/modules, scan/hint key
    /// agreement (H4) and hint production for the three outdated keys seen in
    /// the real host cache. Run with `cargo test real_files_toml_hints -- --ignored --nocapture`.
    #[test]
    #[ignore = "reads a real local project file; run with --ignored on a developer machine"]
    fn real_files_toml_hints() {
        const PATH: &str = "C:/Users/develop/Desktop/workspaces/dsm_mobile/libs.versions.toml";
        let Ok(text) = std::fs::read_to_string(PATH) else {
            eprintln!("[real_files_toml_hints] skipped: {PATH} not present");
            return;
        };
        assert_eq!(config_kind(PATH), Some(ConfigKind::LibsToml));
        // H4: the scan path and the hint path share one extractor and key rule.
        let scan_refs = extract_refs(ConfigKind::LibsToml, &text);
        let hint_refs = toml_refs(&text);
        assert_eq!(scan_refs, hint_refs, "scan and hint refs must be identical");
        let keys: Vec<&str> = scan_refs.iter().map(|r| r.label.as_str()).collect();
        eprintln!(
            "[real_files_toml_hints] keys ({}): {keys:?}",
            scan_refs.len()
        );
        for r in &scan_refs {
            eprintln!(
                "  {} -> module={:?} current={} line={} hint_col={}",
                r.label, r.module, r.current, r.line, r.hint_col
            );
        }
        let expected = [
            ("logback", Some("ch.qos.logback:logback-classic")),
            ("kermit", Some("co.touchlab:kermit")),
            (
                "androidx-activity-compose",
                Some("androidx.activity:activity-compose"),
            ),
            (
                "androidx-core-splashscreen",
                Some("androidx.core:core-splashscreen"),
            ),
            (
                "androidx-lifecycle",
                Some("org.jetbrains.androidx.lifecycle:lifecycle-viewmodel-compose"),
            ),
            (
                "kotlinx-coroutines",
                Some("org.jetbrains.kotlinx:kotlinx-coroutines-swing"),
            ),
            ("koin", Some("io.insert-koin:koin-core")),
            ("koin-compiler-plugin", None),
            ("ktor", Some("io.ktor:ktor-client-okhttp")),
            (
                "kotlinx-serialization-json",
                Some("org.jetbrains.kotlinx:kotlinx-serialization-json"),
            ),
            (
                "androidx-datastore",
                Some("androidx.datastore:datastore-preferences-core"),
            ),
            (
                "multiplatform-settings",
                Some("com.russhwolf:multiplatform-settings"),
            ),
            ("okio", Some("com.squareup.okio:okio")),
            (
                "kotlinx-datetime",
                Some("org.jetbrains.kotlinx:kotlinx-datetime"),
            ),
            ("coil", Some("io.coil-kt.coil3:coil-compose")),
            (
                "androidx-navigation3",
                Some("org.jetbrains.androidx.navigation3:navigation3-ui"),
            ),
        ];
        assert_eq!(scan_refs.len(), expected.len(), "keys: {keys:?}");
        for (key, module) in expected {
            let r = scan_refs
                .iter()
                .find(|r| r.label == key)
                .unwrap_or_else(|| panic!("missing key {key}"));
            assert_eq!(r.module.as_deref(), module, "module for {key}");
        }
        // Synthetic cache matching the three outdated entries found in the
        // live host cache (okio 3.19.0, coil 3.7.0, kotlinx-datetime 0.9.1).
        let mut cache = UpdateCache::new();
        cache.insert("com.squareup.okio:okio".into(), info(Some("3.19.0"), 100));
        cache.insert(
            "io.coil-kt.coil3:coil-compose".into(),
            info(Some("3.7.0"), 100),
        );
        cache.insert(
            "org.jetbrains.kotlinx:kotlinx-datetime".into(),
            info(Some("0.9.1"), 100),
        );
        let hints = toml_hints_with_cache(&text, &cache);
        eprintln!(
            "[real_files_toml_hints] hints ({}): {:?}",
            hints.len(),
            hints
                .iter()
                .map(|h| (h.position.line, h.position.character, h.label.as_str()))
                .collect::<Vec<_>>()
        );
        assert_eq!(hints.len(), 3, "{hints:?}");
        let labels: Vec<&str> = hints.iter().map(|h| h.label.as_str()).collect();
        for label in ["↑ 3.19.0", "↑ 3.7.0", "↑ 0.9.1"] {
            assert!(labels.contains(&label), "missing hint {label}: {labels:?}");
        }
        // H4: hint production and the scan counter agree on the same refs.
        let scan_outdated = outdated_refs(&scan_refs, &cache);
        assert_eq!(scan_outdated.len(), hints.len());
        for (r, _) in &scan_outdated {
            let line = text.lines().nth(r.line as usize).unwrap_or("");
            assert!(
                line.trim_start().starts_with(&format!("{} =", r.label)),
                "hint line {} does not start with {}: {line:?}",
                r.line,
                r.label
            );
        }
        let empty = UpdateCache::new();
        assert!(
            modules_to_fetch(&scan_refs, &empty, false, 0)
                .contains(&("com.squareup.okio".into(), "okio".into()))
        );
    }

    /// Real-file regression ring for the catalog code action: reads the live
    /// `dsm_mobile/shared/module.yaml` and `dsm_mobile/libs.versions.toml`
    /// through an absolute-path disk read closure (what the host's
    /// `Project::read_file` returns in production) and asks for the code
    /// action on the `$libs.okio` line. Run with
    /// `cargo test real_files_module_catalog_code_action -- --ignored --nocapture`.
    #[test]
    #[ignore = "reads a real local project file; run with --ignored on a developer machine"]
    fn real_files_module_catalog_code_action() {
        const MODULE: &str = "C:/Users/develop/Desktop/workspaces/dsm_mobile/shared/module.yaml";
        const TOML: &str = "C:/Users/develop/Desktop/workspaces/dsm_mobile/libs.versions.toml";
        let (Ok(text), Ok(_toml_text)) = (
            std::fs::read_to_string(MODULE),
            std::fs::read_to_string(TOML),
        ) else {
            eprintln!("[real_files_module_catalog_code_action] skipped: dsm_mobile not present");
            return;
        };
        let read = |p: &str| std::fs::read_to_string(p).ok();
        // Real host cache had entries for the outdated modules seen in the
        // module.yaml inlay log (okio 3.19.0 among them).
        let mut cache = UpdateCache::new();
        cache.insert("com.squareup.okio:okio".into(), info(Some("3.19.0"), 100));
        cache.insert(
            "io.coil-kt.coil3:coil-compose".into(),
            info(Some("3.7.0"), 100),
        );
        cache.insert(
            "io.coil-kt.coil3:coil-network-ktor3".into(),
            info(Some("3.7.0"), 100),
        );
        cache.insert(
            "org.jetbrains.kotlinx:kotlinx-datetime".into(),
            info(Some("0.9.1"), 100),
        );
        let _mock = MockHost::install().with_capabilities(&["storage"]);
        assert!(save_cache(&cache));
        let line = text
            .lines()
            .position(|l| l.contains("$libs.okio"))
            .expect("module.yaml must reference $libs.okio") as u32;
        let refs = module_catalog_refs(MODULE, &text, &read);
        eprintln!(
            "[real_files_module_catalog_code_action] module catalog refs={} okio_line={line}",
            refs.len()
        );
        for r in &refs {
            let c = r.catalog.as_ref().expect("catalog target");
            eprintln!(
                "  line={} label={} module={:?} current={} target={}:{}..{} [{}:{}]",
                r.line,
                r.label,
                r.module,
                r.current,
                c.path,
                c.version_start,
                c.version_end,
                c.line,
                c.version_key
            );
        }
        let sel = Range::new(Position::new(line, 0), Position::new(line, 0));
        let actions = code_actions_for_module(MODULE, &text, sel, &read);
        eprintln!(
            "[real_files_module_catalog_code_action] actions on line {line} ({}):",
            actions.len()
        );
        for a in &actions {
            eprintln!(
                "  title={:?} kind={:?} edits={:?}",
                a.title, a.kind, a.edits
            );
        }
        let upgrade = actions
            .iter()
            .find(|a| a.title == "Upgrade to 3.19.0")
            .unwrap_or_else(|| panic!("missing okio upgrade action: {actions:?}"));
        assert_eq!(upgrade.edits.len(), 1);
        assert_eq!(upgrade.edits[0].0, TOML);
        let edit = &upgrade.edits[0].1[0];
        assert_eq!(edit.text, "3.19.0");
        assert_eq!(edit.range.start.character, 8);
    }
}
