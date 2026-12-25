//! klibs.io Kotlin Multiplatform library search (plugin-only feature).
//!
//! Neither the official JetBrains plugin nor the Kotlin Toolchain CLI has a
//! library browser, so this is an enhancement owned by this plugin (documented
//! as such in README / CHANGELOG). Two entry points share one flow:
//!
//! 1. a code action ("Add library from klibs.io…") on `module.yaml`
//!    dependency lists and the `[libraries]` section of `libs.versions.toml`;
//!    resolve stashes the write target in host storage and arms a 250 ms
//!    `klibs-insert` timer so the search picker opens directly from the
//!    timer's event context (where `ui.pick-search` is allowed). If the host
//!    still refuses the picker there, a notification with a **Search klibs.io**
//!    button runs the command with an `insert:<path>[:line]` argument;
//! 2. the `kt-klibs-search` command, which also works without a focused
//!    `module.yaml` (it picks a module from the project model).
//!
//! API contract (read from the official frontend, `JetBrains/klibs-io`
//! `frontend/src/app/api.ts` + `types.ts`):
//! - `POST /search/projects?page=N&limit=M` with a JSON body
//!   `{query?, owner?, sortBy, tags, markers, targetGroupFilters}`;
//! - `GET /project/{owner}/{name}/packages` → `PackageOverview[]`;
//! - `GET /package/{group}/{artifact}/versions` → `PackageOverview[]`.
//!
//! Verified live against `https://api.klibs.io` (all three endpoints return
//! HTTP 200 JSON). Only read-only requests run, and only inside the two
//! user-triggered entry points above — never in completion, diagnostics or any
//! background path. Requires the optional `net:api.klibs.io` capability; when
//! it is not granted a search error stays retryable inside the picker (with
//! grant instructions) instead of closing it. Requests are bounded (10 s each)
//! and a `tasks.begin` task started before the
//! search picker opens covers the whole interaction; the host excludes the
//! time waiting for the user. The searchable picker searches while the user
//! types and pages results with an opaque cursor (`limit=20` per page).
//!
//! The pure helpers (JSON parsing, platform mapping, version selection,
//! dependency/catalog insertion, entry-name derivation) are unit-tested with
//! inline fixtures; no test touches the network.

use openidea_plugin::providers::{CodeAction, Document};
use openidea_plugin::{
    Error, HttpRequest, Invocation, NotificationAction, NotificationLevel, PickItem, PickPage,
    Position, Range, StatusItem, TextEdit, host,
};
use std::collections::BTreeMap;

// ------------------------------------------------------------- constants ---

/// klibs.io REST API base (reached through the optional `net:api.klibs.io`).
pub const API_BASE: &str = "https://api.klibs.io";

/// Website URL used for the fallback "Open klibs.io" guidance.
pub const KLIBS_HOME_URL: &str = "https://klibs.io/";

/// Command id declared in `plugin.toml`.
pub const COMMAND_ID: &str = "kt-klibs-search";

/// Code-action title (the trailing ellipsis signals an interactive flow).
pub const ACTION_TITLE: &str = "Add library from klibs.io…";

/// `CodeAction.data` prefixes; the trailing line pins the dependency block for
/// module.yaml actions.
pub const DATA_MODULE_PREFIX: &str = "klibs:module:";
pub const DATA_TOML_PREFIX: &str = "klibs:toml:";

/// Command arguments used by notification action buttons.
const OPEN_SITE_ARG: &str = "open-site";
const OPEN_PERMISSIONS_ARG: &str = "open-permissions";

/// Prefix of the launcher argument carrying the file to write (and the cursor
/// line for `module.yaml`): `insert:<path>[:line]`.
const INSERT_ARG_PREFIX: &str = "insert:";

/// Host-storage key holding the write target stashed by a resolved code action.
const PENDING_INSERT_KEY: &str = "klibs.pending-insert";

/// Timer id armed by resolve; its event opens the search picker directly.
pub const INSERT_TIMER_ID: &str = "klibs-insert";

/// Delay between code-action resolution and the picker (`events.schedule`
/// minimum, wit `MIN_TIMER_MS` = 250 ms).
const INSERT_DELAY_MS: u32 = 250;

/// Per-request `net.fetch` timeout, shared by the code-action resolve path and
/// the command path. Measured slowest klibs.io endpoint (`GET .../versions`)
/// takes 5.6-6.3 s; 10 s leaves headroom, and three sequential requests stay
/// inside the 60 s task budget.
const REQUEST_TIMEOUT_MS: u32 = 10_000;

/// Search page size (the searchable picker loads further pages on demand).
const SEARCH_LIMIT: u32 = 20;

/// Shorter queries (after trimming) return an empty page without a request.
const SEARCH_MIN_QUERY_CHARS: usize = 2;

/// Title of the integrated search-and-select library picker.
const SEARCH_TITLE: &str = "klibs.io: search Kotlin Multiplatform libraries";

/// Prefix of the opaque continuation cursor passed back by the picker for
/// "Load more"; the payload is the 1-based page number of the next page.
const SEARCH_CURSOR_PREFIX: &str = "page:";

/// Sanity cap for a response body (the API's largest list is well below it).
const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;

/// klibs.io `Platform` enum values (official `types.ts` order used by the UI).
pub const PLATFORMS: [&str; 6] = ["androidJvm", "common", "js", "jvm", "native", "wasm"];

/// Backend target groups that belong to the `native` platform.
const NATIVE_GROUPS: [&str; 7] = [
    "AndroidNative",
    "IOS",
    "Linux",
    "MacOS",
    "TvOS",
    "WatchOS",
    "Windows",
];

/// Backend target group names for the website's `other` filter.
const OTHER_GROUPS: [&str; 5] = ["Linux", "MacOS", "TvOS", "WatchOS", "Windows"];

// ------------------------------------------------------ command argument ---

/// Decoded `insert:<path>[:line]` command argument: the write target handed
/// over by a code action, independent of the window's focused editor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InsertTarget {
    pub path: String,
    pub line: Option<u32>,
}

/// Encode the write target for the `kt-klibs-search` command.
pub fn encode_insert_arg(path: &str, line: Option<u32>) -> String {
    let path = path.replace('\\', "/");
    match line {
        Some(line) => format!("{INSERT_ARG_PREFIX}{path}:{line}"),
        None => format!("{INSERT_ARG_PREFIX}{path}"),
    }
}

/// Decode an `insert:<path>[:line]` command argument.
///
/// The line suffix is recognized only when it is a run of digits after the
/// last colon; a drive-letter colon (`C:/...`) is part of the path. Anything
/// else after a colon is rejected so a malformed line never turns into a bogus
/// file path.
pub fn parse_insert_arg(arg: &str) -> Option<InsertTarget> {
    let rest = arg.strip_prefix(INSERT_ARG_PREFIX)?;
    if rest.is_empty() || rest.chars().any(|c| c.is_control()) {
        return None;
    }
    let (path, line) = if let Some((head, tail)) = rest.rsplit_once(':') {
        if !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) {
            (head, Some(tail.parse::<u32>().ok()?))
        } else if tail.is_empty() {
            return None;
        } else if head.len() == 1
            && head.as_bytes()[0].is_ascii_alphabetic()
            && (tail.starts_with('/') || tail.starts_with('\\'))
        {
            (rest, None)
        } else {
            return None;
        }
    } else {
        (rest, None)
    };
    if path.is_empty() {
        return None;
    }
    Some(InsertTarget {
        path: path.replace('\\', "/"),
        line,
    })
}

// ---------------------------------------------------------------- errors ---

/// Failure modes of the klibs.io client. Cancellation is quiet; everything
/// else becomes a notification with no blocking dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KlibsError {
    /// `net:api.klibs.io` was not granted.
    Denied,
    /// The user cancelled a task or the host cancelled the call.
    Cancelled,
    /// Transport failure (timeout, DNS, ...).
    Network(String),
    /// Non-2xx HTTP status.
    Http { status: u16, detail: String },
    /// Unparseable or malformed response.
    Parse(String),
    /// Valid response with no result.
    Empty(String),
    /// Invalid input or write failure.
    Invalid(String),
}

impl std::fmt::Display for KlibsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KlibsError::Denied => f.write_str("net:api.klibs.io permission is not granted"),
            KlibsError::Cancelled => f.write_str("cancelled"),
            KlibsError::Network(m) => write!(f, "klibs.io request failed: {m}"),
            KlibsError::Http { status, detail } if detail.is_empty() => {
                write!(f, "klibs.io returned HTTP {status}")
            }
            KlibsError::Http { status, detail } => {
                write!(f, "klibs.io returned HTTP {status}: {detail}")
            }
            KlibsError::Parse(m) => write!(f, "klibs.io returned an unexpected response: {m}"),
            KlibsError::Empty(m) => f.write_str(m),
            KlibsError::Invalid(m) => f.write_str(m),
        }
    }
}

pub type KResult<T> = std::result::Result<T, KlibsError>;

impl From<Error> for KlibsError {
    fn from(e: Error) -> Self {
        match e {
            Error::Cancelled => KlibsError::Cancelled,
            Error::Denied(cap) if cap.contains("net:") => KlibsError::Denied,
            other => KlibsError::Invalid(other.to_string()),
        }
    }
}

// ------------------------------------------------------------ API types ----

/// One project in a klibs.io search result (official `ProjectSearchResults`;
/// unknown new fields are ignored).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProjectSearchResult {
    pub id: Option<i64>,
    pub name: String,
    pub description: Option<String>,
    pub scm_link: String,
    pub scm_stars: i64,
    pub owner_type: Option<String>,
    pub owner_login: String,
    pub license_name: Option<String>,
    pub latest_release_version: Option<String>,
    pub latest_release_published_at_millis: Option<i64>,
    pub target_groups: BTreeMap<String, Vec<String>>,
    pub tags: Vec<String>,
    pub markers: Vec<String>,
    pub dependent_count: Option<u32>,
}

/// One package / package version (official `PackageOverview`). The packages
/// endpoint and the versions endpoint share this shape.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PackageOverview {
    pub id: Option<i64>,
    pub group_id: String,
    pub artifact_id: String,
    pub version: Option<String>,
    pub released_at_millis: Option<i64>,
    pub description: Option<String>,
    pub target_groups: BTreeMap<String, Vec<String>>,
}

/// `targetGroupFilters` request shape: a list of maps (entries are AND-ed,
/// groups inside one entry are OR-ed; empty targets = any target in the group).
pub type TargetGroupFilters = Vec<BTreeMap<String, Vec<String>>>;

// ----------------------------------------------------------- transport -----

/// Raw HTTP response for the injectable client.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

/// Minimal HTTP transport so the request/parse logic stays testable.
pub trait HttpClient {
    fn request(&self, method: &str, url: &str, body: Option<&str>) -> KResult<RawResponse>;

    /// Per-request timeout this client applies, for diagnostics logging.
    fn timeout_ms(&self) -> Option<u32> {
        None
    }
}

/// Production transport backed by `host::fetch` (`net:api.klibs.io`).
pub struct NetClient {
    pub timeout_ms: u32,
}

impl HttpClient for NetClient {
    fn timeout_ms(&self) -> Option<u32> {
        Some(self.timeout_ms)
    }

    fn request(&self, method: &str, url: &str, body: Option<&str>) -> KResult<RawResponse> {
        let mut req = if method.eq_ignore_ascii_case("POST") {
            HttpRequest::post(url, body.unwrap_or("").as_bytes().to_vec())
        } else {
            HttpRequest::get(url)
        };
        req.headers
            .push(("Accept".into(), "application/json".into()));
        if method.eq_ignore_ascii_case("POST") {
            req.headers
                .push(("Content-Type".into(), "application/json".into()));
        }
        req.timeout_ms = Some(self.timeout_ms);
        match host::fetch(&req) {
            Ok(resp) => Ok(RawResponse {
                status: resp.status,
                body: resp.body,
            }),
            Err(Error::Denied(_)) => Err(KlibsError::Denied),
            Err(Error::Cancelled) => Err(KlibsError::Cancelled),
            Err(Error::Failed(m))
                if m.to_ascii_lowercase().contains("denied")
                    || m.to_ascii_lowercase().contains("not granted") =>
            {
                Err(KlibsError::Denied)
            }
            Err(e) => Err(KlibsError::Network(e.to_string())),
        }
    }
}

/// Failure category used in the `[kc-klibs]` stderr trace. Timeouts surface as
/// transport errors; classify them by the host's error wording.
fn error_category(err: &KlibsError) -> &'static str {
    match err {
        KlibsError::Denied => "denied",
        KlibsError::Cancelled => "cancelled",
        KlibsError::Network(m) => {
            let lower = m.to_ascii_lowercase();
            if lower.contains("timed out")
                || lower.contains("timeout")
                || lower.contains("deadline")
            {
                "timeout"
            } else {
                "network"
            }
        }
        KlibsError::Http { .. } => "http",
        KlibsError::Parse(_) => "parse",
        KlibsError::Empty(_) => "empty",
        KlibsError::Invalid(_) => "invalid",
    }
}

fn log_failure(err: &KlibsError) {
    eprintln!(
        "[kc-klibs] failed ({}): {}",
        error_category(err),
        clean_text(&err.to_string())
    );
}

fn api_call(
    client: &dyn HttpClient,
    method: &str,
    path: &str,
    body: Option<&str>,
) -> KResult<Vec<u8>> {
    let url = format!("{API_BASE}{path}");
    let timeout = client
        .timeout_ms()
        .map_or_else(|| "default".to_string(), |ms| format!("{ms}ms"));
    eprintln!("[kc-klibs] request {method} {url} timeout={timeout}");
    let started = std::time::Instant::now();
    let resp = match client.request(method, &url, body) {
        Ok(resp) => resp,
        Err(e) => {
            eprintln!(
                "[kc-klibs] request errored after {}ms",
                started.elapsed().as_millis()
            );
            log_failure(&e);
            return Err(e);
        }
    };
    let elapsed = started.elapsed().as_millis();
    eprintln!(
        "[kc-klibs] response {method} {url} status={} elapsed={elapsed}ms",
        resp.status
    );
    if !(200..300).contains(&resp.status) {
        let preview: String = String::from_utf8_lossy(&resp.body[..resp.body.len().min(200)])
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        let err = KlibsError::Http {
            status: resp.status,
            detail: preview.trim().to_string(),
        };
        log_failure(&err);
        return Err(err);
    }
    if resp.body.len() > MAX_BODY_BYTES {
        let err = KlibsError::Parse("response body is too large".into());
        log_failure(&err);
        return Err(err);
    }
    Ok(resp.body)
}

