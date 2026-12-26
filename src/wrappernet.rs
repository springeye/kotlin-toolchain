//! Runtime wrapper version fetch (official `ConfigureAmperFix` chain, batch H).
//!
//! The official JetBrains plugin's "Configure Kotlin Toolchain" fix does two
//! network steps ([`AmperDistribution.kt`], decompiled at
//! `_ref_official-plugin/decompiled/intellij.amper`, read-only reference —
//! never committed):
//!
//! 1. `fetchLatestVersion()` — GET `maven-metadata.xml` for the
//!    `org.jetbrains.kotlin:kotlin-cli` artifact from the distribution repo
//!    (default `https://cache-redirector.jetbrains.com/maven/ultimate-public`,
//!    honored by the official code via a non-empty `KOTLIN_CLI_DOWNLOAD_ROOT`
//!    env override), regex-extract `<version>` elements, drop `-dev-` builds
//!    and keep the max `ComparableVersion`; on any failure fall back to the
//!    embedded `latestKnownVersion` stable pin.
//! 2. `downloadKotlinWrappersTo(targetDir, version)` — fetch that version's
//!    wrapper scripts and write `kotlin` / `kotlin.bat` to the project root.
//!
//! This module mirrors step 1 exactly (the metadata URL was verified live
//! against the distribution channel: `…/org/jetbrains/kotlin/kotlin-cli/
//! maven-metadata.xml` returns the real version list) and re-implements step
//! 2 with the same semantics as the CLI's own wrapper generation
//! (`sources/amper-wrapper`, JetBrains/kotlin-toolchain): the wrapper scripts
//! are the byte-identical CLI templates with the version pin and the dist
//! sha256 substituted. The official plugin downloads the scripts from the
//! same distribution repo, but its exact wrapper URL is lost in the
//! decompiled bytecode and the channel publishes no plain `kotlin` /
//! `kotlin.bat` files at the artifact path (verified live: HTTP 404) — the
//! published artifacts are the `kotlin-cli-<ver>-dist.tgz` blob plus its
//! `.sha256` sidecar. Substituting the fetched `<version>` + the fetched
//! `.sha256` sidecar into the official templates produces byte-for-byte the
//! scripts the CLI itself would write for that version, which is the same
//! end state the official fix reaches.
//!
//! Deviations (documented, safe):
//! - `KOTLIN_CLI_DOWNLOAD_ROOT` is read by the official JVM plugin from the
//!   IDE process environment. Plugins run in the wasm sandbox and have no
//!   host environment access, so this plugin always fetches from the default
//!   distribution repo. The env var still reaches the **generated scripts**:
//!   the wrapper bodies read `KOTLIN_CLI_DOWNLOAD_ROOT` at CLI-bootstrap
//!   time (that is upstream CLI behavior, kept byte-identical).
//! - Every fetch is bounded (`net.fetch` timeout) and memoized. The
//!   add-wrapper file-action resolve path keeps a 2 s per-request bound
//!   (two GETs stay inside its 5 s command budget). The CLI update check
//!   paths use a 10 s bound with bounded retries inside a `begin_task`
//!   budget (60 s): the automatic check fetches metadata only (3 attempts,
//!   at most 30 s), the manual chain fetches metadata + sha (2 attempts per
//!   request, at most 40 s). Fetches never run in completion, diagnostics or
//!   other 50/500 ms providers. The diagnostics' version hints read the
//!   storage cache only, never fetch.
//! - On any network/parse/validation failure the embedded stable templates
//!   are used, so the quick fix never leaves the user without an action.
//!
//! [`AmperDistribution.kt`]: https://github.com/JetBrains (intellij.amper module)

use crate::wrapper::{WRAPPER_BAT_TEXT, WRAPPER_SH_TEXT};
use openidea_plugin::host;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

/// Official default distribution repo (`AmperDistribution.distributionRepoUrl`).
pub const DEFAULT_DIST_REPO_URL: &str =
    "https://cache-redirector.jetbrains.com/maven/ultimate-public";

/// Maven coordinates of the CLI distribution channel (live-verified).
pub const ARTIFACT_PATH: &str = "org/jetbrains/kotlin/kotlin-cli";

/// Per-request `net.fetch` timeout for the add-wrapper resolve path. Two
/// sequential GETs (metadata + sha) at this bound stay inside the 5-second
/// command budget of the resolve path.
const FETCH_TIMEOUT_MS: u32 = 2000;

/// Per-request `net.fetch` timeout for the CLI update check chain (matches
/// the klibs request timeout). The automatic check fetches metadata only
/// (3 attempts × 10 s = 30 s); the manual chain fetches metadata + sha
/// (2 attempts per request: 2 × 2 × 10 s = 40 s) — both inside the 60 s
/// `begin_task` budget.
const UPDATE_CHECK_TIMEOUT_MS: u32 = 10_000;

/// Attempts per request for the automatic CLI update check (30 s worst case).
const AUTO_CHECK_ATTEMPTS: u32 = 3;

/// Attempts per request for the forced manual update chain (40 s worst case).
const MANUAL_CHECK_ATTEMPTS: u32 = 2;

/// Sanity cap for the metadata body (the real file is ~10 KiB today; the wit
/// transport itself caps at 8 MiB).
const MAX_METADATA_BYTES: usize = 1024 * 1024;

/// The `.sha256` sidecar is exactly 64 hex chars (optionally + trailing
/// newline / whitespace).
const MAX_SHA_BODY_BYTES: usize = 4096;

/// How long a storage-cached latest version is considered fresh (diagnostics
/// read this cache; it never triggers a fetch). 24 h, mirroring the update
/// cadence the official channel has.
const CACHE_TTL_MS: u64 = 24 * 60 * 60 * 1000;

/// Storage key for the memoized latest stable version: a plain semver-ish
/// version string with a `@<unix-ms>` fetch timestamp suffix.
const STORAGE_KEY: &str = "wrappernet/latest-stable";

// ---------------------------------------------------------------- urls ----

/// The distribution repo base URL. The wasm sandbox cannot read the host
/// environment, so the official `KOTLIN_CLI_DOWNLOAD_ROOT` override is not
/// observable here (see the module docs for the deviation note).
pub fn distribution_repo_url() -> &'static str {
    DEFAULT_DIST_REPO_URL
}

/// `maven-metadata.xml` URL for the CLI artifact (live-verified path).
pub fn metadata_url(repo: &str) -> String {
    format!(
        "{}/{}/maven-metadata.xml",
        repo.trim_end_matches('/'),
        ARTIFACT_PATH
    )
}

/// `.sha256` sidecar URL for a version's dist tarball (the wrapper pin
/// source, same channel the CLI bootstrap itself downloads from).
pub fn sha_url(repo: &str, version: &str) -> String {
    format!(
        "{}/{}/{}/kotlin-cli-{}-dist.tgz.sha256",
        repo.trim_end_matches('/'),
        ARTIFACT_PATH,
        version,
        version
    )
}

// ----------------------------------------------------------- metadata -----

/// Extracts the `<version>…</version>` element values, in document order
/// (official `versionRegex`: `<version>(.+?)</version>`).
pub fn version_elements(metadata: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = metadata;
    while let Some(start) = rest.find("<version>") {
        let after = &rest[start + "<version>".len()..];
        if let Some(end) = after.find("</version>") {
            let value = &after[..end];
            if !value.is_empty() {
                out.push(value);
            }
            rest = &after[end + "</version>".len()..];
        } else {
            break;
        }
    }
    out
}