fn parse_body<T>(bytes: Vec<u8>, parse: fn(&str) -> KResult<T>) -> KResult<T> {
    let Ok(text) = String::from_utf8(bytes) else {
        let err = KlibsError::Parse("response is not valid UTF-8".into());
        log_failure(&err);
        return Err(err);
    };
    match parse(&text) {
        Ok(value) => Ok(value),
        Err(e) => {
            log_failure(&e);
            Err(e)
        }
    }
}

// ------------------------------------------------------ request building ---

/// URL-encode one path segment (owner / project / group / artifact names).
pub fn encode_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Backend target groups for one Kotlin Toolchain / klibs platform name.
/// Unknown or unfilterable names (e.g. `common`) yield no groups; the caller
/// then drops that platform from the server-side filter.
fn groups_for_platform(platform: &str) -> &'static [&'static str] {
    match platform.trim().to_ascii_lowercase().as_str() {
        "android" | "androidjvm" => &["AndroidJvm", "AndroidNative"],
        "jvm" | "desktop" => &["JVM"],
        "js" | "javascript" => &["JavaScript"],
        "wasm" | "wasmjs" | "wasmwasi" => &["Wasm"],
        "ios" => &["IOS"],
        "apple" => &["IOS", "MacOS", "TvOS", "WatchOS"],
        "macos" | "macosx64" | "macosarm64" => &["MacOS"],
        "tvos" | "tvosarm64" | "tvosx64" | "tvossimulatorarm64" => &["TvOS"],
        "watchos"
        | "watchosarm32"
        | "watchosarm64"
        | "watchosdevicearm64"
        | "watchossimulatorarm64"
        | "watchosx64"
        | "watchosx86" => &["WatchOS"],
        "linux" | "linuxx64" | "linuxarm64" => &["Linux"],
        "mingw" | "mingwx64" | "windows" => &["Windows"],
        "androidnative" | "androidnativearm32" | "androidnativearm64" | "androidnativex64"
        | "androidnativex86" => &["AndroidNative"],
        "native" => &NATIVE_GROUPS,
        "other" => &OTHER_GROUPS,
        _ => &[],
    }
}

/// Map platform names (module `product.platforms` values or klibs platform
/// enum ids) to the API's `targetGroupFilters` shape. One entry per usable
/// platform (entries are AND-ed by the backend); a platform without a backend
/// target group (such as `common`) contributes no filter.
pub fn platform_filter_entries(platforms: &[String]) -> TargetGroupFilters {
    let mut out: TargetGroupFilters = Vec::new();
    for p in platforms {
        let groups = groups_for_platform(p);
        if groups.is_empty() {
            continue;
        }
        let map: BTreeMap<String, Vec<String>> = groups
            .iter()
            .map(|g| ((*g).to_string(), Vec::new()))
            .collect();
        if !out.iter().any(|m| m == &map) {
            out.push(map);
        }
    }
    out
}

/// JSON body for `POST /search/projects` (official `toSearchProjectsRequest`).
pub fn search_request_body(query: &str, filters: &TargetGroupFilters) -> serde_json::Value {
    let target_group_filters: Vec<serde_json::Value> = filters
        .iter()
        .map(|entry| {
            let mut map = serde_json::Map::new();
            for (group, targets) in entry {
                map.insert(
                    group.clone(),
                    serde_json::Value::Array(
                        targets
                            .iter()
                            .map(|t| serde_json::Value::String(t.clone()))
                            .collect(),
                    ),
                );
            }
            serde_json::Value::Object(map)
        })
        .collect();
    serde_json::json!({
        "query": query,
        "sortBy": "relevance",
        "tags": [],
        "markers": [],
        "targetGroupFilters": target_group_filters,
    })
}

// --------------------------------------------------------------- parsing ---

/// Parse a project search response body.
pub fn parse_project_search(json: &str) -> KResult<Vec<ProjectSearchResult>> {
    let mut items: Vec<ProjectSearchResult> = serde_json::from_str(json)
        .map_err(|e| KlibsError::Parse(format!("invalid project search response: {e}")))?;
    items.retain(|p| !p.name.trim().is_empty() && !p.owner_login.trim().is_empty());
    Ok(items)
}

/// Parse a package list / version list response body.
pub fn parse_package_overviews(json: &str) -> KResult<Vec<PackageOverview>> {
    let items: Vec<PackageOverview> = serde_json::from_str(json)
        .map_err(|e| KlibsError::Parse(format!("invalid package response: {e}")))?;
    Ok(items)
}

/// klibs.io platform ids derived from backend `targetGroups` keys, in the
/// official `Platform` enum order (`PLATFORMS`).
pub fn platforms_from_target_groups(groups: &BTreeMap<String, Vec<String>>) -> Vec<String> {
    let mut found = [false; 6];
    for group in groups.keys() {
        match group.as_str() {
            "AndroidJvm" => found[0] = true,
            "Unknown" => found[1] = true,
            "JavaScript" => found[2] = true,
            "JVM" => found[3] = true,
            "AndroidNative" | "IOS" | "Linux" | "MacOS" | "TvOS" | "WatchOS" | "Windows" => {
                found[4] = true
            }
            "Wasm" => found[5] = true,
            _ => {}
        }
    }
    PLATFORMS
        .iter()
        .enumerate()
        .filter(|(i, _)| found[*i])
        .map(|(_, p)| (*p).to_string())
        .collect()
}

/// Human-readable label for a klibs.io platform id.
pub fn platform_display(platform: &str) -> &str {
    match platform {
        "androidJvm" => "Android JVM",
        "common" => "Common",
        "js" => "JS",
        "jvm" => "JVM",
        "native" => "Kotlin/Native",
        "wasm" => "Wasm",
        other => other,
    }
}

fn platforms_label(groups: &BTreeMap<String, Vec<String>>) -> String {
    platforms_from_target_groups(groups)
        .iter()
        .map(|p| platform_display(p))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Deduplicate packages by `groupId:artifactId`, keeping the first entry.
pub fn dedupe_packages(packages: Vec<PackageOverview>) -> Vec<PackageOverview> {
    let mut out: Vec<PackageOverview> = Vec::new();
    for pkg in packages {
        if !out
            .iter()
            .any(|p| p.group_id == pkg.group_id && p.artifact_id == pkg.artifact_id)
        {
            out.push(pkg);
        }
    }
    out
}

/// Collect the distinct version strings of a version list in API order.
pub fn distinct_versions(versions: &[PackageOverview]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for v in versions {
        let Some(version) = v
            .version
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        if !out.iter().any(|existing| existing == version) {
            out.push(version.to_string());
        }
    }
    out
}

/// Whether a version string looks like a plain stable release (digits and
/// dots only; pre-releases such as `1.0.0-RC1` / `0.15.0-dev-1` are excluded).
pub fn is_stable_version(version: &str) -> bool {
    let v = version.trim();
    !v.is_empty()
        && v.chars().all(|c| c.is_ascii_digit() || c == '.')
        && v.chars().any(|c| c.is_ascii_digit())
}

/// Default version for the picker: the preferred stable version when the API
/// offers one and it appears in the list, else the first stable version, else
/// the first version at all.
pub fn latest_stable_version(versions: &[String], preferred: Option<&str>) -> Option<String> {
    if let Some(p) = preferred.map(str::trim).filter(|p| is_stable_version(p))
        && versions.iter().any(|v| v == p)
    {
        return Some(p.to_string());
    }
    versions
        .iter()
        .find(|v| is_stable_version(v))
        .cloned()
        .or_else(|| versions.first().cloned())
}

fn clean_text(s: &str) -> String {
    let mut out = String::new();
    let mut pending_space = false;
    for ch in s.chars() {
        if ch.is_whitespace() || ch.is_control() {
            if !out.is_empty() {
                pending_space = true;
            }
        } else {
            if pending_space {
                out.push(' ');
                pending_space = false;
            }
            out.push(ch);
        }
    }
    out.trim().to_string()
}

fn truncate_chars(s: &str, max: usize) -> String {
    let mut out = String::new();
    for (count, ch) in s.chars().enumerate() {
        if count >= max {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

// ----------------------------------------------------------- coordinates ---

/// Validate the three coordinate parts and return `group:artifact:version`.
/// Rejects empty parts and characters that could break YAML/TOML syntax.
pub fn maven_coordinate(group: &str, artifact: &str, version: &str) -> Option<String> {
    let allowed = |s: &str, allow_plus: bool| {
        !s.is_empty()
            && s.chars().all(|c| {
                c.is_ascii_alphanumeric()
                    || matches!(c, '.' | '-' | '_')
                    || (allow_plus && c == '+')
            })
    };
    if !allowed(group, false) || !allowed(artifact, false) || !allowed(version, true) {
        return None;
    }
    Some(format!("{group}:{artifact}:{version}"))
}

// ------------------------------------------------------- catalog naming ----

/// Derive a TOML catalog entry name from an artifact id, avoiding collisions
/// with existing entries (`-2`, `-3`, … suffixes).
pub fn catalog_entry_name(artifact: &str, existing: &[String]) -> String {
    let mut base: String = artifact
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '-'
            }
        })
        .collect();
    while base.starts_with(['-', '.', '_']) {
        base.remove(0);
    }
    while base.ends_with(['-', '.', '_']) {
        base.pop();
    }
    if base.is_empty() {
        base.push_str("library");
    }
    if !existing.iter().any(|k| k == &base) {
        return base;
    }
    let mut n = 2usize;
    loop {
        let candidate = format!("{base}-{n}");
        if !existing.iter().any(|k| k == &candidate) {
            return candidate;
        }
        n += 1;
    }
}

/// `$libs.` reference for a catalog entry name (Gradle-style separator
/// folding: `-`, `_` and `.` become dots).
pub fn catalog_reference(name: &str) -> String {
    let segments: Vec<&str> = name
        .split(['-', '_', '.'])
        .filter(|s| !s.is_empty())
        .collect();
    format!("$libs.{}", segments.join("."))
}

fn catalog_existing_names(text: &str) -> Vec<String> {
    crate::completion::declared_toml_library_keys(text)
}

// ----------------------------------------------------------- text edits ----

/// Newline style of a file (CRLF when any `\r\n` occurs, LF otherwise).
pub fn detect_newline(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

fn utf16_len(s: &str) -> u32 {
    s.encode_utf16().count() as u32
}

/// Byte offset of a (line, UTF-16 column) position (CRLF aware).
fn offset_of_position(text: &str, pos: Position) -> usize {
    let mut line_start = 0usize;
    let mut current = 0u32;
    for chunk in text.split_inclusive('\n') {
        if current == pos.line {
            break;
        }
        line_start += chunk.len();
        current += 1;
    }
    if current < pos.line {
        return text.len();
    }
    let rest = &text[line_start..];
    let line = rest.split('\n').next().unwrap_or("");
    let line = line.strip_suffix('\r').unwrap_or(line);
    let mut u16_off = 0u32;
    let mut byte = 0usize;
    for ch in line.chars() {
        if u16_off >= pos.character {
            break;
        }
        u16_off += ch.len_utf16() as u32;
        byte += ch.len_utf8();
    }
    line_start + byte
}

/// Apply one non-overlapping edit to `text` (shared by the command path,
/// which writes complete file texts).
pub fn apply_text_edit(text: &str, edit: &TextEdit) -> String {
    let mut start = offset_of_position(text, edit.range.start);
    let mut end = offset_of_position(text, edit.range.end);
    if start > end {
        std::mem::swap(&mut start, &mut end);
    }
    let end = end.min(text.len());
    let start = start.min(end);
    format!("{}{}{}", &text[..start], edit.text, &text[end..])
}

/// Insert `content` (no line terminator) as a new line after `line_idx`,
/// matching the file's newline style. `line_idx` is 0-based and refers to a
/// line in `text.lines()`.
fn insert_after_line_edit(text: &str, line_idx: usize, content: &str) -> TextEdit {
    let eol = detect_newline(text);
    let line_count = text.lines().count();
    let pos = Position::new((line_idx + 1) as u32, 0);
    let at_unterminated_eof =
        !text.is_empty() && !text.ends_with('\n') && line_idx + 1 >= line_count;
    let insert = if at_unterminated_eof {
        format!("{eol}{content}")
    } else {
        format!("{content}{eol}")
    };
    TextEdit {
        range: Range {
            start: pos,
            end: pos,
        },
        text: insert,
    }
}

// -------------------------------------------------- module.yaml insertion ---

/// True for top-level dependency-list keys (`dependencies`, `test-dependencies`
/// and their `@platform` variants).
pub fn is_dependency_top_key(key: &str) -> bool {
    let base = key.split('@').next().unwrap_or(key);
    base == "dependencies" || base == "test-dependencies"
}

struct TopLine<'a> {
    idx: usize,
    key: &'a str,
    rest: &'a str,
}

fn top_level_lines<'a>(lines: &'a [&'a str]) -> Vec<TopLine<'a>> {
    let mut out = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        if line.starts_with(' ') || line.starts_with('\t') {
            continue;
        }
        let trimmed = line.trim_end();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
            continue;
        }
        let Some((key, rest)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim();
        if key.is_empty()
            || !key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '@' | '+'))
        {
            continue;
        }
        out.push(TopLine {
            idx,
            key,
            rest: rest.trim(),
        });
    }
    out
}

struct DepBlock<'a> {
    key_line: usize,
    end_line: usize,
    inline_empty: bool,
    item_lines: Vec<usize>,
    first_indent: Option<&'a str>,
}

fn dependency_blocks(text: &str) -> Vec<DepBlock<'_>> {
    let lines: Vec<&str> = text.lines().collect();
    let tops = top_level_lines(&lines);
    let mut out = Vec::new();
    for (n, top) in tops.iter().enumerate() {
        if !is_dependency_top_key(top.key) {
            continue;
        }
        let token = top.rest.split_whitespace().next().unwrap_or("");
        let (inline_empty, block_ok) = if token.is_empty() || token.starts_with('#') {
            (false, true)
        } else if top.rest.trim().starts_with("[]") {
            (true, true)
        } else {
            (false, false)
        };
        if !block_ok {
            continue;
        }
        let end_line = tops.get(n + 1).map(|t| t.idx).unwrap_or(lines.len());
        let mut item_lines = Vec::new();
        let mut first_indent = None;
        for (idx, line) in lines.iter().enumerate().take(end_line).skip(top.idx + 1) {
            let t = line.trim_start();
            if t.starts_with("- ") || t == "-" {
                if first_indent.is_none() {
                    let ws = line.len() - line.trim_start().len();
                    first_indent = Some(&line[..ws]);
                }
                item_lines.push(idx);
            }
        }
        out.push(DepBlock {
            key_line: top.idx,
            end_line,
            inline_empty,
            item_lines,
            first_indent,
        });
    }
    out
}

/// Text edit inserting `group:artifact:version` into a dependency list.
///
/// The list containing `cursor_line` wins; without one (or when the cursor is
/// not inside a dependency list) the first dependency list is used. A missing
/// dependency list is created at the end of the file. Existing line endings
/// and list-item indentation are preserved.
pub fn module_dependency_edit(text: &str, coord: &str, cursor_line: Option<u32>) -> TextEdit {
    let eol = detect_newline(text);
    let blocks = dependency_blocks(text);
    let target = cursor_line
        .and_then(|c| {
            blocks
                .iter()
                .find(|b| (b.key_line as u32) <= c && c < b.end_line as u32)
        })
        .or_else(|| blocks.first());
    if let Some(block) = target {
        if block.inline_empty {
            let lines: Vec<&str> = text.lines().collect();
            let line = lines[block.key_line];
            let colon = line.find(':').unwrap_or(line.len());
            let prefix = &line[..=colon.min(line.len().saturating_sub(1))];
            let start_col = utf16_len(prefix);
            let end_col = utf16_len(line.trim_end()).max(start_col);
            return TextEdit {
                range: Range {
                    start: Position::new(block.key_line as u32, start_col),
                    end: Position::new(block.key_line as u32, end_col),
                },
                text: format!("{eol}  - {coord}"),
            };
        }
        if let Some(&last) = block.item_lines.last() {
            let indent = block.first_indent.unwrap_or("  ");
            return insert_after_line_edit(text, last, &format!("{indent}- {coord}"));
        }
        return insert_after_line_edit(text, block.key_line, &format!("  - {coord}"));
    }
    // No dependency list at all: append a fresh `dependencies:` block.
    let pos = Position::new(text.lines().count() as u32, 0);
    let insertion = if text.is_empty() || text.ends_with('\n') {
        format!("dependencies:{eol}  - {coord}{eol}")
    } else {
        format!("{eol}dependencies:{eol}  - {coord}{eol}")
    };
    TextEdit {
        range: Range {
            start: pos,
            end: pos,
        },
        text: insertion,
    }
}

/// Full new text after inserting a dependency (command path).
pub fn insert_module_dependency(text: &str, coord: &str, cursor_line: Option<u32>) -> String {
    apply_text_edit(text, &module_dependency_edit(text, coord, cursor_line))
}

/// Whether the cursor line sits inside a dependency list block.
fn selection_in_dependency_area(text: &str, line: u32) -> bool {
    dependency_blocks(text)
        .iter()
        .any(|b| (b.key_line as u32) <= line && line < b.end_line as u32)
}

// ---------------------------------------------- libs.versions.toml edits ---

/// Whether `line` (0-based) lies in the `[libraries]` table (including its
/// `[libraries.<name>]` sub-tables).
pub fn toml_in_libraries_section(text: &str, line: u32) -> bool {
    let mut in_libraries = false;
    for (i, raw) in text.lines().enumerate() {
        let t = raw.trim();
        if t.starts_with('[') {
            let inner = t.trim_start_matches('[').trim_end_matches(']').trim();
            in_libraries = inner == "libraries" || inner.starts_with("libraries.");
        }
        if i as u32 == line {
            return in_libraries;
        }
        if i as u32 > line {
            break;
        }
    }
    false
}

/// Text edit appending a catalog entry
/// `name = { module = "group:artifact", version = "x.y.z" }` to the
/// `[libraries]` table (before the next section header; a missing table is
/// created at the end of the file).
pub fn toml_library_edit(
    text: &str,
    entry_name: &str,
    group: &str,
    artifact: &str,
    version: &str,
) -> TextEdit {
    let eol = detect_newline(text);
    let entry =
        format!("{entry_name} = {{ module = \"{group}:{artifact}\", version = \"{version}\" }}");
    let lines: Vec<&str> = text.lines().collect();
    let mut header: Option<usize> = None;
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        if t.starts_with('[') {
            let inner = t.trim_start_matches('[').trim_end_matches(']').trim();
            if inner == "libraries" && header.is_none() {
                header = Some(i);
            }
        }
    }
    if let Some(h) = header {
        let mut end = lines.len();
        for (i, line) in lines.iter().enumerate().skip(h + 1) {
            if line.trim().starts_with('[') {
                end = i;
                break;
            }
        }
        let mut anchor = h;
        for (i, line) in lines.iter().enumerate().take(end).skip(h + 1) {
            let t = line.trim();
            if !t.is_empty() && !t.starts_with('#') {
                anchor = i;
            }
        }
        return insert_after_line_edit(text, anchor, &entry);
    }
    let mut add = String::new();
    if !text.is_empty() {
        if !text.ends_with('\n') {
            add.push_str(eol);
        }
        add.push_str(eol);
    }
    add.push_str("[libraries]");
    add.push_str(eol);
    add.push_str(&entry);
    add.push_str(eol);
    let pos = Position::new(lines.len() as u32, 0);
    TextEdit {
        range: Range {
            start: pos,
            end: pos,
        },
        text: add,
    }
}

/// Full new text after appending a catalog entry (command path).
pub fn insert_toml_library(
    text: &str,
    entry_name: &str,
    group: &str,
    artifact: &str,
    version: &str,
) -> String {
    apply_text_edit(
        text,
        &toml_library_edit(text, entry_name, group, artifact, version),
    )
}

// --------------------------------------------------------- code actions ----

fn make_action(title: &str, data: String) -> CodeAction {
    CodeAction {
        title: title.to_string(),
        kind: Some("quickfix".into()),
        preferred: false,
        edits: Vec::new(),
        data: Some(data),
    }
}

/// Code actions for `module.yaml`: offered when the cursor is inside a
/// dependency list block.
pub fn code_actions_for_module(_path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    if !selection_in_dependency_area(text, selection.start.line) {
        return Vec::new();
    }
    vec![make_action(
        ACTION_TITLE,
        format!("{DATA_MODULE_PREFIX}{}", selection.start.line),
    )]
}

/// Code actions for `libs.versions.toml`: offered inside the `[libraries]`
/// table. `path` is part of the shared signature; callers gate on the file
/// name via [`is_libs_versions_toml`].
pub fn code_actions_for_toml(_path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    if !toml_in_libraries_section(text, selection.start.line) {
        return Vec::new();
    }
    vec![make_action(
        ACTION_TITLE,
        format!("{DATA_TOML_PREFIX}{}", selection.start.line),
    )]
}

/// True when `path` names a `libs.versions.toml` file.
pub fn is_libs_versions_toml(path: &str) -> bool {
    path.rsplit(['/', '\\'])
        .next()
        .is_some_and(|f| f.eq_ignore_ascii_case("libs.versions.toml"))
}

/// True when the action belongs to this module (needs resolve).
pub fn is_klibs_action(action: &CodeAction) -> bool {
    action
        .data
        .as_deref()
        .is_some_and(|d| d.starts_with(DATA_MODULE_PREFIX) || d.starts_with(DATA_TOML_PREFIX))
}

fn no_edit_action(action: &CodeAction) -> CodeAction {
    CodeAction {
        title: action.title.clone(),
        kind: action.kind.clone(),
        preferred: action.preferred,
        edits: Vec::new(),
        data: None,
    }
}

// ---------------------------------------------------------- UI helpers -----

fn report(task: Option<&host::Task>, message: &str) {
    if let Some(t) = task {
        t.report(0, None, Some(message));
    }
}

fn task_cancelled(task: Option<&host::Task>) -> bool {
    task.is_some_and(|t| t.is_cancelled())
}

/// Status bar item id for the klibs.io network phase.
const STATUS_ITEM_ID: &str = "kotlin-toolchain.klibs";

/// Shows the current klibs.io phase in the status bar and always clears the
/// item on drop, so every exit path (success, cancellation, error, early
/// return) removes it.
struct KlibsStatus {
    shown: bool,
}

impl KlibsStatus {
    fn new() -> Self {
        Self { shown: false }
    }

    fn show(&mut self, text: &str) {
        host::set_status_item(
            STATUS_ITEM_ID,
            &StatusItem {
                text: text.to_string(),
                tooltip: Some("Kotlin Toolchain: klibs.io library search".into()),
                command: None,
            },
        );
        self.shown = true;
    }
}

impl Drop for KlibsStatus {
    fn drop(&mut self) {
        if self.shown {
            host::remove_status_item(STATUS_ITEM_ID);
        }
    }
}

/// Announces one network phase in the task and status bar.
fn phase(task: Option<&host::Task>, status: &mut KlibsStatus, message: &str, status_text: &str) {
    report(task, message);
    status.show(status_text);
}

fn project_summary(p: &ProjectSearchResult) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(desc) = p
        .description
        .as_deref()
        .map(clean_text)
        .filter(|s| !s.is_empty())
    {
        parts.push(truncate_chars(&desc, 160));
    }
    let platforms = platforms_label(&p.target_groups);
    if !platforms.is_empty() {
        parts.push(platforms);
    }
    if let Some(v) = p
        .latest_release_version
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        parts.push(format!("latest {}", v.trim()));
    }
    if let Some(l) = p
        .license_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        parts.push(l.to_string());
    }
    if p.scm_stars > 0 {
        parts.push(format!("★ {}", p.scm_stars));
    }
    parts.join(" · ")
}

fn package_summary(pkg: &PackageOverview) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(v) = pkg
        .version
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        parts.push(format!("latest {v}"));
    }
    let platforms = platforms_label(&pkg.target_groups);
    if !platforms.is_empty() {
        parts.push(platforms);
    }
    if let Some(desc) = pkg
        .description
        .as_deref()
        .map(clean_text)
        .filter(|s| !s.is_empty())
    {
        parts.push(truncate_chars(&desc, 120));
    }
    parts.join(" · ")
}

fn platform_filter_items(module_platforms: &[String]) -> Vec<PickItem> {
    let mut items = Vec::new();
    if !module_platforms.is_empty() {
        items.push(
            PickItem::new(
                "auto",
                &format!("Module platforms ({})", module_platforms.join(", ")),
            )
            .description("Use the platforms this module targets"),
        );
    }
    items.push(PickItem::new("all", "All platforms").description("No platform filter"));
    for p in PLATFORMS {
        let desc = match p {
            "androidJvm" => "Libraries for Android",
            "common" => "Common code (klibs.io has no common-only filter)",
            "js" => "Libraries for Kotlin/JS",
            "jvm" => "Libraries for the JVM",
            "native" => "Libraries for Kotlin/Native targets",
            "wasm" => "Libraries for Kotlin/Wasm",
            other => other,
        };
        items.push(PickItem::new(p, platform_display(p)).description(desc));
    }
    items
}

/// Notify the user about a failed klibs.io flow, with an action button for
/// the permission settings or the klibs.io website. Never blocks the editor.
pub fn notify_failure(err: &KlibsError) {
    if matches!(err, KlibsError::Cancelled) {
        return;
    }
    let title = "Kotlin Toolchain";
    if matches!(err, KlibsError::Denied) {
        let body = "klibs.io search is disabled because the optional permission \
                    `net:api.klibs.io` is not granted. Grant it in Settings → Plugins → \
                    Kotlin Toolchain (permissions), then try again.";
        let action =
            NotificationAction::new("Open permissions", COMMAND_ID).argument(OPEN_PERMISSIONS_ARG);
        if host::notify_with_actions(NotificationLevel::Warning, title, body, &[action]).is_err() {
            host::notify(NotificationLevel::Warning, title, body);
        }
        return;
    }
    let body = format!("{err}. You can also search klibs.io in your browser at {KLIBS_HOME_URL}.");
    let action = NotificationAction::new("Open klibs.io", COMMAND_ID).argument(OPEN_SITE_ARG);
    if host::notify_with_actions(NotificationLevel::Warning, title, &body, &[action]).is_err() {
        host::notify(NotificationLevel::Warning, title, &body);
    }
}

// -------------------------------------------------------- API operations ---

/// `POST /search/projects` for one 1-based query page.
pub fn search_projects(
    client: &dyn HttpClient,
    query: &str,
    filters: &TargetGroupFilters,
    page: u32,
) -> KResult<Vec<ProjectSearchResult>> {
    let page = page.max(1);
    let body = search_request_body(query, filters).to_string();
    let path = format!("/search/projects?page={page}&limit={SEARCH_LIMIT}");
    let bytes = api_call(client, "POST", &path, Some(&body))?;
    parse_body(bytes, parse_project_search)
}

/// `GET /project/{owner}/{name}/packages`.
pub fn project_packages(
    client: &dyn HttpClient,
    owner: &str,
    name: &str,
) -> KResult<Vec<PackageOverview>> {
    let path = format!(
        "/project/{}/{}/packages",
        encode_segment(owner),
        encode_segment(name)
    );
    let bytes = api_call(client, "GET", &path, None)?;
    parse_body(bytes, parse_package_overviews)
}

/// `GET /package/{group}/{artifact}/versions`.
pub fn package_versions(
    client: &dyn HttpClient,
    group: &str,
    artifact: &str,
) -> KResult<Vec<PackageOverview>> {
    let path = format!(
        "/package/{}/{}/versions",
        encode_segment(group),
        encode_segment(artifact)
    );
    let bytes = api_call(client, "GET", &path, None)?;
    parse_body(bytes, parse_package_overviews)
}

// ------------------------------------------------------ interactive chain ---

/// What the user picked from klibs.io.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    pub project: ProjectSearchResult,
    pub package: PackageOverview,
    pub version: String,
}

/// Outcome of the shared selection chain.
pub enum LibraryChoice {
    Selected(Box<Selection>),
    Cancelled,
}

fn find_package<'a>(packages: &'a [PackageOverview], key: &str) -> Option<&'a PackageOverview> {
    let idx: usize = key.strip_prefix("pkg:")?.parse().ok()?;
    packages.get(idx)
}

/// Stable picker key for a project (reused across queries and pages so the
/// host can merge pages and return the chosen key).
fn project_key(p: &ProjectSearchResult) -> String {
    format!("p:{}/{}", p.owner_login, p.name)
}

fn project_pick_item(p: &ProjectSearchResult) -> PickItem {
    let label = format!("{} ({})", p.name, p.owner_login);
    let desc = project_summary(p);
    let item = PickItem::new(&project_key(p), &label);
    if desc.is_empty() {
        item
    } else {
        item.description(&desc)
    }
}