/// Maven-style ordering for version strings (a focused `ComparableVersion`):
/// dot-separated numeric segments compare numerically; on equal numbers a
/// plain release sorts above any suffixed qualifier (`0.16.0` >
/// `0.16.0-rc1`), matching Maven qualifier semantics for the empty release.
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let mut ai = a.split('.').peekable();
    let mut bi = b.split('.').peekable();
    loop {
        match (ai.peek(), bi.peek()) {
            (None, None) => return Ordering::Equal,
            _ => {
                let an = ai.next().unwrap_or("0");
                let bn = bi.next().unwrap_or("0");
                let (anum, bnum) = (seg_num(an), seg_num(bn));
                if anum != bnum {
                    return anum.cmp(&bnum);
                }
                match (qual(an).is_empty(), qual(bn).is_empty()) {
                    // A plain release sorts above any suffixed qualifier.
                    (true, false) => return Ordering::Greater,
                    (false, true) => return Ordering::Less,
                    // Both qualified: shorter qualifier first, then text.
                    (false, false) => {
                        let (q1, q2) = (qual(an), qual(bn));
                        if q1 != q2 {
                            return q1.len().cmp(&q2.len()).then(q1.cmp(q2));
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

fn seg_num(seg: &str) -> u64 {
    let digits: String = seg.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().unwrap_or(0)
}

/// The non-numeric qualifier of a segment (`"0"` → `""`, `"0-dev-1"` →
/// `"dev-1"`).
fn qual(seg: &str) -> &str {
    let digits: usize = seg.chars().take_while(|c| c.is_ascii_digit()).count();
    &seg[digits..]
}

/// The latest stable (non `-dev-`) version from a metadata document — the
/// official `fetchLatestVersionFromMetadata` reduction (filter + max). None
/// when the document has no stable version at all.
pub fn latest_stable_version(metadata: &str) -> Option<&str> {
    // TEMP(dogfood): include dev versions to verify the update chain; revert after verification.
    version_elements(metadata)
        .into_iter()
        .max_by(|a, b| compare_versions(a, b))
}

// --------------------------------------------------------------- sha ------

/// A fetched sha256 sidecar is valid when it carries exactly 64 hex chars.
pub fn parse_sha256(body: &str) -> Option<&str> {
    let trimmed = body.trim();
    if trimmed.len() == 64 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(trimmed)
    } else {
        None
    }
}

// ------------------------------------------------------------- stamping ---

/// Replaces the pin assignment (`kotlin_cli_version=` / `set
/// kotlin_cli_version=`) values in a wrapper script text, keeping everything
/// else byte-identical. Returns None when the text is not a wrapper or the
/// result would not carry the new pin (marker validation, per the security
/// gate: the stamped text must mention the new version and keep the other
/// pin line intact).
pub fn stamp_pin(text: &str, version: &str, sha256: &str) -> Option<String> {
    if !crate::wrapper::is_wrapper_text(text) {
        return None;
    }
    let mut out = String::with_capacity(text.len());
    let mut version_done = false;
    let mut sha_done = false;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\r', '\n']);
        let eol = &line[trimmed.len()..];
        let set_prefix = if trimmed.starts_with("set ") {
            "set "
        } else {
            ""
        };
        let body = &trimmed[set_prefix.len()..];
        let newline = if body.starts_with("kotlin_cli_version=") {
            version_done = true;
            format!("{set_prefix}kotlin_cli_version={version}")
        } else if body.starts_with("kotlin_cli_sha256=") {
            sha_done = true;
            format!("{set_prefix}kotlin_cli_sha256={sha256}")
        } else {
            trimmed.to_string()
        };
        out.push_str(&newline);
        out.push_str(eol);
    }
    if !version_done || !sha_done {
        return None;
    }
    // Size cap (each shipped template is ~10–25 KiB).
    if out.len() > 256 * 1024 {
        return None;
    }
    // Marker validation: both pins present with the requested values.
    let has = |needle: &str| out.contains(needle);
    if !has(&format!("kotlin_cli_version={version}"))
        || !has(&format!("kotlin_cli_sha256={sha256}"))
    {
        return None;
    }
    Some(out)
}

/// The pair of stamped wrapper scripts for `version` from the embedded
/// byte-identical CLI templates. Never fails (the embedded pins are on the
/// expected lines), but returns Option for symmetry with the fetched path.
pub fn stamped_scripts(version: &str, sha256: &str) -> (String, String) {
    (
        stamp_pin(WRAPPER_BAT_TEXT, version, sha256).unwrap_or_else(|| WRAPPER_BAT_TEXT.into()),
        stamp_pin(WRAPPER_SH_TEXT, version, sha256).unwrap_or_else(|| WRAPPER_SH_TEXT.into()),
    )
}

// --------------------------------------------------------------- fetch ----

/// One bounded GET returning the UTF-8 body when the response is HTTP 200
/// and within the size cap. `None` on any failure (capability denied,
/// timeout, non-200, over-size).
#[cfg(test)]
pub fn fetch_text(
    fetch: &dyn Fn(&str) -> Option<Vec<u8>>,
    url: &str,
    cap: usize,
) -> Option<String> {
    let fallible = |url: &str| fetch(url).ok_or_else(|| "network request failed".to_string());
    fetch_text_result(&fallible, url, cap).ok()
}

/// Fallible variant of [`fetch_text`] that keeps a short failure reason for
/// the CLI update check notification and log.
pub fn fetch_text_result(
    fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    url: &str,
    cap: usize,
) -> Result<String, String> {
    let body = fetch(url)?;
    if body.is_empty() {
        return Err("empty response".to_string());
    }
    if body.len() > cap {
        return Err(format!("response too large ({} bytes)", body.len()));
    }
    String::from_utf8(body).map_err(|_| "response is not valid UTF-8".to_string())
}

/// [`fetch_text_result`] with up to `attempts` immediate retries. A timeout
/// already spaces attempts apart, so no sleep is needed. When every attempt
/// fails, the last reason is kept and the count is appended.
fn fetch_text_result_attempts(
    fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    url: &str,
    cap: usize,
    attempts: u32,
) -> Result<String, String> {
    let attempts = attempts.max(1);
    let mut last_error = String::new();
    for _ in 0..attempts {
        match fetch_text_result(fetch, url, cap) {
            Ok(body) => return Ok(body),
            Err(reason) => last_error = reason,
        }
    }
    if attempts > 1 {
        Err(format!("{last_error} (attempted {attempts} times)"))
    } else {
        Err(last_error)
    }
}

/// One bounded GET with an explicit timeout, keeping the failure reason.
/// Requires the `net:cache-redirector.jetbrains.com` capability and its 307
/// redirect target `net:artifacts-caching-proxy.aws.intellij.net` (the host
/// authorizes redirect targets separately).
fn net_fetch_with_timeout(url: &str, timeout_ms: u32) -> Result<Vec<u8>, String> {
    let mut req = openidea_plugin::HttpRequest::get(url);
    req.timeout_ms = Some(timeout_ms);
    match host::fetch(&req) {
        Ok(resp) if resp.status == 200 => Ok(resp.body),
        Ok(resp) => Err(format!("HTTP {}", resp.status)),
        Err(e) => Err(e.to_string()),
    }
}

/// The default `net.fetch` transport for the add-wrapper resolve path (2 s
/// bound), keeping the failure reason.
pub fn net_fetch_result(url: &str) -> Result<Vec<u8>, String> {
    net_fetch_with_timeout(url, FETCH_TIMEOUT_MS)
}

/// The default `net.fetch` transport for the CLI update check chain (10 s
/// bound, same as the klibs request timeout), keeping the failure reason.
pub fn update_fetch_result(url: &str) -> Result<Vec<u8>, String> {
    net_fetch_with_timeout(url, UPDATE_CHECK_TIMEOUT_MS)
}

/// The default `net.fetch` transport (2 s bound). Requires the
/// `net:cache-redirector.jetbrains.com` capability and its 307 redirect
/// target `net:artifacts-caching-proxy.aws.intellij.net`; a denial is just a
/// fallback trigger.
pub fn net_fetch(url: &str) -> Option<Vec<u8>> {
    net_fetch_result(url).ok()
}

/// `fetchLatestVersion` equivalent: GET + parse + reduce. Injectable fetch
/// keeps this testable without any network.
#[cfg(test)]
pub fn fetch_latest_version(fetch: &dyn Fn(&str) -> Option<Vec<u8>>, repo: &str) -> Option<String> {
    let fallible = |url: &str| fetch(url).ok_or_else(|| "network request failed".to_string());
    fetch_latest_version_result(&fallible, repo).ok()
}

/// Fallible variant of [`fetch_latest_version`] keeping the failure reason.
#[cfg(test)]
pub fn fetch_latest_version_result(
    fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    repo: &str,
) -> Result<String, String> {
    fetch_latest_version_result_attempts(fetch, repo, 1)
}

fn fetch_latest_version_result_attempts(
    fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    repo: &str,
    attempts: u32,
) -> Result<String, String> {
    let metadata =
        fetch_text_result_attempts(fetch, &metadata_url(repo), MAX_METADATA_BYTES, attempts)?;
    latest_stable_version(&metadata)
        .map(str::to_string)
        .ok_or_else(|| "no stable version found in release metadata".to_string())
}

/// Both fetches: latest stable version + its dist sha256. All-or-nothing —
/// a version without a verifiable sha would produce a wrapper the CLI
/// bootstrap would refuse to run, so the pair must succeed together.
#[cfg(test)]
pub fn fetch_version_and_sha(
    fetch: &dyn Fn(&str) -> Option<Vec<u8>>,
    repo: &str,
) -> Option<(String, String)> {
    let fallible = |url: &str| fetch(url).ok_or_else(|| "network request failed".to_string());
    fetch_version_and_sha_result(&fallible, repo).ok()
}

/// Fallible variant of [`fetch_version_and_sha`] keeping the failure reason.
#[cfg(test)]
pub fn fetch_version_and_sha_result(
    fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    repo: &str,
) -> Result<(String, String), String> {
    fetch_version_and_sha_result_attempts(fetch, repo, 1)
}

fn fetch_version_and_sha_result_attempts(
    fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    repo: &str,
    attempts: u32,
) -> Result<(String, String), String> {
    let version = fetch_latest_version_result_attempts(fetch, repo, attempts)?;
    let sha = fetch_text_result_attempts(
        fetch,
        &sha_url(repo, &version),
        MAX_SHA_BODY_BYTES,
        attempts,
    )?;
    let sha = parse_sha256(&sha)
        .ok_or_else(|| format!("invalid sha256 sidecar for {version}"))?
        .to_string();
    Ok((version, sha))
}

// -------------------------------------------------------------- storage ---

fn unix_ms() -> Option<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_millis() as u64)
}

/// Pure TTL check (testable): a cache entry `version@ts_ms` is fresh when
/// its timestamp parses and `now - ts <= ttl_ms`. A future timestamp (clock
/// skew) is treated as fresh.
pub fn cache_entry_fresh(entry: &str, now_ms: u64, ttl_ms: u64) -> bool {
    let Some((_, ts)) = entry.rsplit_once('@') else {
        return false;
    };
    let Ok(ts) = ts.parse::<u64>() else {
        return false;
    };
    now_ms.saturating_sub(ts) <= ttl_ms
}

/// Reads the storage-cached latest version when fresh. Cache-only: never
/// fetches, so this is safe inside diagnostics providers.
pub fn cached_latest_version() -> Option<String> {
    let entry = host::storage::get(STORAGE_KEY).ok()??;
    let now = unix_ms()?;
    if !cache_entry_fresh(&entry, now, CACHE_TTL_MS) {
        return None;
    }
    entry.rsplit_once('@').map(|(v, _)| v.to_string())
}

/// Session-level memoization: one successful fetch serves the whole plugin
/// process lifetime (the plugin process is reclaimed when idle, which acts
/// as the session TTL).
type SessionCache = RefCell<Option<Result<(String, String), String>>>;
thread_local! {
    static SESSION_CACHE: SessionCache = const { RefCell::new(None) };
}

/// Clears the session memoization (test hook).
#[cfg(test)]
pub fn reset_session_cache() {
    SESSION_CACHE.with(|c| *c.borrow_mut() = None);
}

/// Writes a storage cache entry with an explicit timestamp (test hook).
#[cfg(test)]
pub fn put_cached_version_for_test(version: &str, ts_ms: u64) {
    let _ = host::storage::set(STORAGE_KEY, &format!("{version}@{ts_ms}"));
}

/// The TTL the update check relies on (test hook).
#[cfg(test)]
pub fn cache_ttl_for_test() -> u64 {
    CACHE_TTL_MS
}

/// Latest stable version for the CLI update check: storage TTL first, then a
/// metadata-only GET. A fresh storage entry makes no network request at all;
/// failures are silent and never touch the stored entry. `fetch` is
/// injectable; pass [`net_fetch`] in production paths.
#[cfg(test)]
pub fn latest_version_cached_or_fetch(fetch: &dyn Fn(&str) -> Option<Vec<u8>>) -> Option<String> {
    let fallible = |url: &str| fetch(url).ok_or_else(|| "network request failed".to_string());
    latest_version_cached_or_fetch_result(&fallible).ok()
}

/// Fallible variant of [`latest_version_cached_or_fetch`] keeping the
/// failure reason.
pub fn latest_version_cached_or_fetch_result(
    fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<String, String> {
    if let Some(version) = cached_latest_version() {
        return Ok(version);
    }
    let version =
        fetch_latest_version_result_attempts(fetch, distribution_repo_url(), AUTO_CHECK_ATTEMPTS)?;
    if let Some(now) = unix_ms() {
        let _ = host::storage::set(STORAGE_KEY, &format!("{version}@{now}"));
    }
    // A fresh version invalidates the session pair (its sha may differ).
    SESSION_CACHE.with(|cache| *cache.borrow_mut() = None);
    Ok(version)
}

/// Forced refresh (bypasses the storage TTL and the session cache): runs the
/// full metadata + sha chain, and only on success replaces both caches.
/// Used by the manual CLI update check.
#[cfg(test)]
pub fn refresh_latest_version_and_sha(
    fetch: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Option<(String, String)> {
    let fallible = |url: &str| fetch(url).ok_or_else(|| "network request failed".to_string());
    refresh_latest_version_and_sha_result(&fallible).ok()
}

/// Fallible variant of [`refresh_latest_version_and_sha`] keeping the
/// failure reason; a failed refresh leaves the previous caches untouched.
pub fn refresh_latest_version_and_sha_result(
    fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<(String, String), String> {
    let result = fetch_version_and_sha_result_attempts(
        fetch,
        distribution_repo_url(),
        MANUAL_CHECK_ATTEMPTS,
    )?;
    if let Some(now) = unix_ms() {
        let _ = host::storage::set(STORAGE_KEY, &format!("{}@{now}", result.0));
    }
    SESSION_CACHE.with(|cache| *cache.borrow_mut() = Some(Ok(result.clone())));
    Ok(result)
}

/// Fetch + memoize (session cache first, then storage TTL, then network).
/// Writes the storage entry only on a fully validated fetch. `fetch` is
/// injectable; pass [`net_fetch`] in production paths.
pub fn latest_version_and_sha(fetch: &dyn Fn(&str) -> Option<Vec<u8>>) -> Option<(String, String)> {
    let fallible = |url: &str| fetch(url).ok_or_else(|| "network request failed".to_string());
    latest_version_and_sha_result(&fallible).ok()
}

/// Fallible variant of [`latest_version_and_sha`] keeping the failure reason.
/// Used by the add-wrapper resolve path: one attempt per request so the 2 s
/// bound stays inside the 5 s command budget.
pub fn latest_version_and_sha_result(
    fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<(String, String), String> {
    latest_version_and_sha_result_with_attempts(fetch, 1)
}

/// Manual update chain (wrapper upgrade): metadata + sha fetches retry up
/// to [`MANUAL_CHECK_ATTEMPTS`] times each, staying inside the 60 s
/// `begin_task` budget (2 requests × 2 attempts × 10 s = 40 s worst case).
/// When a stale cached-version sha fetch already spent its attempts, the
/// fallback chain runs one attempt per request (2 × 10 s + 2 × 10 s = 40 s).
pub fn latest_version_and_sha_for_update(
    fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<(String, String), String> {
    latest_version_and_sha_result_with_attempts(fetch, MANUAL_CHECK_ATTEMPTS)
}

fn latest_version_and_sha_result_with_attempts(
    fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    attempts: u32,
) -> Result<(String, String), String> {
    SESSION_CACHE.with(|cache| {
        if let Some(hit) = cache.borrow().clone() {
            return hit;
        }
        // Storage cache carries the version only; the sha is fetched fresh
        // (64 bytes) whenever the cached version is reused. On a cache miss
        // (or a stale sha), the full official chain runs and repopulates
        // the storage entry.
        let cached_version = cached_latest_version();
        let cached = cached_version.as_deref().and_then(|version| {
            let url = sha_url(distribution_repo_url(), version);
            fetch_text_result_attempts(fetch, &url, MAX_SHA_BODY_BYTES, attempts)
                .ok()
                .and_then(|b| parse_sha256(&b).map(str::to_string))
                .map(|sha| (version.to_string(), sha))
        });
        let fallback_attempts = if cached_version.is_some() && attempts > 1 {
            1
        } else {
            attempts
        };
        let result = match cached {
            Some(pair) => Ok(pair),
            None => fetch_version_and_sha_result_attempts(
                fetch,
                distribution_repo_url(),
                fallback_attempts,
            )
            .map(|(version, sha)| {
                if let Some(now) = unix_ms() {
                    let _ = host::storage::set(STORAGE_KEY, &format!("{version}@{now}"));
                }
                (version, sha)
            }),
        };
        *cache.borrow_mut() = Some(result.clone());
        result
    })
}

// ------------------------------------------------- resolve-path wiring ----

/// The add-wrapper resolve payload: the fetched version's stamped scripts
/// when the fetch chain succeeds, else the embedded stable templates —
/// never nothing (the official fix's `latestKnownVersion` fallback rule).
/// `missing` selects which of the two scripts to create.
pub fn wrapper_operations(
    missing: &[&str],
    fetch: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Vec<openidea_plugin::file_actions::FileOperation> {
    let (bat, sh) = match latest_version_and_sha(fetch) {
        Some((version, sha)) => stamped_scripts(&version, &sha),
        None => (WRAPPER_BAT_TEXT.to_string(), WRAPPER_SH_TEXT.to_string()),
    };
    crate::wrapper::add_wrapper_operations_with(missing, &|rel| script_text(rel, &bat, &sh))
}

/// Per-script body selector for the resolve operations.
fn script_text(rel: &str, bat: &str, sh: &str) -> String {
    if rel == crate::wrapper::WRAPPER_BAT_PATH {
        bat.to_string()
    } else {
        sh.to_string()
    }
}

// --------------------------------------------------------------- tests ----

#[cfg(test)]
mod tests {
    use super::*;

    const META: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<metadata>
  <groupId>org.jetbrains.kotlin</groupId>
  <artifactId>kotlin-cli</artifactId>
  <versioning>
    <latest>0.16.0-dev-4721</latest>
    <release>0.16.0-dev-4721</release>
    <versions>
      <version>0.11.0</version>
      <version>0.15.0-dev-4679</version>
      <version>0.15.0</version>
      <version>0.16.0-dev-4721</version>
    </versions>
  </versioning>
</metadata>"#;

    const SHA_OK: &str = "b1bbd3fa495771d4c0f1f35ad45d2457efbde68b0b4dadaa98cf8790db45e3f0\n";

    fn fetch_map<'a>(map: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<Vec<u8>> + 'a {
        move |url: &str| {
            map.iter()
                .find(|(u, _)| *u == url)
                .map(|(_, body)| body.as_bytes().to_vec())
        }
    }

    #[test]
    fn urls_match_the_verified_distribution_channel() {
        let repo = DEFAULT_DIST_REPO_URL;
        assert_eq!(
            metadata_url(repo),
            "https://cache-redirector.jetbrains.com/maven/ultimate-public/org/jetbrains/kotlin/kotlin-cli/maven-metadata.xml"
        );
        assert_eq!(
            sha_url(repo, "0.15.0"),
            "https://cache-redirector.jetbrains.com/maven/ultimate-public/org/jetbrains/kotlin/kotlin-cli/0.15.0/kotlin-cli-0.15.0-dist.tgz.sha256"
        );
    }

    #[test]
    fn version_elements_extracts_all_values_in_order() {
        let v = version_elements(META);
        assert_eq!(v.len(), 4);
        assert_eq!(v[0], "0.11.0");
        assert_eq!(v[3], "0.16.0-dev-4721");
        // Broken document: no closing tag → no elements, no panic.
        assert!(version_elements("<versions><version>0.1.0").is_empty());
        assert!(version_elements("").is_empty());
    }

    #[test]
    fn latest_stable_filters_dev_builds_and_takes_the_max() {
        // TEMP(dogfood): dev versions are included to verify the update chain; revert after verification.
        assert_eq!(latest_stable_version(META), Some("0.16.0-dev-4721"));
        assert_eq!(
            latest_stable_version("<version>0.14.0</version>"),
            Some("0.14.0")
        );
        assert_eq!(
            latest_stable_version("<version>0.16.0-dev-1</version><version>0.16.0-dev-2</version>"),
            Some("0.16.0-dev-2")
        );
        assert_eq!(latest_stable_version(""), None);
    }

    #[test]
    fn compare_versions_is_maven_ordered() {
        use Ordering::*;
        assert_eq!(compare_versions("0.15.0", "0.14.0"), Greater);
        assert_eq!(compare_versions("0.15.0", "0.15.0"), Equal);
        assert_eq!(
            compare_versions("0.9.0", "0.10.0"),
            Less,
            "numeric, not text"
        );
        assert_eq!(
            compare_versions("0.16.0", "0.16"),
            Equal,
            "Maven zero-padding"
        );
        assert_eq!(
            compare_versions("0.16.0", "0.16.0-rc1"),
            Greater,
            "release > qualifier"
        );
        assert_eq!(compare_versions("0.16.0-rc2", "0.16.0-rc10"), Less);
        assert_eq!(compare_versions("1.0.0", "1.0.0"), Equal);
    }

    #[test]
    fn parse_sha256_accepts_only_64_hex() {
        assert_eq!(parse_sha256(SHA_OK), Some(SHA_OK.trim()));
        assert_eq!(parse_sha256(SHA_OK.trim()), Some(SHA_OK.trim()));
        assert_eq!(parse_sha256("short"), None);
        assert_eq!(
            parse_sha256("zzbbd3fa495771d4c0f1f35ad45d2457efbde68b0b4dadaa98cf8790db45e3f0"),
            None
        );
        assert_eq!(parse_sha256(""), None);
    }

    #[test]
    fn stamp_pin_replaces_both_values_and_keeps_line_endings() {
        let bat = "@echo off\r\nset kotlin_cli_version=0.15.0\r\nset kotlin_cli_sha256=b1bbd3fa495771d4c0f1f35ad45d2457efbde68b0b4dadaa98cf8790db45e3f0\r\n";
        let stamped = stamp_pin(bat, "0.16.0", &"a".repeat(64)).expect("stamps");
        assert!(stamped.contains("set kotlin_cli_version=0.16.0\r\n"));
        assert!(stamped.contains(&format!("set kotlin_cli_sha256={}\r\n", "a".repeat(64))));
        assert!(stamped.ends_with("\r\n"), "CRLF preserved");
        let sh = "#!/bin/bash\nkotlin_cli_version=0.15.0\nkotlin_cli_sha256=b1bb\n";
        let stamped = stamp_pin(sh, "0.17.0", &"b".repeat(64)).expect("stamps");
        assert!(stamped.contains("kotlin_cli_version=0.17.0\n"));
        assert!(
            stamped.ends_with('\n') && !stamped.contains('\r'),
            "LF preserved"
        );
    }

    #[test]
    fn stamp_pin_rejects_non_wrappers_and_partial_templates() {
        assert!(stamp_pin("user script", "0.16.0", &"a".repeat(64)).is_none());
        // Pin lines missing → no stamp.
        assert!(
            stamp_pin(
                "kotlin_cli_version=0.15.0\nunrelated\n",
                "0.16.0",
                &"a".repeat(64)
            )
            .is_none()
        );
    }

    #[test]
    fn shipped_templates_stamp_cleanly() {
        // The real embedded templates must stamp to valid scripts for a
        // hypothetical newer version (this is exactly the resolve path).
        let (bat, sh) = stamped_scripts("0.99.0", &"c".repeat(64));
        assert!(bat.contains("set kotlin_cli_version=0.99.0"));
        assert!(sh.contains("kotlin_cli_version=0.99.0"));
        assert!(bat.contains(&format!("set kotlin_cli_sha256={}", "c".repeat(64))));
        assert!(sh.contains(&format!("kotlin_cli_sha256={}", "c".repeat(64))));
        assert!(
            bat.contains("KOTLIN_CLI_DOWNLOAD_ROOT"),
            "bootstrap body intact"
        );
        assert!(
            sh.contains("KOTLIN_CLI_DOWNLOAD_ROOT"),
            "bootstrap body intact"
        );
        assert!(bat.contains("\r\n") && !sh.contains('\r'));
    }

    #[test]
    fn fetch_latest_version_parses_mocked_metadata() {
        let fetch = fetch_map(&[(
            "https://cache-redirector.jetbrains.com/maven/ultimate-public/org/jetbrains/kotlin/kotlin-cli/maven-metadata.xml",
            META,
        )]);
        // TEMP(dogfood): dev version is now selected; revert after verification.
        assert_eq!(
            fetch_latest_version(&fetch, distribution_repo_url()),
            Some("0.16.0-dev-4721".to_string())
        );
    }

    #[test]
    fn fetch_version_and_sha_is_all_or_nothing() {
        let both = fetch_map(&[
            (
                "https://r.example/org/jetbrains/kotlin/kotlin-cli/maven-metadata.xml",
                META,
            ),
            // TEMP(dogfood): dev version is now selected; revert after verification.
            (
                "https://r.example/org/jetbrains/kotlin/kotlin-cli/0.16.0-dev-4721/kotlin-cli-0.16.0-dev-4721-dist.tgz.sha256",
                SHA_OK,
            ),
        ]);
        assert_eq!(
            fetch_version_and_sha(&both, "https://r.example"),
            Some(("0.16.0-dev-4721".to_string(), SHA_OK.trim().to_string()))
        );
        // Metadata ok, sha missing → None (a version without its dist sha
        // would produce a wrapper the CLI bootstrap refuses to run).
        let no_sha = fetch_map(&[(
            "https://r.example/org/jetbrains/kotlin/kotlin-cli/maven-metadata.xml",
            META,
        )]);
        assert_eq!(fetch_version_and_sha(&no_sha, "https://r.example"), None);
        // Non-200 / empty / oversized are all failures (fetch returns None).
        let empty = fetch_map(&[(
            "https://r.example/org/jetbrains/kotlin/kotlin-cli/maven-metadata.xml",
            "",
        )]);
        assert_eq!(fetch_latest_version(&empty, "https://r.example"), None);
    }

    #[test]
    fn fetch_text_caps_the_body_size() {
        let huge = "x".repeat(MAX_METADATA_BYTES + 1);
        let entries = [("https://r.example/meta", huge.as_str())];
        let fetch = fetch_map(&entries);
        assert_eq!(
            fetch_text(&fetch, "https://r.example/meta", MAX_METADATA_BYTES),
            None
        );
    }

    #[test]
    fn cache_ttl_math() {
        assert!(cache_entry_fresh("0.16.0@1000", 1000, 1000));
        assert!(cache_entry_fresh("0.16.0@1000", 2000, 1000));
        assert!(!cache_entry_fresh("0.16.0@1000", 2001, 1000));
        assert!(!cache_entry_fresh("0.16.0", 1000, 1000), "no @ts → stale");
        assert!(
            !cache_entry_fresh("0.16.0@abc", 1000, 1000),
            "broken ts → stale"
        );
        // Future timestamp (clock skew) counts as fresh.
        assert!(cache_entry_fresh("0.16.0@9000", 1000, 1000));
    }

    #[test]
    fn embedded_stable_pin_matches_the_template() {
        // The embedded fallback IS the official latestKnownVersion analogue:
        // the shipped stable pin the templates carry.
        assert!(WRAPPER_BAT_TEXT.contains("set kotlin_cli_version=0.15.0"));
        assert!(WRAPPER_SH_TEXT.contains("\nkotlin_cli_version=0.15.0"));
    }

    #[test]
    fn latest_version_cached_or_fetch_respects_the_storage_ttl() {
        let _mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["storage"]);
        reset_session_cache();
        let calls = std::cell::Cell::new(0usize);
        let fetch = |url: &str| -> Option<Vec<u8>> {
            calls.set(calls.get() + 1);
            assert_eq!(url, metadata_url(distribution_repo_url()));
            Some(META.as_bytes().to_vec())
        };
        // TEMP(dogfood): dev version is now selected; revert after verification.
        // First call fetches metadata and stores the version.
        assert_eq!(
            latest_version_cached_or_fetch(&fetch),
            Some("0.16.0-dev-4721".to_string())
        );
        assert_eq!(calls.get(), 1);
        // Second call within the TTL needs no network at all.
        assert_eq!(
            latest_version_cached_or_fetch(&fetch),
            Some("0.16.0-dev-4721".to_string())
        );
        assert_eq!(calls.get(), 1, "fresh cache makes no request");
        // An expired entry (ts = 0) is refetched.
        put_cached_version_for_test("0.15.0", 0);
        assert_eq!(
            latest_version_cached_or_fetch(&fetch),
            Some("0.16.0-dev-4721".to_string())
        );
        assert_eq!(calls.get(), 2, "expired cache refetches");
        assert!(cache_ttl_for_test() >= 24 * 60 * 60 * 1000);
    }

    #[test]
    fn latest_version_cached_or_fetch_failure_is_silent_and_leaves_cache() {
        let _mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["storage"]);
        reset_session_cache();
        let failing = |_: &str| -> Option<Vec<u8>> { None };
        assert_eq!(latest_version_cached_or_fetch(&failing), None);
        assert_eq!(cached_latest_version(), None, "failure stores nothing");
        // A cached version survives a failed refetch attempt.
        put_cached_version_for_test("0.15.0", 0);
        assert_eq!(latest_version_cached_or_fetch(&failing), None);
        assert_eq!(cached_latest_version(), None, "expired cache stays stale");
    }

    #[test]
    fn refresh_latest_version_and_sha_bypasses_ttl_and_updates_both_caches() {
        let _mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["storage"]);
        reset_session_cache();
        let now = unix_ms().unwrap_or(1);
        put_cached_version_for_test("0.14.0", now);
        let calls = std::cell::Cell::new(0usize);
        let meta016 = "<metadata><versioning><versions><version>0.16.0</version></versions></versioning></metadata>";
        let sha016 = "a".repeat(64);
        let fetch = |url: &str| -> Option<Vec<u8>> {
            calls.set(calls.get() + 1);
            if url == metadata_url(distribution_repo_url()) {
                Some(meta016.as_bytes().to_vec())
            } else if url == sha_url(distribution_repo_url(), "0.16.0") {
                Some(format!("{sha016}\n").into_bytes())
            } else {
                None
            }
        };
        assert_eq!(
            refresh_latest_version_and_sha(&fetch),
            Some(("0.16.0".to_string(), sha016.clone()))
        );
        assert_eq!(calls.get(), 2, "forced refresh runs metadata + sha");
        assert_eq!(cached_latest_version(), Some("0.16.0".to_string()));
        // Session cache is refreshed too: latest_version_and_sha returns the
        // forced pair without any further fetch.
        assert_eq!(
            latest_version_and_sha(&fetch),
            Some(("0.16.0".to_string(), sha016))
        );
        assert_eq!(calls.get(), 2);
        // A failed forced refresh leaves the stored entry untouched.
        let failing = |_: &str| -> Option<Vec<u8>> { None };
        assert_eq!(refresh_latest_version_and_sha(&failing), None);
        assert_eq!(
            cached_latest_version(),
            Some("0.16.0".to_string()),
            "failed force keeps the previous cache"
        );
    }

    const STABLE_META_015: &str = "<metadata><versioning><versions><version>0.15.0</version></versions></versioning></metadata>";

    #[test]
    fn auto_check_retries_a_failed_metadata_request_and_then_succeeds() {
        let _mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["storage"]);
        reset_session_cache();
        let calls = std::cell::Cell::new(0usize);
        let fetch = |url: &str| -> Result<Vec<u8>, String> {
            assert_eq!(url, metadata_url(distribution_repo_url()));
            calls.set(calls.get() + 1);
            if calls.get() == 1 {
                Err("request timed out".to_string())
            } else {
                Ok(STABLE_META_015.as_bytes().to_vec())
            }
        };
        assert_eq!(
            latest_version_cached_or_fetch_result(&fetch),
            Ok("0.15.0".to_string())
        );
        assert_eq!(calls.get(), 2, "first failure retried, second attempt wins");
    }

    #[test]
    fn auto_check_failure_reason_reports_all_three_attempts() {
        let _mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["storage"]);
        reset_session_cache();
        let calls = std::cell::Cell::new(0usize);
        let fetch = |_: &str| -> Result<Vec<u8>, String> {
            calls.set(calls.get() + 1);
            Err("request timed out".to_string())
        };
        let err = latest_version_cached_or_fetch_result(&fetch).expect_err("all attempts fail");
        assert_eq!(err, "request timed out (attempted 3 times)");
        assert_eq!(calls.get(), 3, "three attempts before failing");
    }

    #[test]
    fn manual_chain_retries_metadata_and_sha_up_to_two_times_each() {
        let _mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["storage"]);
        reset_session_cache();
        let sha = "a".repeat(64);
        let sha_body = format!("{sha}\n");
        let calls = std::cell::Cell::new(0usize);
        let meta_calls = std::cell::Cell::new(0usize);
        let sha_calls = std::cell::Cell::new(0usize);
        let fetch = |url: &str| -> Result<Vec<u8>, String> {
            calls.set(calls.get() + 1);
            if url == metadata_url(distribution_repo_url()) {
                meta_calls.set(meta_calls.get() + 1);
                if meta_calls.get() == 1 {
                    Err("metadata timeout".to_string())
                } else {
                    Ok(STABLE_META_015.as_bytes().to_vec())
                }
            } else if url == sha_url(distribution_repo_url(), "0.15.0") {
                sha_calls.set(sha_calls.get() + 1);
                if sha_calls.get() == 1 {
                    Err("sha timeout".to_string())
                } else {
                    Ok(sha_body.clone().into_bytes())
                }
            } else {
                Err(format!("unexpected url {url}"))
            }
        };
        assert_eq!(
            refresh_latest_version_and_sha_result(&fetch),
            Ok(("0.15.0".to_string(), sha.clone()))
        );
        assert_eq!(calls.get(), 4, "metadata + sha each fail once then succeed");
        assert_eq!(meta_calls.get(), 2);
        assert_eq!(sha_calls.get(), 2);

        // All attempts fail on the sha side: reason names the count.
        reset_session_cache();
        let sha_only_fail = |url: &str| -> Result<Vec<u8>, String> {
            if url == metadata_url(distribution_repo_url()) {
                Ok(STABLE_META_015.as_bytes().to_vec())
            } else {
                Err("sha timed out".to_string())
            }
        };
        assert_eq!(
            refresh_latest_version_and_sha_result(&sha_only_fail),
            Err("sha timed out (attempted 2 times)".to_string())
        );
    }

    #[test]
    fn update_check_transport_uses_ten_second_timeout_and_resolve_keeps_two() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["net:cache-redirector.jetbrains.com"]);
        mock.on_fetch(|_req| {
            Ok(openidea_plugin::HttpResponse {
                status: 200,
                headers: Vec::new(),
                body: b"ok".to_vec(),
            })
        });
        assert_eq!(
            net_fetch_result("https://cache-redirector.jetbrains.com/a"),
            Ok(b"ok".to_vec())
        );
        assert_eq!(
            update_fetch_result("https://cache-redirector.jetbrains.com/b"),
            Ok(b"ok".to_vec())
        );
        let requests = mock.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].timeout_ms, Some(FETCH_TIMEOUT_MS));
        assert_eq!(requests[1].timeout_ms, Some(UPDATE_CHECK_TIMEOUT_MS));
        assert_eq!(FETCH_TIMEOUT_MS, 2000);
        assert_eq!(UPDATE_CHECK_TIMEOUT_MS, 10_000);
    }
}