fn encode_search_cursor(page: u32) -> String {
    format!("{SEARCH_CURSOR_PREFIX}{page}")
}

fn decode_search_cursor(cursor: Option<&str>) -> u32 {
    cursor
        .and_then(|c| c.strip_prefix(SEARCH_CURSOR_PREFIX))
        .and_then(|n| n.parse::<u32>().ok())
        .filter(|page| *page >= 2)
        .unwrap_or(1)
}

/// One searchable-picker lookup: short queries skip the API, a page has at
/// most [`SEARCH_LIMIT`] items, and its `next` cursor requests the next page.
fn project_search_page(
    client: &dyn HttpClient,
    filters: &TargetGroupFilters,
    query: &str,
    cursor: Option<&str>,
    projects: &mut BTreeMap<String, ProjectSearchResult>,
) -> KResult<PickPage> {
    let query = query.trim();
    if query.chars().count() < SEARCH_MIN_QUERY_CHARS {
        return Ok(PickPage {
            items: Vec::new(),
            next: None,
        });
    }
    let page = decode_search_cursor(cursor);
    let results = search_projects(client, query, filters, page)?;
    let has_more = results.len() >= SEARCH_LIMIT as usize;
    let items = results
        .iter()
        .map(|p| {
            projects.insert(project_key(p), p.clone());
            project_pick_item(p)
        })
        .collect();
    Ok(PickPage {
        items,
        next: has_more.then(|| encode_search_cursor(page.saturating_add(1))),
    })
}

/// User-facing retryable message for a failed search picker lookup. The
/// picker shows it instead of closing so the user can edit the query and
/// search again.
fn search_retry_message(err: &KlibsError) -> String {
    match err {
        KlibsError::Denied => "klibs.io search needs the optional permission \
            `net:api.klibs.io`. Grant it in Settings → Plugins → Kotlin Toolchain \
            (permissions), then search again."
            .to_string(),
        other => format!(
            "klibs.io search failed: {}. Check the text or try again.",
            clean_text(&other.to_string()).trim_end_matches('.')
        ),
    }
}

/// Shared interactive chain used by both entry points:
/// searchable picker (typing searches klibs.io live, "Load more" pages
/// through results) → select project → fetch packages (auto-select a single
/// package, else pick) → fetch versions (latest stable first) → pick version.
pub fn choose_library(
    client: &dyn HttpClient,
    filters: &TargetGroupFilters,
    task: Option<&host::Task>,
) -> KResult<LibraryChoice> {
    if task_cancelled(task) {
        return Ok(LibraryChoice::Cancelled);
    }
    let mut status = KlibsStatus::new();
    phase(
        task,
        &mut status,
        "Searching klibs.io…",
        "klibs.io: searching…",
    );
    let mut projects: BTreeMap<String, ProjectSearchResult> = BTreeMap::new();
    let mut cancelled = false;
    let picked = host::pick_search(SEARCH_TITLE, &[], false, |text, cursor| {
        if task_cancelled(task) {
            cancelled = true;
            return Ok(PickPage {
                items: Vec::new(),
                next: None,
            });
        }
        match project_search_page(client, filters, text, cursor, &mut projects) {
            Ok(page) => Ok(page),
            Err(KlibsError::Cancelled) => {
                cancelled = true;
                Ok(PickPage {
                    items: Vec::new(),
                    next: None,
                })
            }
            Err(err) => Err(Error::Failed(search_retry_message(&err))),
        }
    })?;
    if cancelled || task_cancelled(task) {
        return Ok(LibraryChoice::Cancelled);
    }
    let Some(keys) = picked else {
        return Ok(LibraryChoice::Cancelled);
    };
    let Some(project_key) = keys.into_iter().next() else {
        return Ok(LibraryChoice::Cancelled);
    };
    let Some(project) = projects.get(&project_key).cloned() else {
        return Err(KlibsError::Invalid("unknown library selection".into()));
    };

    if task_cancelled(task) {
        return Ok(LibraryChoice::Cancelled);
    }
    phase(
        task,
        &mut status,
        &format!(
            "Fetching packages of {}/{}…",
            project.owner_login, project.name
        ),
        "klibs.io: fetching packages…",
    );
    let packages = dedupe_packages(project_packages(
        client,
        &project.owner_login,
        &project.name,
    )?);
    if packages.is_empty() {
        return Err(KlibsError::Empty(format!(
            "No packages found for {} on klibs.io",
            project.name
        )));
    }
    let package = if packages.len() == 1 {
        packages[0].clone()
    } else {
        let items: Vec<PickItem> = packages
            .iter()
            .enumerate()
            .map(|(i, pkg)| {
                let label = format!("{}:{}", pkg.group_id, pkg.artifact_id);
                let desc = package_summary(pkg);
                let item = PickItem::new(&format!("pkg:{i}"), &label);
                if desc.is_empty() {
                    item
                } else {
                    item.description(&desc)
                }
            })
            .collect();
        let Some(package_key) = host::pick(
            &format!("klibs.io: select a package for {}", project.name),
            &items,
        )?
        else {
            return Ok(LibraryChoice::Cancelled);
        };
        let Some(package) = find_package(&packages, &package_key).cloned() else {
            return Err(KlibsError::Invalid("unknown package selection".into()));
        };
        package
    };

    if task_cancelled(task) {
        return Ok(LibraryChoice::Cancelled);
    }
    phase(
        task,
        &mut status,
        &format!(
            "Fetching versions of {}:{}…",
            package.group_id, package.artifact_id
        ),
        "klibs.io: fetching versions…",
    );
    let version_overviews = package_versions(client, &package.group_id, &package.artifact_id)?;
    let versions = distinct_versions(&version_overviews);
    if versions.is_empty() {
        return Err(KlibsError::Empty(format!(
            "No versions found for {}:{} on klibs.io",
            package.group_id, package.artifact_id
        )));
    }
    let preferred = package
        .version
        .as_deref()
        .or(project.latest_release_version.as_deref());
    let default_version = latest_stable_version(&versions, preferred);
    let version = if versions.len() == 1 {
        versions[0].clone()
    } else {
        let mut items: Vec<PickItem> = Vec::new();
        for v in &versions {
            let is_default = default_version.as_deref() == Some(v.as_str());
            let label = if is_default {
                format!("{v} (latest stable)")
            } else {
                v.clone()
            };
            let item = PickItem::new(v, &label);
            let item = if is_default {
                item.description("pre-selected stable release")
            } else {
                item
            };
            if is_default {
                items.insert(0, item);
            } else {
                items.push(item);
            }
        }
        let Some(version) = host::pick(
            &format!(
                "klibs.io: select a version for {}:{}",
                package.group_id, package.artifact_id
            ),
            &items,
        )?
        else {
            return Ok(LibraryChoice::Cancelled);
        };
        version
    };
    Ok(LibraryChoice::Selected(Box::new(Selection {
        project,
        package,
        version,
    })))
}

// ------------------------------------------------------ code action path ---

fn is_ui_gate_message(message: &str) -> bool {
    message.contains("can only ask the user from a command or event")
        || message.contains("requires an invoking window")
}

/// Fallback launcher for hosts where the picker cannot open from the timer
/// event: show a project notification whose button runs the `kt-klibs-search`
/// command with the same write target in the window's command context.
fn notify_launch_fallback(path: &str, arg: &str) {
    let action = NotificationAction::new("Search klibs.io", COMMAND_ID).argument(arg);
    let title = "Kotlin Toolchain";
    let body = "Start the klibs.io library search for this file.";
    if let Some(project) = host::project_of(path)
        && project
            .notify(
                NotificationLevel::Info,
                title,
                body,
                std::slice::from_ref(&action),
            )
            .is_ok()
    {
        return;
    }
    if host::notify_with_actions(NotificationLevel::Info, title, body, &[action]).is_err() {
        host::notify(NotificationLevel::Info, title, body);
    }
}

/// Write target stashed in host storage between code-action resolution and the
/// `klibs-insert` timer event.
#[derive(serde::Serialize, serde::Deserialize)]
struct PendingInsert {
    path: String,
    line: Option<u32>,
}

fn stash_pending_insert(target: &InsertTarget) -> Result<(), Error> {
    let pending = PendingInsert {
        path: target.path.clone(),
        line: target.line,
    };
    let json = serde_json::to_string(&pending)
        .map_err(|e| Error::Invalid(format!("could not encode the klibs target: {e}")))?;
    host::storage::set(PENDING_INSERT_KEY, &json)?;
    host::schedule(INSERT_TIMER_ID, INSERT_DELAY_MS)
}

/// Reads and clears the stashed code-action target.
fn take_pending_insert() -> Option<InsertTarget> {
    let raw = host::storage::get(PENDING_INSERT_KEY).ok().flatten()?;
    let _ = host::storage::delete(PENDING_INSERT_KEY);
    let pending: PendingInsert = serde_json::from_str(&raw).ok()?;
    if pending.path.is_empty() {
        return None;
    }
    Some(InsertTarget {
        path: pending.path.replace('\\', "/"),
        line: pending.line,
    })
}

/// Resolve the lazy "Add library from klibs.io…" code action as a launcher:
/// stash the write target in host storage and arm a 250 ms `klibs-insert`
/// timer, then return no edits. The timer fires in the plugin's event context,
/// which is interactive, so `ui.pick-search` is allowed there (unlike
/// code-action resolution, and a forwarded command needs a window invocation
/// that resolution cannot make). The host may deliver the timer event without
/// a project binding, so the handler resolves the project from the stashed
/// target path via `host::project_of`.
pub fn resolve_klibs_action(doc: &Document, action: CodeAction) -> Result<CodeAction, Error> {
    let data = action.data.as_deref().unwrap_or("");
    let is_module = data.starts_with(DATA_MODULE_PREFIX);
    let is_toml = data.starts_with(DATA_TOML_PREFIX);
    if !is_module && !is_toml {
        return Ok(action);
    }
    let module_line = data
        .strip_prefix(DATA_MODULE_PREFIX)
        .and_then(|s| s.parse::<u32>().ok());
    let target = InsertTarget {
        path: doc.path.replace('\\', "/"),
        line: if is_module { module_line } else { None },
    };
    let arg = encode_insert_arg(&target.path, target.line);
    if let Err(e) = stash_pending_insert(&target) {
        let _ = host::storage::delete(PENDING_INSERT_KEY);
        eprintln!("[kc-klibs] scheduling the insert timer failed: {e}");
        notify_launch_fallback(&target.path, &arg);
    }
    Ok(no_edit_action(&action))
}

// --------------------------------------------------------- command path ----

enum Target {
    ModuleYaml {
        path: String,
        text: String,
        cursor_line: Option<u32>,
    },
    LibsToml {
        path: String,
        text: String,
    },
}

fn product_label(product: &Option<crate::model::ProductKind>) -> &'static str {
    match product {
        Some(crate::model::ProductKind::JvmApp) => "jvm/app",
        Some(crate::model::ProductKind::JvmLib) => "jvm/lib",
        Some(crate::model::ProductKind::Kmp) => "kmp/lib",
        _ => "",
    }
}

fn resolve_command_target(
    project: &host::Project,
    ctx: &Invocation,
    insert: Option<InsertTarget>,
) -> Result<Option<Target>, Error> {
    let read = |p: &str| project.read_file(p).ok();
    if let Some(insert) = insert {
        let path = insert.path;
        let file_name = path.rsplit('/').next().unwrap_or("");
        let Some(text) = read(&path) else {
            host::notify(
                NotificationLevel::Warning,
                "Kotlin Toolchain",
                &format!("Cannot read {path}"),
            );
            return Ok(None);
        };
        if file_name.eq_ignore_ascii_case("libs.versions.toml") {
            return Ok(Some(Target::LibsToml { path, text }));
        }
        if file_name.eq_ignore_ascii_case("module.yaml") {
            return Ok(Some(Target::ModuleYaml {
                path,
                text,
                cursor_line: insert.line,
            }));
        }
        host::notify(
            NotificationLevel::Warning,
            "Kotlin Toolchain",
            &format!(
                "kt-klibs-search cannot edit {path}: expected module.yaml or libs.versions.toml"
            ),
        );
        return Ok(None);
    }
    let root = project.root()?.replace('\\', "/");
    let root = root.trim_end_matches('/').to_string();
    let focused = ctx
        .editor()
        .map(|e| e.path().replace('\\', "/"))
        .unwrap_or_default();
    let file_name = focused.rsplit('/').next().unwrap_or("");
    if file_name.eq_ignore_ascii_case("libs.versions.toml") {
        if let Some(text) = read(&focused) {
            return Ok(Some(Target::LibsToml {
                path: focused,
                text,
            }));
        }
        host::notify(
            NotificationLevel::Warning,
            "Kotlin Toolchain",
            &format!("Cannot read {focused}"),
        );
        return Ok(None);
    }
    if file_name.eq_ignore_ascii_case("module.yaml")
        && let Some(text) = read(&focused)
    {
        return Ok(Some(Target::ModuleYaml {
            path: focused,
            text,
            cursor_line: None,
        }));
    }
    // No focused module.yaml / libs.versions.toml: pick a module from the
    // project model (project.yaml modules, or the root module.yaml).
    let model = crate::model::read_project(&root, &read);
    if model.modules.is_empty() {
        host::notify(
            NotificationLevel::Info,
            "Kotlin Toolchain",
            "No Kotlin Toolchain modules found in this project (no module.yaml).",
        );
        return Ok(None);
    }
    let mut items = Vec::new();
    for m in &model.modules {
        let yaml_path = if m.path.is_empty() {
            format!("{root}/module.yaml")
        } else {
            format!("{root}/{}/module.yaml", m.path)
        };
        let label = if m.path.is_empty() {
            "module.yaml (project root)".to_string()
        } else {
            format!("module.yaml ({})", m.path)
        };
        let mut parts: Vec<String> = Vec::new();
        let product = product_label(&m.product);
        if !product.is_empty() {
            parts.push(product.to_string());
        }
        if let Some(platforms) = &m.platforms
            && !platforms.is_empty()
        {
            parts.push(platforms.join(", "));
        }
        let item = PickItem::new(&yaml_path, &label);
        items.push(if parts.is_empty() {
            item
        } else {
            item.description(&parts.join(" · "))
        });
    }
    let Some(chosen) = host::pick("klibs.io: select a module", &items)? else {
        return Ok(None);
    };
    let Some(text) = read(&chosen) else {
        host::notify(
            NotificationLevel::Warning,
            "Kotlin Toolchain",
            &format!("Cannot read {chosen}"),
        );
        return Ok(None);
    };
    Ok(Some(Target::ModuleYaml {
        path: chosen,
        text,
        cursor_line: None,
    }))
}

/// `kt-klibs-search` command: optional platform filter → shared klibs.io chain
/// (integrated search picker → package → version) → write the focused
/// `module.yaml` / `libs.versions.toml` (or a module picked from the project
/// model). An `insert:<path>[:line]` argument names the write target directly
/// (the editor menu passes it; the fallback notification button after a
/// rejected timer-context picker also carries it).
pub fn klibs_search_command(ctx: &Invocation, arg: Option<&str>) -> Result<Option<String>, Error> {
    let trimmed = arg.map(str::trim);
    match trimmed {
        Some(OPEN_SITE_ARG) => {
            host::open_url(KLIBS_HOME_URL)?;
            return Ok(Some("opened klibs.io".into()));
        }
        Some(OPEN_PERMISSIONS_ARG) => {
            host::open_permissions()?;
            return Ok(Some("opened plugin permissions".into()));
        }
        _ => {}
    }
    let insert = if let Some(arg) = trimmed.filter(|a| a.starts_with(INSERT_ARG_PREFIX)) {
        let Some(target) = parse_insert_arg(arg) else {
            return Err(format!("invalid {COMMAND_ID} argument").into());
        };
        Some(target)
    } else {
        None
    };
    let project = ctx
        .project()
        .ok_or("kt-klibs-search needs an open project window")?;
    let Some(target) = resolve_command_target(&project, ctx, insert)? else {
        return Ok(None);
    };
    let module_platforms = match &target {
        Target::ModuleYaml { text, .. } => crate::module_platforms_of(text),
        Target::LibsToml { .. } => Vec::new(),
    };
    let items = platform_filter_items(&module_platforms);
    let Some(filter_key) = host::pick("klibs.io: filter by platform", &items)? else {
        return Ok(None);
    };
    let filters = match filter_key.as_str() {
        "all" => Vec::new(),
        "auto" => platform_filter_entries(&module_platforms),
        other => platform_filter_entries(&[other.to_string()]),
    };
    let task = host::begin_task("Kotlin Toolchain: searching klibs.io", true);
    if task.is_cancelled() {
        return Ok(None);
    }
    match search_and_write(
        &project,
        &target,
        &filters,
        &task,
        |client, filters, task| choose_library(client, filters, Some(task)),
    ) {
        Ok(result) => Ok(result),
        Err(FlowFailure::Gate(message)) => {
            notify_failure(&KlibsError::Invalid(message));
            Ok(None)
        }
        Err(FlowFailure::Klibs(e)) => {
            notify_failure(&e);
            Ok(None)
        }
    }
}

/// Failure while running the search flow for one resolved target.
enum FlowFailure {
    /// The host refused an interactive prompt (picker gate).
    Gate(String),
    Klibs(KlibsError),
}

/// Runs the shared klibs.io selection chain and writes the chosen dependency to
/// `target`. The chooser is injected so the timer handler's gate-rejection
/// fallback is testable with the mock host.
fn search_and_write(
    project: &host::Project,
    target: &Target,
    filters: &TargetGroupFilters,
    task: &host::Task,
    choose: impl FnOnce(&dyn HttpClient, &TargetGroupFilters, &host::Task) -> KResult<LibraryChoice>,
) -> Result<Option<String>, FlowFailure> {
    let client = NetClient {
        timeout_ms: REQUEST_TIMEOUT_MS,
    };
    let selection = match choose(&client, filters, task) {
        Ok(LibraryChoice::Selected(s)) => *s,
        Ok(LibraryChoice::Cancelled) => return Ok(None),
        Err(KlibsError::Invalid(message)) if is_ui_gate_message(&message) => {
            return Err(FlowFailure::Gate(message));
        }
        Err(e) => return Err(FlowFailure::Klibs(e)),
    };
    let Some(coord) = maven_coordinate(
        &selection.package.group_id,
        &selection.package.artifact_id,
        &selection.version,
    ) else {
        return Err(FlowFailure::Klibs(KlibsError::Invalid(
            "klibs.io returned an invalid Maven coordinate".into(),
        )));
    };
    report(Some(task), "Updating dependency file…");
    let outcome = match target {
        Target::ModuleYaml {
            path,
            text,
            cursor_line,
        } => {
            let new_text = insert_module_dependency(text, &coord, *cursor_line);
            write_and_notify(
                project,
                path,
                &new_text,
                &format!("Added {coord} to {path}"),
            )
        }
        Target::LibsToml { path, text } => {
            let existing = catalog_existing_names(text);
            let name = catalog_entry_name(&selection.package.artifact_id, &existing);
            let new_text = insert_toml_library(
                text,
                &name,
                &selection.package.group_id,
                &selection.package.artifact_id,
                &selection.version,
            );
            let reference = catalog_reference(&name);
            let message = format!(
                "Added {coord} to {path} as '{name}'; reference it as {reference} in module.yaml"
            );
            write_and_notify(project, path, &new_text, &message)
        }
    };
    match outcome {
        Ok(result) => Ok(result),
        Err(e) => Err(FlowFailure::Klibs(KlibsError::Invalid(e.to_string()))),
    }
}

fn run_pending_insert(
    ctx: &Invocation,
    choose: impl FnOnce(&dyn HttpClient, &TargetGroupFilters, &host::Task) -> KResult<LibraryChoice>,
) -> Option<String> {
    let Some(insert) = take_pending_insert() else {
        eprintln!("[kc-klibs] insert timer fired without a pending target");
        return None;
    };
    let arg = encode_insert_arg(&insert.path, insert.line);
    let path = insert.path.clone();
    eprintln!("[kc-klibs] insert timer fired for {path}");
    // Real hosts deliver timer events without a project binding: fall back to
    // looking the project up from the stashed absolute target path (read/write
    // still go through project.read / project.write, already required).
    let event_project = ctx.project();
    let project = match event_project {
        Some(project) => {
            eprintln!("[kc-klibs] insert timer: using the event project");
            project
        }
        None => {
            eprintln!("[kc-klibs] insert timer: event carries no project");
            match host::project_of(&path) {
                Some(project) => {
                    eprintln!("[kc-klibs] insert timer: project_of({path}) found a project");
                    project
                }
                None => {
                    eprintln!(
                        "[kc-klibs] insert timer: project_of({path}) found no open project; \
                         falling back to the notification button"
                    );
                    notify_launch_fallback(&path, &arg);
                    return None;
                }
            }
        }
    };
    let target = match resolve_command_target(&project, ctx, Some(insert)) {
        Ok(Some(target)) => target,
        Ok(None) => {
            eprintln!("[kc-klibs] insert timer: could not resolve the target for {path}");
            return None;
        }
        Err(e) => {
            eprintln!("[kc-klibs] insert timer failed to resolve the target for {path}: {e}");
            notify_failure(&KlibsError::Invalid(format!(
                "could not start klibs.io search: {e}"
            )));
            return None;
        }
    };
    let module_platforms = match &target {
        Target::ModuleYaml { text, .. } => crate::module_platforms_of(text),
        Target::LibsToml { .. } => Vec::new(),
    };
    let filters = platform_filter_entries(&module_platforms);
    let task = host::begin_task("Kotlin Toolchain: searching klibs.io", true);
    if task.is_cancelled() {
        eprintln!("[kc-klibs] insert timer: task cancelled before searching {path}");
        return None;
    }
    match search_and_write(&project, &target, &filters, &task, choose) {
        Ok(Some(result)) => {
            eprintln!("[kc-klibs] insert timer wrote {path}");
            Some(result)
        }
        Ok(None) => {
            eprintln!("[kc-klibs] insert timer finished without writing {path}");
            None
        }
        Err(FlowFailure::Gate(_)) => {
            // The host refused the picker in the timer event context: fall back
            // to a notification whose button runs the command with the same
            // write target in the window's command context.
            eprintln!(
                "[kc-klibs] insert timer: picker rejected in the timer context; \
                 falling back to the notification button"
            );
            notify_launch_fallback(&path, &arg);
            None
        }
        Err(FlowFailure::Klibs(e)) => {
            eprintln!(
                "[kc-klibs] insert timer failed for {path} ({})",
                error_category(&e)
            );
            notify_failure(&e);
            None
        }
    }
}

/// `klibs-insert` timer handler: opens the search picker directly from the
/// event context armed by [`resolve_klibs_action`]. The event may carry no
/// project binding; [`run_pending_insert`] then resolves the project from the
/// stashed target path.
pub fn handle_insert_timer(ctx: &Invocation) {
    let _ = run_pending_insert(ctx, |client, filters, task| {
        choose_library(client, filters, Some(task))
    });
}

fn write_and_notify(
    project: &host::Project,
    path: &str,
    text: &str,
    message: &str,
) -> Result<Option<String>, Error> {
    match project.write_file(path, text) {
        Ok(()) => {
            host::notify(NotificationLevel::Info, "Kotlin Toolchain", message);
            Ok(Some(message.to_string()))
        }
        Err(e) => {
            notify_failure(&KlibsError::Invalid(format!("could not write {path}: {e}")));
            Ok(None)
        }
    }
}

// ----------------------------------------------------------------- tests ---

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;
    use openidea_plugin::{Event, Plugin};

    const PROJECT_SEARCH_JSON: &str = r#"[
      {
        "id": 1238,
        "name": "ktor",
        "description": "Create asynchronous client and server applications.",
        "scmLink": "https://github.com/ktorio/ktor",
        "scmStars": 14623,
        "ownerType": "organization",
        "ownerLogin": "ktorio",
        "licenseName": "Apache License 2.0",
        "latestReleaseVersion": "3.2.5",
        "latestReleasePublishedAtMillis": 1797523575000,
        "targetGroups": {
          "AndroidJvm": ["1.8"],
          "JavaScript": [],
          "JVM": ["11", "17"],
          "IOS": ["ios_arm64"],
          "Wasm": []
        },
        "tags": ["web", "network"],
        "markers": ["FEATURED"],
        "dependentCount": 959,
        "ossHealthScore": null
      },
      {
        "id": 2,
        "name": "tiny-lib",
        "description": null,
        "scmLink": "",
        "scmStars": 0,
        "ownerType": "author",
        "ownerLogin": "someone",
        "licenseName": "MIT",
        "latestReleaseVersion": "",
        "targetGroups": {},
        "tags": []
      },
      {"id": 3, "name": "", "ownerLogin": "bad"}
    ]"#;

    const PACKAGES_JSON: &str = r#"[
      {
        "id": 709366,
        "groupId": "io.ktor",
        "artifactId": "ktor-client-core",
        "version": "3.2.5",
        "releasedAtMillis": 1797523564000,
        "description": "Asynchronous HTTP client core",
        "targets": [{"platform": "jvm", "target": "1.8"}],
        "targetGroups": {"JVM": ["1.8"], "Wasm": [], "JavaScript": []}
      },
      {
        "id": 709367,
        "groupId": "io.ktor",
        "artifactId": "ktor-server-core",
        "version": "3.2.5",
        "releasedAtMillis": 1797523564000,
        "description": null,
        "targetGroups": {"JVM": ["1.8"]}
      }
    ]"#;

    const VERSIONS_JSON: &str = r#"[
      {"id": 1, "groupId": "io.ktor", "artifactId": "ktor-client-core", "version": "3.2.5", "targetGroups": {"JVM": ["1.8"]}},
      {"id": 2, "groupId": "io.ktor", "artifactId": "ktor-client-core", "version": "3.3.5-rc1", "targetGroups": {"JVM": ["1.8"]}},
      {"id": 3, "groupId": "io.ktor", "artifactId": "ktor-client-core", "version": "3.3.5", "targetGroups": {"JVM": ["1.8"]}},
      {"id": 4, "groupId": "io.ktor", "artifactId": "ktor-client-core", "version": "3.2.5", "targetGroups": {"JVM": ["1.8"]}}
    ]"#;

    const PAGE2_SEARCH_JSON: &str = r#"[
      {
        "id": 77,
        "name": "later-lib",
        "description": "Found on the second page",
        "scmLink": "https://github.com/later/later-lib",
        "scmStars": 5,
        "ownerType": "author",
        "ownerLogin": "later",
        "licenseName": "MIT",
        "latestReleaseVersion": "1.0.0",
        "targetGroups": {"JVM": []},
        "tags": []
      }
    ]"#;

    const SINGLE_PACKAGE_JSON: &str = r#"[
      {"id": 1, "groupId": "dev.later", "artifactId": "later-lib", "version": "1.0.0", "targetGroups": {}}
    ]"#;

    const SINGLE_VERSION_JSON: &str = r#"[
      {"id": 1, "groupId": "dev.later", "artifactId": "later-lib", "version": "1.0.0", "targetGroups": {}}
    ]"#;

    fn ok_json(body: &str) -> Result<openidea_plugin::HttpResponse, Error> {
        Ok(openidea_plugin::HttpResponse {
            status: 200,
            headers: Vec::new(),
            body: body.as_bytes().to_vec(),
        })
    }

    fn search_json(count: usize) -> String {
        let items: Vec<serde_json::Value> = (0..count)
            .map(|i| {
                serde_json::json!({
                    "id": i,
                    "name": format!("lib{i}"),
                    "ownerLogin": format!("owner{i}"),
                })
            })
            .collect();
        serde_json::to_string(&items).expect("serializes")
    }

    #[test]
    fn parses_project_search_fixture_and_maps_platforms() {
        let projects = parse_project_search(PROJECT_SEARCH_JSON).expect("parses");
        assert_eq!(projects.len(), 2, "entries without name/owner are dropped");
        let ktor = &projects[0];
        assert_eq!(ktor.name, "ktor");
        assert_eq!(ktor.owner_login, "ktorio");
        assert_eq!(ktor.scm_stars, 14623);
        assert_eq!(ktor.latest_release_version.as_deref(), Some("3.2.5"));
        assert_eq!(ktor.license_name.as_deref(), Some("Apache License 2.0"));
        assert_eq!(
            platforms_from_target_groups(&ktor.target_groups),
            vec!["androidJvm", "js", "jvm", "native", "wasm"]
        );
        assert_eq!(projects[1].description, None);
        assert!(platforms_from_target_groups(&projects[1].target_groups).is_empty());
        assert!(parse_project_search("not json").is_err());
    }

    #[test]
    fn parses_package_and_version_fixtures() {
        let packages = parse_package_overviews(PACKAGES_JSON).expect("parses");
        assert_eq!(packages.len(), 2);
        assert_eq!(packages[0].group_id, "io.ktor");
        assert_eq!(packages[0].artifact_id, "ktor-client-core");
        assert_eq!(packages[0].version.as_deref(), Some("3.2.5"));
        assert_eq!(
            platforms_from_target_groups(&packages[0].target_groups),
            vec!["js", "jvm", "wasm"]
        );
        let versions = parse_package_overviews(VERSIONS_JSON).expect("parses");
        assert_eq!(
            distinct_versions(&versions),
            vec!["3.2.5", "3.3.5-rc1", "3.3.5"],
            "order kept, duplicates removed"
        );
        assert!(parse_package_overviews("{").is_err());
    }

    #[test]
    fn search_body_matches_the_official_contract() {
        let filters = platform_filter_entries(&["android".into(), "jvm".into()]);
        let body = search_request_body("ktor", &filters);
        assert_eq!(body["query"], "ktor");
        assert_eq!(body["sortBy"], "relevance");
        assert_eq!(body["tags"], serde_json::json!([]));
        assert_eq!(body["markers"], serde_json::json!([]));
        assert_eq!(
            body["targetGroupFilters"],
            serde_json::json!([
                {"AndroidJvm": [], "AndroidNative": []},
                {"JVM": []}
            ])
        );
        // No filters → empty array (still present, the backend rejects null).
        let empty = search_request_body("x", &Vec::new());
        assert_eq!(empty["targetGroupFilters"], serde_json::json!([]));
    }

    #[test]
    fn platform_mapping_covers_module_platforms_and_klibs_enum() {
        assert!(platform_filter_entries(&["common".into()]).is_empty());
        assert!(platform_filter_entries(&["unknown-platform".into()]).is_empty());
        assert_eq!(
            platform_filter_entries(&["ios".into()]),
            vec![BTreeMap::from([("IOS".to_string(), Vec::new())])]
        );
        assert_eq!(
            platform_filter_entries(&["wasmJs".into()]),
            vec![BTreeMap::from([("Wasm".to_string(), Vec::new())])]
        );
        assert_eq!(
            platform_filter_entries(&["js".into()]),
            vec![BTreeMap::from([("JavaScript".to_string(), Vec::new())])]
        );
        // klibs enum `native` expands to every native target group.
        let native = platform_filter_entries(&["native".into()]);
        assert_eq!(native.len(), 1);
        assert_eq!(native[0].len(), 7);
        assert!(native[0].contains_key("IOS"));
        assert!(native[0].contains_key("AndroidNative"));
        // Apple targets roll up under the apple hierarchy.
        let apple = platform_filter_entries(&["macosArm64".into()]);
        assert_eq!(
            apple,
            vec![BTreeMap::from([("MacOS".to_string(), Vec::new())])]
        );
        // Duplicates are deduplicated.
        assert_eq!(
            platform_filter_entries(&["jvm".into(), "jvm".into()]).len(),
            1
        );
    }

    #[test]
    fn version_default_prefers_stable_versions() {
        let versions: Vec<String> = ["3.2.5", "3.3.5-rc1", "3.3.5"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(
            latest_stable_version(&versions, Some("3.2.5")).as_deref(),
            Some("3.2.5")
        );
        assert_eq!(
            latest_stable_version(&versions, Some("missing")).as_deref(),
            Some("3.2.5"),
            "falls back to the first stable entry in API order"
        );
        let pre_only: Vec<String> = ["1.0.0-beta1", "0.9.0-dev-2"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(
            latest_stable_version(&pre_only, None).as_deref(),
            Some("1.0.0-beta1"),
            "no stable entry: first version at all"
        );
        assert!(is_stable_version("1.2.3"));
        assert!(is_stable_version("1.2"));
        assert!(!is_stable_version("1.2.3-RC1"));
        assert!(!is_stable_version(""));
    }

    #[test]
    fn catalog_names_derive_from_artifact_and_dedupe() {
        assert_eq!(
            catalog_entry_name("ktor-client-core", &[]),
            "ktor-client-core"
        );
        assert_eq!(
            catalog_reference("ktor-client-core"),
            "$libs.ktor.client.core"
        );
        let existing = vec!["ktor-client-core".to_string()];
        assert_eq!(
            catalog_entry_name("ktor-client-core", &existing),
            "ktor-client-core-2"
        );
        let existing2 = vec![
            "ktor-client-core".to_string(),
            "ktor-client-core-2".to_string(),
        ];
        assert_eq!(
            catalog_entry_name("ktor-client-core", &existing2),
            "ktor-client-core-3"
        );
        assert_eq!(
            catalog_entry_name("Ktor/Client Core", &[]),
            "Ktor-Client-Core"
        );
        assert_eq!(catalog_entry_name("---", &[]), "library");
        assert_eq!(
            catalog_reference("my_lib.with-parts"),
            "$libs.my.lib.with.parts"
        );
    }

    #[test]
    fn maven_coordinate_validation_rejects_unsafe_parts() {
        assert_eq!(
            maven_coordinate("io.ktor", "ktor-client-core", "3.2.5").as_deref(),
            Some("io.ktor:ktor-client-core:3.2.5")
        );
        assert_eq!(
            maven_coordinate("io.ktor", "ktor-client-core", "1.0.0+build.2").as_deref(),
            Some("io.ktor:ktor-client-core:1.0.0+build.2")
        );
        assert!(maven_coordinate("io.ktor", "a\"b", "1.0").is_none());
        assert!(maven_coordinate("io.ktor", "a\nb", "1.0").is_none());
        assert!(maven_coordinate("", "a", "1.0").is_none());
        assert!(maven_coordinate("g", "a", "1.0/2").is_none());
    }

    #[test]
    fn module_insertion_targets_cursor_block_and_preserves_style() {
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.5\ntest-dependencies:\n  - org.jetbrains.kotlin:kotlin-test:2.0.0\n";
        // Cursor inside `dependencies` (line 2) → inserted at its tail.
        let out = insert_module_dependency(text, "com.example:lib:1.0.0", Some(2));
        assert_eq!(
            out,
            "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.5\n  - com.example:lib:1.0.0\ntest-dependencies:\n  - org.jetbrains.kotlin:kotlin-test:2.0.0\n"
        );
        // Cursor inside `test-dependencies` (line 4) → inserted there instead.
        let out = insert_module_dependency(text, "com.example:lib:1.0.0", Some(4));
        assert_eq!(
            out,
            "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.5\ntest-dependencies:\n  - org.jetbrains.kotlin:kotlin-test:2.0.0\n  - com.example:lib:1.0.0\n"
        );
        // Cursor outside any dependency list (line 0) → first dependency list.
        let out = insert_module_dependency(text, "com.example:lib:1.0.0", Some(0));
        assert!(out.contains(
            "  - io.ktor:ktor-client-core:3.2.5\n  - com.example:lib:1.0.0\ntest-dependencies"
        ));
        // Platform variant form: the block containing the cursor wins.
        let variant = "dependencies:\n  - a:b:1\ndependencies@android:\n  - c:d:2\n";
        let out = insert_module_dependency(variant, "e:f:3", Some(3));
        assert_eq!(
            out,
            "dependencies:\n  - a:b:1\ndependencies@android:\n  - c:d:2\n  - e:f:3\n"
        );
        // No dependency list → created at the end.
        assert_eq!(
            insert_module_dependency("product: jvm/app\n", "g:a:1", None),
            "product: jvm/app\ndependencies:\n  - g:a:1\n"
        );
        assert_eq!(
            insert_module_dependency("", "g:a:1", None),
            "dependencies:\n  - g:a:1\n"
        );
        // Empty block (`dependencies:` with siblings) → item under the key.
        assert_eq!(
            insert_module_dependency("dependencies:\nproduct: jvm/app\n", "g:a:1", None),
            "dependencies:\n  - g:a:1\nproduct: jvm/app\n"
        );
        // Inline empty list `dependencies: []` becomes a block list.
        assert_eq!(
            insert_module_dependency("dependencies: []\n", "g:a:1", None),
            "dependencies:\n  - g:a:1\n"
        );
    }

    #[test]
    fn module_insertion_preserves_crlf_and_indentation() {
        let text = "product: jvm/app\r\ndependencies:\r\n    - a:b:1\r\n";
        let out = insert_module_dependency(text, "c:d:2", Some(2));
        assert_eq!(
            out,
            "product: jvm/app\r\ndependencies:\r\n    - a:b:1\r\n    - c:d:2\r\n"
        );
        assert!(!out.replace("\r\n", "").contains('\n'), "no lone LF");
        // Unterminated last line gets its newline before the new item.
        let text = "dependencies:\n  - a:b:1";
        assert_eq!(
            insert_module_dependency(text, "c:d:2", None),
            "dependencies:\n  - a:b:1\n  - c:d:2"
        );
    }

    #[test]
    fn toml_edit_appends_inside_libraries_and_creates_section() {
        let text = "[versions]\nktor = \"3.2.5\"\n\n[libraries]\nktor-core = { module = \"io.ktor:ktor-client-core\", version.ref = \"ktor\" }\n\n[plugins]\nfoo = \"1\"\n";
        let out = insert_toml_library(
            text,
            "ktor-client-cio",
            "io.ktor",
            "ktor-client-cio",
            "3.2.5",
        );
        assert_eq!(
            out,
            "[versions]\nktor = \"3.2.5\"\n\n[libraries]\nktor-core = { module = \"io.ktor:ktor-client-core\", version.ref = \"ktor\" }\nktor-client-cio = { module = \"io.ktor:ktor-client-cio\", version = \"3.2.5\" }\n\n[plugins]\nfoo = \"1\"\n"
        );
        // Section to EOF, CRLF preserved.
        let crlf = "[libraries]\r\na = { module = \"x:y\", version = \"1\" }\r\n";
        let out = insert_toml_library(crlf, "b", "g", "b", "2.0.0");
        assert_eq!(
            out,
            "[libraries]\r\na = { module = \"x:y\", version = \"1\" }\r\nb = { module = \"g:b\", version = \"2.0.0\" }\r\n"
        );
        assert!(!out.replace("\r\n", "").contains('\n'));
        // Missing table: created at the end with a blank separator.
        let out = insert_toml_library("foo = \"1\"\n", "bar", "g", "bar", "1.0");
        assert_eq!(
            out,
            "foo = \"1\"\n\n[libraries]\nbar = { module = \"g:bar\", version = \"1.0\" }\n"
        );
        let out = insert_toml_library("", "bar", "g", "bar", "1.0");
        assert_eq!(
            out,
            "[libraries]\nbar = { module = \"g:bar\", version = \"1.0\" }\n"
        );
        // Unterminated last line.
        let out = insert_toml_library("[libraries]\na = \"x\"", "b", "g", "b", "1.0");
        assert_eq!(
            out,
            "[libraries]\na = \"x\"\nb = { module = \"g:b\", version = \"1.0\" }"
        );
    }

    #[test]
    fn toml_section_gate_checks_libraries_only() {
        let text =
            "[versions]\nktor = \"1\"\n\n[libraries]\nfoo = \"a:b:1\"\n\n[plugins]\nx = \"1\"\n";
        assert!(!toml_in_libraries_section(text, 1));
        assert!(toml_in_libraries_section(text, 3));
        assert!(toml_in_libraries_section(text, 4));
        assert!(!toml_in_libraries_section(text, 6));
        assert!(is_libs_versions_toml("/p/gradle/libs.versions.toml"));
        assert!(!is_libs_versions_toml("/p/module.yaml"));
    }

    #[test]
    fn code_actions_are_offered_only_in_dependency_and_library_contexts() {
        let module = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.5\n";
        let sel = |line: u32| Range {
            start: Position::new(line, 0),
            end: Position::new(line, 0),
        };
        let actions = code_actions_for_module("/p/module.yaml", module, sel(2));
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].title, ACTION_TITLE);
        assert_eq!(actions[0].data.as_deref(), Some("klibs:module:2"));
        assert!(actions[0].edits.is_empty(), "edits are computed on resolve");
        assert!(code_actions_for_module("/p/module.yaml", module, sel(0)).is_empty());

        let toml = "[versions]\nktor = \"1\"\n\n[libraries]\nfoo = \"a:b:1\"\n";
        let actions = code_actions_for_toml("/p/libs.versions.toml", toml, sel(4));
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].title, ACTION_TITLE);
        assert_eq!(actions[0].data.as_deref(), Some("klibs:toml:4"));
        assert!(code_actions_for_toml("/p/libs.versions.toml", toml, sel(1)).is_empty());
    }

    #[test]
    fn manifest_declares_command_toml_provider_menu_and_net_permission() {
        let manifest = include_str!("../plugin.toml");
        assert!(manifest.contains("id = \"kt-klibs-search\""));
        assert!(manifest.contains("title = \"Kotlin Toolchain: Add Library from klibs.io\""));
        assert!(manifest.contains("net:api.klibs.io"));
        assert!(manifest.contains("languages = [\"toml\"]"));
        assert_eq!(
            manifest.matches("command = \"kt-klibs-search\"").count(),
            2,
            "two editor context menu entries launch the command"
        );
        assert!(manifest.contains("when = \"resourceFilename == module.yaml\""));
        assert!(manifest.contains("when = \"resourceFilename == libs.versions.toml\""));
    }

    #[test]
    fn insert_arg_round_trips_and_rejects_invalid_input() {
        let arg = encode_insert_arg("C:\\proj\\module.yaml", Some(7));
        assert_eq!(arg, "insert:C:/proj/module.yaml:7");
        assert_eq!(
            parse_insert_arg(&arg),
            Some(InsertTarget {
                path: "C:/proj/module.yaml".into(),
                line: Some(7),
            })
        );
        let arg = encode_insert_arg("/proj/libs.versions.toml", None);
        assert_eq!(arg, "insert:/proj/libs.versions.toml");
        assert_eq!(
            parse_insert_arg(&arg),
            Some(InsertTarget {
                path: "/proj/libs.versions.toml".into(),
                line: None,
            })
        );
        assert_eq!(
            parse_insert_arg("insert:C:/proj/module.yaml:2"),
            Some(InsertTarget {
                path: "C:/proj/module.yaml".into(),
                line: Some(2),
            })
        );
        assert_eq!(
            parse_insert_arg("insert:C:\\proj\\module.yaml")
                .expect("drive path without line")
                .path,
            "C:/proj/module.yaml"
        );
        assert_eq!(
            parse_insert_arg("insert:/proj/module.yaml:0")
                .expect("line zero")
                .line,
            Some(0)
        );
        for bad in [
            "",
            "insert:",
            "insert::2",
            "insert:/proj/module.yaml:",
            "insert:/proj/module.yaml:x",
            "insert:/proj/module.yaml:-1",
            "insert:/proj/module.yaml:99999999999",
            "insert:/proj/a\nb",
            "open-site",
        ] {
            assert!(
                parse_insert_arg(bad).is_none(),
                "{bad:?} should be rejected"
            );
        }
    }

    #[test]
    fn resolve_actions_stash_the_write_target_and_arm_the_insert_timer() {
        let mock = MockHost::install().with_capabilities(&["storage"]);

        let module_text = "product: jvm/app\ndependencies:\n  - a:b:1\n";
        let module_doc = Document {
            path: "/proj/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: module_text.into(),
        };
        let module_action = code_actions_for_module(
            &module_doc.path,
            &module_doc.text,
            Range {
                start: Position::new(2, 0),
                end: Position::new(2, 0),
            },
        )
        .remove(0);
        let resolved = resolve_klibs_action(&module_doc, module_action).expect("resolves");
        assert!(resolved.edits.is_empty(), "resolution returns no edits");
        assert!(resolved.data.is_none());
        assert_eq!(mock.timers().get(INSERT_TIMER_ID), Some(&INSERT_DELAY_MS));
        let stored = mock
            .storage()
            .get(PENDING_INSERT_KEY)
            .cloned()
            .expect("pending target stashed");
        let pending: PendingInsert = serde_json::from_str(&stored).expect("valid pending JSON");
        assert_eq!(pending.path, "/proj/module.yaml");
        assert_eq!(pending.line, Some(2));

        let toml_text = "[libraries]\nfoo = { module = \"a:b\", version = \"1\" }\n";
        let toml_doc = Document {
            path: "/proj/libs.versions.toml".into(),
            language: "toml".into(),
            version: 1,
            text: toml_text.into(),
        };
        let toml_action = code_actions_for_toml(
            &toml_doc.path,
            &toml_doc.text,
            Range {
                start: Position::new(1, 0),
                end: Position::new(1, 0),
            },
        )
        .remove(0);
        let resolved = resolve_klibs_action(&toml_doc, toml_action).expect("resolves");
        assert!(resolved.edits.is_empty(), "resolution returns no edits");
        assert_eq!(mock.timers().get(INSERT_TIMER_ID), Some(&INSERT_DELAY_MS));
        let stored = mock
            .storage()
            .get(PENDING_INSERT_KEY)
            .cloned()
            .expect("pending target overwritten");
        let pending: PendingInsert = serde_json::from_str(&stored).expect("valid pending JSON");
        assert_eq!(pending.path, "/proj/libs.versions.toml");
        assert_eq!(pending.line, None);

        assert!(mock.requests().is_empty(), "no network request in resolve");
        assert!(mock.tasks().is_empty(), "no task in resolve");
        assert!(mock.notifications().is_empty());
    }

    #[test]
    fn resolve_schedule_failure_falls_back_to_a_project_launch_notification() {
        let mock = MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/proj"));
        let text = "product: jvm/app\ndependencies:\n  - a:b:1\n";
        let doc = Document {
            path: "/proj/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        };
        let action = code_actions_for_module(
            &doc.path,
            &doc.text,
            Range {
                start: Position::new(2, 0),
                end: Position::new(2, 0),
            },
        )
        .remove(0);
        let resolved = resolve_klibs_action(&doc, action).expect("resolves");
        assert!(resolved.edits.is_empty());
        let notes = mock.project_notifications();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].0, "/proj");
        assert_eq!(notes[0].1.actions[0].command, COMMAND_ID);
        assert_eq!(
            notes[0].1.actions[0].argument.as_deref(),
            Some("insert:/proj/module.yaml:2")
        );
        assert!(mock.notifications_with_actions().is_empty());
        assert!(mock.notifications().is_empty());
        assert!(mock.timers().is_empty());
    }

    #[test]
    fn closing_the_search_picker_cancels_quietly_and_leaves_no_status_item() {
        let mock = MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/proj"));
        let text = "product: jvm/app\ndependencies:\n  - a:b:1\n";
        mock.add_file("/proj/module.yaml", text);
        mock.answer_next_prompt(Some(&["auto"]));
        mock.answer_next_prompt(None);
        let arg = encode_insert_arg("/proj/module.yaml", Some(2));
        let result =
            klibs_search_command(&mock.invocation(), Some(&arg)).expect("cancellation is quiet");
        assert!(result.is_none());
        let tasks = mock.tasks();
        assert_eq!(tasks.len(), 1, "task starts before the picker opens");
        assert_eq!(
            tasks[0].reports,
            vec![(0, None, Some("Searching klibs.io…".to_string()))]
        );
        assert!(tasks[0].ended);
        assert!(mock.notifications().is_empty());
        assert!(mock.status_items().is_empty());
    }

    #[test]
    fn command_without_insert_arg_targets_the_focused_module_or_catalog() {
        let mock = MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/proj"));
        let module_text = "product: jvm/app\ndependencies:\n  - a:b:1\n";
        let toml_text = "[libraries]\nfoo = { module = \"a:b\", version = \"1\" }\n";
        mock.add_file("/proj/module.yaml", module_text);
        mock.add_file("/proj/libs.versions.toml", toml_text);
        let project = mock.invocation().project().expect("project");

        // Editor context menu: no argument, the focused editor is the target.
        mock.open_editor("/proj/module.yaml", "yaml", module_text, &[(2, 0, 2, 0)]);
        match resolve_command_target(&project, &mock.invocation(), None).expect("target") {
            Some(Target::ModuleYaml {
                path,
                text,
                cursor_line,
            }) => {
                assert_eq!(path, "/proj/module.yaml");
                assert_eq!(text, module_text);
                assert_eq!(
                    cursor_line, None,
                    "menu launches do not carry a cursor line"
                );
            }
            _ => panic!("expected the focused module.yaml target"),
        }

        mock.open_editor(
            "/proj/libs.versions.toml",
            "toml",
            toml_text,
            &[(1, 0, 1, 0)],
        );
        match resolve_command_target(&project, &mock.invocation(), None).expect("target") {
            Some(Target::LibsToml { path, text }) => {
                assert_eq!(path, "/proj/libs.versions.toml");
                assert_eq!(text, toml_text);
            }
            _ => panic!("expected the focused libs.versions.toml target"),
        }
    }

    struct CancellingClient<'a> {
        mock: &'a MockHost,
    }

    impl HttpClient for CancellingClient<'_> {
        fn request(&self, method: &str, url: &str, _body: Option<&str>) -> KResult<RawResponse> {
            assert_eq!(method, "POST");
            assert!(url.contains("/search/projects"));
            assert_eq!(
                self.mock
                    .status_items()
                    .get(STATUS_ITEM_ID)
                    .map(|item| item.text.as_str()),
                Some("klibs.io: searching…"),
                "status item is visible during the network phase"
            );
            self.mock.cancel_tasks();
            Ok(RawResponse {
                status: 200,
                body: PROJECT_SEARCH_JSON.as_bytes().to_vec(),
            })
        }
    }

    #[test]
    fn cancelled_task_stops_quietly_and_clears_status_item() {
        let mock = MockHost::install().with_capabilities(&["net:api.klibs.io"]);
        let task = host::begin_task("Kotlin Toolchain: searching klibs.io", true);
        let client = CancellingClient { mock: &mock };
        mock.queue_pick_query("ktor", None);
        mock.answer_next_prompt(Some(&["p:ktorio/ktor"]));
        let choice =
            choose_library(&client, &Vec::new(), Some(&task)).expect("cancellation is quiet");
        assert!(matches!(choice, LibraryChoice::Cancelled));
        assert!(
            mock.status_items().is_empty(),
            "status bar item is cleared after cancellation"
        );
        assert!(mock.notifications().is_empty());
        let tasks = mock.tasks();
        assert_eq!(tasks.len(), 1);
        assert_eq!(
            tasks[0].reports,
            vec![(0, None, Some("Searching klibs.io…".to_string()))],
            "no later phase runs after cancellation"
        );
    }

    #[test]
    fn command_reports_missing_permission_without_touching_the_document() {
        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "net:api.klibs.io",
        ]);
        mock.set_project_root(Some("/proj"));
        let text = "[libraries]\nfoo = { module = \"a:b\", version = \"1\" }\n";
        mock.add_file("/proj/libs.versions.toml", text);
        mock.queue_pick_query("ktor", None);
        mock.answer_next_prompt(Some(&["all"]));
        mock.answer_next_prompt(Some(&["p:ktorio/ktor"]));
        mock.on_fetch(|req: &openidea_plugin::HttpRequest| {
            if req.url.contains("/search/projects") {
                ok_json(PROJECT_SEARCH_JSON)
            } else {
                Err(Error::Denied("net:api.klibs.io".into()))
            }
        });
        let arg = encode_insert_arg("/proj/libs.versions.toml", None);
        let result = klibs_search_command(&mock.invocation(), Some(&arg))
            .expect("failure is reported through a notification");
        assert!(result.is_none());
        let note = mock
            .notifications_with_actions()
            .into_iter()
            .find(|n| n.notification.body.contains("net:api.klibs.io"))
            .expect("permission notification");
        assert!(note.notification.body.contains("Settings"));
        assert_eq!(note.actions[0].command, COMMAND_ID);
        assert_eq!(
            note.actions[0].argument.as_deref(),
            Some("open-permissions")
        );
        let project = mock.invocation().project().expect("project");
        assert_eq!(
            project.read_file("/proj/libs.versions.toml").expect("read"),
            text,
            "document is untouched"
        );
    }

    #[test]
    fn insert_timer_opens_the_picker_directly_and_writes_the_target_file() {
        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "storage",
            "net:api.klibs.io",
        ]);
        mock.set_project_root(Some("/proj"));
        let text = "product: jvm/app\ndependencies:\n  - a:b:1\n";
        mock.add_file("/proj/module.yaml", text);
        mock.on_fetch(|req: &openidea_plugin::HttpRequest| {
            assert!(req.timeout_ms == Some(REQUEST_TIMEOUT_MS));
            let body = if req.method == "POST" && req.url.contains("/search/projects") {
                PROJECT_SEARCH_JSON.as_bytes().to_vec()
            } else if req.url.ends_with("/project/ktorio/ktor/packages") {
                PACKAGES_JSON.as_bytes().to_vec()
            } else if req
                .url
                .ends_with("/package/io.ktor/ktor-client-core/versions")
            {
                VERSIONS_JSON.as_bytes().to_vec()
            } else {
                return Err(Error::Invalid(format!("unexpected request {}", req.url)));
            };
            Ok(openidea_plugin::HttpResponse {
                status: 200,
                headers: Vec::new(),
                body,
            })
        });
        mock.queue_pick_query("ktor", None);
        mock.answer_next_prompt(Some(&["p:ktorio/ktor"]));
        mock.answer_next_prompt(Some(&["pkg:0"]));
        mock.answer_next_prompt(Some(&["3.2.5"]));

        let doc = Document {
            path: "/proj/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        };
        let action = code_actions_for_module(
            &doc.path,
            &doc.text,
            Range {
                start: Position::new(2, 0),
                end: Position::new(2, 0),
            },
        )
        .remove(0);
        let resolved = resolve_klibs_action(&doc, action).expect("resolves");
        assert!(
            resolved.edits.is_empty(),
            "the timer flow performs the write"
        );
        assert_eq!(mock.timers().get(INSERT_TIMER_ID), Some(&INSERT_DELAY_MS));

        let ev = mock
            .fire_timer(INSERT_TIMER_ID)
            .expect("insert timer armed");
        let mut plugin = crate::Main::default();
        plugin.handle_events(std::slice::from_ref(&ev), &mock.invocation());

        assert!(
            !mock.storage().contains_key(PENDING_INSERT_KEY),
            "pending marker is cleared after the flow"
        );
        let project = mock.invocation().project().expect("project");
        assert_eq!(
            project.read_file("/proj/module.yaml").expect("read"),
            "product: jvm/app\ndependencies:\n  - a:b:1\n  - io.ktor:ktor-client-core:3.2.5\n"
        );
        assert!(mock.notifications().iter().any(|n| {
            n.body
                .contains("Added io.ktor:ktor-client-core:3.2.5 to /proj/module.yaml")
        }));
        let tasks = mock.tasks();
        assert_eq!(tasks.len(), 1, "timer flow has its own task");
        assert_eq!(
            tasks[0].reports,
            vec![
                (0, None, Some("Searching klibs.io…".to_string())),
                (
                    0,
                    None,
                    Some("Fetching packages of ktorio/ktor…".to_string())
                ),
                (
                    0,
                    None,
                    Some("Fetching versions of io.ktor:ktor-client-core…".to_string())
                ),
                (0, None, Some("Updating dependency file…".to_string())),
            ]
        );
        assert!(tasks[0].ended, "task ends with the timer handler");
        assert!(mock.status_items().is_empty());
        assert!(
            mock.requests()
                .iter()
                .any(|r| r.url == "https://api.klibs.io/search/projects?page=1&limit=20"),
            "first search page uses limit 20"
        );
    }

    #[test]
    fn insert_timer_without_an_event_project_resolves_the_project_from_the_target_path() {
        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "storage",
            "net:api.klibs.io",
        ]);
        // Real hosts deliver timer events without a project binding: the
        // event invocation has no project, but the stashed path belongs to an
        // open project that `host::project_of` finds.
        mock.set_project_root(None);
        mock.add_project("/proj");
        assert!(
            mock.invocation().project().is_none(),
            "event has no project"
        );
        assert!(
            mock.invocation().editor().is_none(),
            "event has no focused editor"
        );
        let text = "product: jvm/app\ndependencies:\n  - a:b:1\n";
        mock.add_file("/proj/module.yaml", text);
        mock.on_fetch(|req: &openidea_plugin::HttpRequest| {
            let body = if req.method == "POST" && req.url.contains("/search/projects") {
                PROJECT_SEARCH_JSON.as_bytes().to_vec()
            } else if req.url.ends_with("/project/ktorio/ktor/packages") {
                PACKAGES_JSON.as_bytes().to_vec()
            } else if req
                .url
                .ends_with("/package/io.ktor/ktor-client-core/versions")
            {
                VERSIONS_JSON.as_bytes().to_vec()
            } else {
                return Err(Error::Invalid(format!("unexpected request {}", req.url)));
            };
            Ok(openidea_plugin::HttpResponse {
                status: 200,
                headers: Vec::new(),
                body,
            })
        });
        mock.queue_pick_query("ktor", None);
        mock.answer_next_prompt(Some(&["p:ktorio/ktor"]));
        mock.answer_next_prompt(Some(&["pkg:0"]));
        mock.answer_next_prompt(Some(&["3.2.5"]));

        let doc = Document {
            path: "/proj/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        };
        let action = code_actions_for_module(
            &doc.path,
            &doc.text,
            Range {
                start: Position::new(2, 0),
                end: Position::new(2, 0),
            },
        )
        .remove(0);
        let resolved = resolve_klibs_action(&doc, action).expect("resolves");
        assert!(resolved.edits.is_empty());

        let ev = mock
            .fire_timer(INSERT_TIMER_ID)
            .expect("insert timer armed");
        let mut plugin = crate::Main::default();
        plugin.handle_events(std::slice::from_ref(&ev), &mock.invocation());

        assert!(
            !mock.storage().contains_key(PENDING_INSERT_KEY),
            "pending marker is cleared after the flow"
        );
        let project =
            host::project_of("/proj/module.yaml").expect("project_of resolves the target");
        assert_eq!(
            project.read_file("/proj/module.yaml").expect("read"),
            "product: jvm/app\ndependencies:\n  - a:b:1\n  - io.ktor:ktor-client-core:3.2.5\n",
            "the timer flow writes through the project found by project_of"
        );
        assert!(mock.notifications().iter().any(|n| {
            n.body
                .contains("Added io.ktor:ktor-client-core:3.2.5 to /proj/module.yaml")
        }));
        let tasks = mock.tasks();
        assert_eq!(tasks.len(), 1, "timer flow has its own task");
        assert!(tasks[0].ended, "task ends with the timer handler");
        assert!(mock.status_items().is_empty());
    }

    #[test]
    fn insert_timer_without_a_project_falls_back_to_the_notification_button() {
        let mock = MockHost::install().with_capabilities(&["storage"]);
        mock.set_project_root(None);
        let text = "product: jvm/app\ndependencies:\n  - a:b:1\n";
        let doc = Document {
            path: "/proj/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        };
        let action = code_actions_for_module(
            &doc.path,
            &doc.text,
            Range {
                start: Position::new(2, 0),
                end: Position::new(2, 0),
            },
        )
        .remove(0);
        resolve_klibs_action(&doc, action).expect("resolves");

        let ev = mock
            .fire_timer(INSERT_TIMER_ID)
            .expect("insert timer armed");
        let mut plugin = crate::Main::default();
        plugin.handle_events(std::slice::from_ref(&ev), &mock.invocation());

        assert!(
            !mock.storage().contains_key(PENDING_INSERT_KEY),
            "the fallback clears the pending marker"
        );
        assert!(
            mock.project_notifications().is_empty(),
            "no project notification when project_of finds no open project"
        );
        let action_notes = mock.notifications_with_actions();
        assert_eq!(action_notes.len(), 1);
        assert_eq!(action_notes[0].actions[0].command, COMMAND_ID);
        assert_eq!(
            action_notes[0].actions[0].argument.as_deref(),
            Some("insert:/proj/module.yaml:2")
        );
        assert!(mock.tasks().is_empty(), "the search flow never starts");
        assert!(mock.requests().is_empty(), "no network request is made");
        assert!(mock.timers().is_empty());
    }

    #[test]
    fn insert_timer_picker_cancel_clears_the_marker_quietly() {
        let mock =
            MockHost::install().with_capabilities(&["project.read", "project.write", "storage"]);
        mock.set_project_root(Some("/proj"));
        let text = "product: jvm/app\ndependencies:\n  - a:b:1\n";
        mock.add_file("/proj/module.yaml", text);
        let doc = Document {
            path: "/proj/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        };
        let action = code_actions_for_module(
            &doc.path,
            &doc.text,
            Range {
                start: Position::new(2, 0),
                end: Position::new(2, 0),
            },
        )
        .remove(0);
        resolve_klibs_action(&doc, action).expect("resolves");

        let ev = mock
            .fire_timer(INSERT_TIMER_ID)
            .expect("insert timer armed");
        let mut plugin = crate::Main::default();
        plugin.handle_events(std::slice::from_ref(&ev), &mock.invocation());

        assert!(
            !mock.storage().contains_key(PENDING_INSERT_KEY),
            "closing the picker clears the pending marker"
        );
        assert!(mock.notifications().is_empty());
        assert!(mock.notifications_with_actions().is_empty());
        let project = mock.invocation().project().expect("project");
        assert_eq!(project.read_file("/proj/module.yaml").expect("read"), text);
        let tasks = mock.tasks();
        assert_eq!(tasks.len(), 1);
        assert_eq!(
            tasks[0].reports,
            vec![(0, None, Some("Searching klibs.io…".to_string()))]
        );
        assert!(tasks[0].ended);
        assert!(mock.status_items().is_empty());

        // A repeated timer firing without a stashed target does nothing.
        let mut plugin = crate::Main::default();
        plugin.handle_events(&[Event::Timer(INSERT_TIMER_ID.into())], &mock.invocation());
        assert_eq!(mock.tasks().len(), 1, "stale timer firing is ignored");
    }

    #[test]
    fn insert_timer_picker_gate_rejection_falls_back_to_the_notification_button() {
        let mock = MockHost::install().with_capabilities(&["project.read", "storage"]);
        mock.set_project_root(Some("/proj"));
        let text = "product: jvm/app\ndependencies:\n  - a:b:1\n";
        mock.add_file("/proj/module.yaml", text);
        let doc = Document {
            path: "/proj/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        };
        let action = code_actions_for_module(
            &doc.path,
            &doc.text,
            Range {
                start: Position::new(2, 0),
                end: Position::new(2, 0),
            },
        )
        .remove(0);
        resolve_klibs_action(&doc, action).expect("resolves");

        let result = run_pending_insert(&mock.invocation(), |_, _, _| {
            Err(KlibsError::Invalid(
                "can only ask the user from a command or event".into(),
            ))
        });
        assert!(result.is_none());
        assert!(
            !mock.storage().contains_key(PENDING_INSERT_KEY),
            "gate rejection clears the pending marker"
        );
        let notes = mock.project_notifications();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].0, "/proj");
        assert_eq!(notes[0].1.actions[0].command, COMMAND_ID);
        assert_eq!(
            notes[0].1.actions[0].argument.as_deref(),
            Some("insert:/proj/module.yaml:2")
        );
        assert!(mock.notifications_with_actions().is_empty());
        assert!(mock.notifications().is_empty());
        let project = mock.invocation().project().expect("project");
        assert_eq!(project.read_file("/proj/module.yaml").expect("read"), text);
        let tasks = mock.tasks();
        assert_eq!(tasks.len(), 1);
        assert!(tasks[0].ended);
    }

    struct StaticJsonClient<'a> {
        urls: &'a std::cell::RefCell<Vec<String>>,
        body: String,
    }

    impl HttpClient for StaticJsonClient<'_> {
        fn request(&self, method: &str, url: &str, _body: Option<&str>) -> KResult<RawResponse> {
            assert_eq!(method, "POST");
            self.urls.borrow_mut().push(url.to_string());
            Ok(RawResponse {
                status: 200,
                body: self.body.as_bytes().to_vec(),
            })
        }
    }

    #[test]
    fn search_page_skips_short_queries_and_carries_pagination_cursor() {
        let urls = std::cell::RefCell::new(Vec::new());
        let client = StaticJsonClient {
            urls: &urls,
            body: search_json(SEARCH_LIMIT as usize),
        };
        let filters = Vec::new();
        let mut projects = BTreeMap::new();
        for short in ["", " a "] {
            let page = project_search_page(&client, &filters, short, None, &mut projects)
                .expect("short query is a local empty page");
            assert!(page.items.is_empty());
            assert!(page.next.is_none());
        }
        assert!(urls.borrow().is_empty(), "short queries do not hit the API");

        let page = project_search_page(&client, &filters, "ktor", None, &mut projects)
            .expect("first page");
        assert_eq!(page.items.len(), SEARCH_LIMIT as usize);
        assert_eq!(page.next.as_deref(), Some("page:2"));
        assert_eq!(page.items[0].key, "p:owner0/lib0");
        assert!(projects.contains_key("p:owner0/lib0"));
        assert_eq!(
            urls.borrow().as_slice(),
            ["https://api.klibs.io/search/projects?page=1&limit=20"]
        );

        let last_page = StaticJsonClient {
            urls: &urls,
            body: PAGE2_SEARCH_JSON.to_string(),
        };
        let page = project_search_page(&last_page, &filters, "ktor", Some("page:2"), &mut projects)
            .expect("second page");
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].key, "p:later/later-lib");
        assert!(page.next.is_none(), "a partial page ends pagination");
        assert!(projects.contains_key("p:later/later-lib"));
        assert_eq!(
            urls.borrow().last().map(String::as_str),
            Some("https://api.klibs.io/search/projects?page=2&limit=20")
        );
        // A malformed cursor falls back to the first page.
        assert_eq!(decode_search_cursor(Some("bogus")), 1);
        assert_eq!(decode_search_cursor(Some("page:3")), 3);
    }

    #[test]
    fn search_failures_map_to_retryable_messages() {
        let http = search_retry_message(&KlibsError::Http {
            status: 503,
            detail: "busy".into(),
        });
        assert!(http.contains("HTTP 503: busy"));
        assert!(http.ends_with("try again."));
        let denied = search_retry_message(&KlibsError::Denied);
        assert!(denied.contains("net:api.klibs.io"));
        assert!(denied.contains("Grant it"));
    }

    #[test]
    fn failed_search_query_is_retryable_and_research_succeeds() {
        let mock = MockHost::install().with_capabilities(&["net:api.klibs.io"]);
        let task = host::begin_task("Kotlin Toolchain: searching klibs.io", true);
        mock.on_fetch(|req: &openidea_plugin::HttpRequest| {
            assert_eq!(req.timeout_ms, Some(REQUEST_TIMEOUT_MS));
            if req.url.contains("/search/projects") {
                let body = req.body.as_deref().unwrap_or_default();
                if String::from_utf8_lossy(body).contains("\"fail\"") {
                    return Err(Error::Failed("temporary outage".into()));
                }
                return ok_json(PROJECT_SEARCH_JSON);
            }
            if req.url.ends_with("/project/ktorio/ktor/packages") {
                return ok_json(PACKAGES_JSON);
            }
            if req
                .url
                .ends_with("/package/io.ktor/ktor-client-core/versions")
            {
                return ok_json(VERSIONS_JSON);
            }
            Err(Error::Invalid(format!("unexpected request {}", req.url)))
        });
        // First query fails inside the picker; the user edits it and searches again.
        mock.queue_pick_query("fail", None);
        mock.queue_pick_query("ktor", None);
        mock.answer_next_prompt(Some(&["p:ktorio/ktor"]));
        mock.answer_next_prompt(Some(&["pkg:0"]));
        mock.answer_next_prompt(Some(&["3.2.5"]));
        let client = NetClient {
            timeout_ms: REQUEST_TIMEOUT_MS,
        };
        let choice = choose_library(&client, &Vec::new(), Some(&task)).expect("retry succeeds");
        let LibraryChoice::Selected(selection) = choice else {
            panic!("expected a selected library");
        };
        assert_eq!(selection.project.name, "ktor");
        assert_eq!(selection.package.artifact_id, "ktor-client-core");
        assert_eq!(selection.version, "3.2.5");
        let searches: Vec<_> = mock
            .requests()
            .into_iter()
            .filter(|r| r.url.contains("/search/projects"))
            .collect();
        assert_eq!(searches.len(), 2, "one failed request and one retry");
        assert!(
            String::from_utf8_lossy(searches[0].body.as_deref().unwrap_or_default())
                .contains("\"fail\"")
        );
        assert!(
            String::from_utf8_lossy(searches[1].body.as_deref().unwrap_or_default())
                .contains("\"ktor\"")
        );
        assert!(
            mock.notifications().is_empty(),
            "a picker error stays retryable instead of notifying"
        );
        let tasks = mock.tasks();
        assert_eq!(tasks.len(), 1);
        assert_eq!(
            tasks[0].reports,
            vec![
                (0, None, Some("Searching klibs.io…".to_string())),
                (
                    0,
                    None,
                    Some("Fetching packages of ktorio/ktor…".to_string())
                ),
                (
                    0,
                    None,
                    Some("Fetching versions of io.ktor:ktor-client-core…".to_string())
                ),
            ]
        );
        assert!(mock.status_items().is_empty());
    }

    #[test]
    fn pagination_cursor_loads_next_page_and_resolves_a_later_page_item() {
        let mock = MockHost::install().with_capabilities(&["net:api.klibs.io"]);
        let first_page = search_json(SEARCH_LIMIT as usize);
        mock.on_fetch(move |req: &openidea_plugin::HttpRequest| {
            if req.url.contains("/search/projects") {
                if req.url.contains("page=2") {
                    return ok_json(PAGE2_SEARCH_JSON);
                }
                return ok_json(&first_page);
            }
            if req.url.ends_with("/project/later/later-lib/packages") {
                return ok_json(SINGLE_PACKAGE_JSON);
            }
            if req.url.ends_with("/package/dev.later/later-lib/versions") {
                return ok_json(SINGLE_VERSION_JSON);
            }
            Err(Error::Invalid(format!("unexpected request {}", req.url)))
        });
        mock.queue_pick_query("ktor", None);
        mock.queue_pick_query("ktor", Some("page:2"));
        mock.answer_next_prompt(Some(&["p:later/later-lib"]));
        let client = NetClient {
            timeout_ms: REQUEST_TIMEOUT_MS,
        };
        let choice =
            choose_library(&client, &Vec::new(), None).expect("selects a second-page item");
        let LibraryChoice::Selected(selection) = choice else {
            panic!("expected a selected library");
        };
        assert_eq!(selection.project.name, "later-lib");
        assert_eq!(selection.project.owner_login, "later");
        assert_eq!(selection.package.group_id, "dev.later");
        assert_eq!(selection.version, "1.0.0");
        let search_urls: Vec<String> = mock
            .requests()
            .into_iter()
            .filter(|r| r.url.contains("/search/projects"))
            .map(|r| r.url)
            .collect();
        assert_eq!(
            search_urls,
            vec![
                "https://api.klibs.io/search/projects?page=1&limit=20".to_string(),
                "https://api.klibs.io/search/projects?page=2&limit=20".to_string(),
            ]
        );
    }
}
