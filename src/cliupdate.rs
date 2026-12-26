//! CLI release update check and one-click wrapper upgrade (plugin-only).
//!
//! The official plugin only offers "Configure Kotlin Toolchain" when the
//! wrapper scripts are missing; it does not tell the user that a newer CLI
//! release exists. This module adds that on top of the existing distribution
//! channel already used by [`crate::wrappernet`] (Maven metadata + dist
//! `.sha256` sidecar over the optional `net:cache-redirector.jetbrains.com`
//! grant plus its 307 redirect target
//! `net:artifacts-caching-proxy.aws.intellij.net`):
//!
//! - automatic check when a project's config file opens (or a restored tab
//!   gains focus), backed by the existing 24 h storage TTL cache — a failure
//!   notifies once with a short reason and stays quiet on consecutive
//!   failures until a later check succeeds;
//! - a manual command that forces a refresh (bypasses the TTL) and always
//!   reports a result, including failures with a short reason;
//! - a notification naming the current and latest version with an
//!   **Open release** button (opens the real GitHub releases page) and an
//!   **Update wrapper** button that rewrites the project's `kotlin.bat` /
//!   `kotlin` wrapper scripts with the new pin (version + sha256);
//! - a permanent **CLI** status bar item showing the current pinned version,
//!   or `⚠ <latest>` when a newer release is available; clicking it runs the
//!   forced check.
//!
//! Upgrade discipline: the two scripts are generated from the plugin-side
//! byte-identical templates via `wrappernet::stamped_scripts` (`.bat` stays
//! CRLF, `kotlin` stays LF), so the new sha256 always comes from the same
//! distribution channel the CLI bootstrap itself verifies. The rewrite asks
//! for confirmation first and touches nothing on cancel.

use crate::wrappernet;
use crate::{completion, wrapper};
use openidea_plugin::{
    Error, Invocation, NotificationAction, NotificationLevel, Project, StatusItem, host,
};
use std::cmp::Ordering;
use std::collections::BTreeSet;

// ------------------------------------------------------------- constants ---

/// Manual command: forced check (bypasses the 24 h TTL); also handles the
/// notification's `open-release` argument.
pub const COMMAND_CHECK_ID: &str = "kt-check-cli-update";
/// One-click wrapper upgrade command (notification action button).
pub const COMMAND_UPDATE_WRAPPER_ID: &str = "kt-update-wrapper";

/// Status bar item id (must match `[[contributes.statusBar]]` in plugin.toml).
pub const STATUS_ITEM_ID: &str = "kotlin-toolchain.cli";
/// Static manifest text / fallback when the current version is unknown.
pub const STATUS_NEUTRAL_TEXT: &str = "CLI";
const STATUS_NEUTRAL_TOOLTIP: &str =
    "Kotlin Toolchain: check for a newer CLI release (click to check)";

/// Official release page opened by the **Open release** button (verified
/// live: HTTP 200 at https://github.com/JetBrains/kotlin-toolchain/releases).
pub const RELEASE_URL: &str = "https://github.com/JetBrains/kotlin-toolchain/releases";

/// Command argument of the **Open release** notification button.
pub const OPEN_RELEASE_ARG: &str = "open-release";
/// Prefix of the **Update wrapper** button argument carrying the project root.
pub const PROJECT_ARG_PREFIX: &str = "project:";

/// Timer id used to debounce the automatic check armed by config-file open /
/// restore focus events.
pub const CLI_UPDATE_TIMER_ID: &str = "kt-cli-update-check";
/// Open-check delay (above the host's 250 ms minimum).
pub const CLI_OPEN_DELAY_MS: u32 = 250;
/// Task title shown while a network check runs.
const TASK_TITLE: &str = "Kotlin Toolchain: checking CLI updates";
const NOTIFICATION_TITLE: &str = "Kotlin Toolchain";

// ------------------------------------------------------------ data types ---

/// In-process dedupe state for automatic checks and notifications.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotifyState {
    /// Projects already auto-checked in this plugin process (open trigger).
    checked_projects: BTreeSet<String>,
    /// Latest versions already reminded by a notification (manual or auto).
    notified_versions: BTreeSet<String>,
    /// True after an automatic failure was notified; cleared by the next
    /// successful check so consecutive failures notify only once.
    auto_failure_notified: bool,
}

impl NotifyState {
    /// True when `root` has not been auto-checked yet; remembers it.
    pub fn take_auto_check_project(&mut self, root: &str) -> bool {
        self.checked_projects.insert(normalize_root(root))
    }

    /// True when `root` was already auto-checked in this process.
    pub fn is_project_checked(&self, root: &str) -> bool {
        self.checked_projects.contains(&normalize_root(root))
    }

    /// Automatic channel: true only when `latest` was never reminded before;
    /// remembers it so reopening another project with the same release stays
    /// quiet.
    pub fn should_notify_auto(&mut self, latest: &str) -> bool {
        self.notified_versions.insert(latest.to_string())
    }

    /// Records a version shown by a manual notification so a later automatic
    /// check does not repeat it.
    pub fn record_notified(&mut self, latest: &str) {
        self.notified_versions.insert(latest.to_string());
    }

    /// Automatic channel failure dedupe: true only for the first failure of a
    /// consecutive failure run.
    pub fn should_notify_auto_failure(&mut self) -> bool {
        if self.auto_failure_notified {
            false
        } else {
            self.auto_failure_notified = true;
            true
        }
    }

    /// Any successful check resets the automatic failure dedupe.
    pub fn record_check_success(&mut self) {
        self.auto_failure_notified = false;
    }
}

// ------------------------------------------------------ version compare ----

/// Trims and normalizes a version string; returns `None` for non-version
/// input so garbage metadata never triggers an update prompt.
pub fn normalize_version(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    if let Some(rest) = s.strip_prefix(['v', 'V']) {
        s = rest;
    }
    if s.is_empty() || !s.as_bytes()[0].is_ascii_digit() {
        return None;
    }
    if !s
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
    {
        return None;
    }
    Some(s.to_string())
}

/// True when `latest` is strictly newer than `current`. Equal, newer-current
/// and non-standard version strings never prompt an update.
pub fn update_available(current: &str, latest: &str) -> bool {
    let (Some(current), Some(latest)) = (normalize_version(current), normalize_version(latest))
    else {
        return false;
    };
    wrappernet::compare_versions(&latest, &current) == Ordering::Greater
}

/// Formats the three-part CLI version read by `completion::cli_version_for`.
pub fn format_version(v: (u32, u32, u32)) -> String {
    format!("{}.{}.{}", v.0, v.1, v.2)
}

fn current_version(root: &str, read: &dyn Fn(&str) -> Option<String>) -> String {
    format_version(completion::cli_version_for(root, read))
}

fn normalize_root(root: &str) -> String {
    let mut s = root.replace('\\', "/");
    while s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    s
}

// ------------------------------------------------------------- messages ----

/// Notification body when a newer CLI release is available.
pub fn available_body(current: &str, latest: &str) -> String {
    format!(
        "Kotlin Toolchain CLI {latest} is available (current: {current}). \
         Use Update wrapper to pin this project's wrapper scripts to {latest}."
    )
}

/// Notification body when the project already uses the latest release.
pub fn up_to_date_body(current: &str) -> String {
    format!("Kotlin Toolchain CLI is up to date ({current}).")
}

/// Notification body when a check could not reach the distribution channel.
pub fn check_failed_body(reason: &str) -> String {
    format!("CLI update check failed: {reason}. Click the CLI status bar item to try again.")
}

/// Confirmation body for the wrapper rewrite: lists old → new and both files
/// that will be rewritten, and notes that git can revert them.
pub fn update_confirm_body(current: &str, latest: &str) -> String {
    format!(
        "Update the Kotlin Toolchain wrapper scripts: {current} → {latest}\n\n\
         The two script files kotlin.bat and kotlin will be rewritten with the new \
         version pin (kotlin_cli_version={latest} and its sha256 checksum). \
         You can revert them with git. Cancel leaves both files unchanged."
    )
}

/// Encodes the project root for the **Update wrapper** notification button.
pub fn encode_project_arg(root: &str) -> String {
    format!("{PROJECT_ARG_PREFIX}{}", normalize_root(root))
}

/// Decodes a `project:<root>` command argument.
pub fn parse_project_arg(arg: &str) -> Option<String> {
    let rest = arg.trim().strip_prefix(PROJECT_ARG_PREFIX)?.trim();
    if rest.is_empty() || rest.chars().any(|c| c.is_control()) {
        return None;
    }
    Some(rest.replace('\\', "/"))
}

// -------------------------------------------------------------- status -----

/// Computes the status bar item for the given current / latest version.
pub fn status_item_for(current: Option<&str>, latest: Option<&str>) -> StatusItem {
    let update = current
        .zip(latest)
        .filter(|(current, latest)| update_available(current, latest))
        .map(|(_, latest)| latest);
    let (text, tooltip) = if let (Some(latest), Some(current)) = (update, current) {
        (
            format!("⚠ {latest}"),
            format!(
                "Kotlin Toolchain CLI {latest} is available (current: {current}) — click to check again"
            ),
        )
    } else if let Some(current) = current {
        (
            format!("CLI {current}"),
            format!("Kotlin Toolchain CLI {current} — click to check for updates"),
        )
    } else {
        (
            STATUS_NEUTRAL_TEXT.to_string(),
            STATUS_NEUTRAL_TOOLTIP.to_string(),
        )
    };
    StatusItem {
        text,
        tooltip: Some(tooltip),
        command: Some(COMMAND_CHECK_ID.to_string()),
    }
}

/// Publishes the CLI status bar item (keeping the check command clickable).
pub fn publish_status(current: Option<&str>, latest: Option<&str>) {
    host::set_status_item(STATUS_ITEM_ID, &status_item_for(current, latest));
}

// ------------------------------------------------------------ notification ---

fn notify_in_project(
    project: &Project,
    level: NotificationLevel,
    title: &str,
    body: &str,
    actions: &[NotificationAction],
) {
    if project.notify(level, title, body, actions).is_err() {
        eprintln!("[kc-cliupdate] project.notify failed; falling back");
        if !actions.is_empty() {
            if host::notify_with_actions(level, title, body, actions).is_err() {
                host::notify(level, title, body);
            }
        } else {
            host::notify(level, title, body);
        }
    }
}

/// The two action buttons of an update-available notification: **Open
/// release** (opens the GitHub releases page) and **Update wrapper** (runs
/// `kt-update-wrapper` with this project's root encoded in the argument).
pub fn update_actions(root: &str) -> [NotificationAction; 2] {
    [
        NotificationAction::new("Open release", COMMAND_CHECK_ID).argument(OPEN_RELEASE_ARG),
        NotificationAction::new("Update wrapper", COMMAND_UPDATE_WRAPPER_ID)
            .argument(encode_project_arg(root)),
    ]
}

fn notify_available(project: &Project, root: &str, current: &str, latest: &str) {
    let body = available_body(current, latest);
    let actions = update_actions(root);
    notify_in_project(
        project,
        NotificationLevel::Info,
        NOTIFICATION_TITLE,
        &body,
        &actions,
    );
}

// ------------------------------------------------------------- checking ----

fn auto_latest() -> Result<String, String> {
    if let Some(version) = wrappernet::cached_latest_version() {
        return Ok(version);
    }
    let _task = host::begin_task(TASK_TITLE, false);
    wrappernet::latest_version_cached_or_fetch_result(&wrappernet::update_fetch_result)
}

fn forced_latest() -> Result<String, String> {
    let _task = host::begin_task(TASK_TITLE, true);
    wrappernet::refresh_latest_version_and_sha_result(&wrappernet::update_fetch_result)
        .map(|(version, _)| version)
}

/// Automatic check on project open: uses the 24 h storage cache (no request
/// when fresh), updates the status bar, and notifies only for a newer release
/// not reminded in this process. A failed check notifies once with a short
/// reason; consecutive failures stay quiet until a later check succeeds.
pub fn auto_check_project(project: &Project, state: &mut NotifyState) {
    let Ok(root) = project.root() else {
        return;
    };
    let root = normalize_root(&root);
    let read = |p: &str| project.read_file(p).ok();
    let current = current_version(&root, &read);
    let latest = match auto_latest() {
        Ok(latest) => {
            state.record_check_success();
            latest
        }
        Err(reason) => {
            publish_status(Some(&current), None);
            eprintln!("[kc-cliupdate] auto check failed root={root} current={current}: {reason}");
            if state.should_notify_auto_failure() {
                let body = check_failed_body(&reason);
                notify_in_project(
                    project,
                    NotificationLevel::Warning,
                    NOTIFICATION_TITLE,
                    &body,
                    &[],
                );
            }
            return;
        }
    };
    let available = Some(latest.as_str()).filter(|latest| update_available(&current, latest));
    publish_status(Some(&current), available);
    eprintln!(
        "[kc-cliupdate] auto check root={root} current={current} latest={latest} available={}",
        available.is_some()
    );
    let Some(latest) = available else {
        return;
    };
    if !state.should_notify_auto(latest) {
        return;
    }
    notify_available(project, &root, &current, latest);
}

/// `kt-check-cli-update`: forced refresh (bypasses the TTL). An
/// `open-release` argument opens the releases page instead (notification
/// button). Manual checks always notify the result, including failures with
/// a short reason.
pub fn check_command(
    ctx: &Invocation,
    arg: Option<&str>,
    state: &mut NotifyState,
) -> Result<Option<String>, Error> {
    let arg = arg.map(str::trim).filter(|s| !s.is_empty());
    if arg == Some(OPEN_RELEASE_ARG) {
        host::open_url(RELEASE_URL)?;
        return Ok(Some("opened the Kotlin Toolchain CLI releases page".into()));
    }
    let project = ctx
        .project()
        .ok_or("kt-check-cli-update needs an open project window")?;
    let root = normalize_root(&project.root()?);
    let read = |p: &str| project.read_file(p).ok();
    let current = current_version(&root, &read);
    let latest = match forced_latest() {
        Ok(latest) => latest,
        Err(reason) => {
            eprintln!("[kc-cliupdate] manual check failed root={root}: {reason}");
            let body = check_failed_body(&reason);
            notify_in_project(
                &project,
                NotificationLevel::Warning,
                NOTIFICATION_TITLE,
                &body,
                &[],
            );
            return Ok(Some(body));
        }
    };
    state.record_check_success();
    if update_available(&current, &latest) {
        publish_status(Some(&current), Some(&latest));
        state.record_notified(&latest);
        let body = available_body(&current, &latest);
        let actions = update_actions(&root);
        notify_in_project(
            &project,
            NotificationLevel::Info,
            NOTIFICATION_TITLE,
            &body,
            &actions,
        );
        eprintln!(
            "[kc-cliupdate] manual check root={root} current={current} latest={latest} available=true"
        );
        Ok(Some(body))
    } else {
        publish_status(Some(&current), None);
        let body = up_to_date_body(&current);
        notify_in_project(
            &project,
            NotificationLevel::Info,
            NOTIFICATION_TITLE,
            &body,
            &[],
        );
        eprintln!(
            "[kc-cliupdate] manual check root={root} current={current} latest={latest} available=false"
        );
        Ok(Some(body))
    }
}

// ------------------------------------------------------------- upgrade -----

fn find_project(ctx: &Invocation, arg: Option<&str>) -> Option<Project> {
    if let Some(root) = arg.and_then(parse_project_arg) {
        let wanted = normalize_root(&root);
        let found = host::projects()
            .unwrap_or_default()
            .into_iter()
            .find(|project| {
                project.root().ok().map(|root| normalize_root(&root)) == Some(wanted.clone())
            });
        if found.is_some() {
            return found;
        }
        return ctx.project().filter(|project| {
            project.root().ok().map(|root| normalize_root(&root)) == Some(wanted.clone())
        });
    }
    ctx.project()
}

/// `kt-update-wrapper`: rewrites the project's `kotlin.bat` and `kotlin`
/// wrapper scripts with the latest stable version's pin (version + dist
/// sha256 from the Maven channel), after confirming old → new. Cancel leaves
/// both files untouched.
pub fn update_wrapper_command(
    ctx: &Invocation,
    arg: Option<&str>,
) -> Result<Option<String>, Error> {
    let Some(project) = find_project(ctx, arg) else {
        let message = "Open the project to update its Kotlin Toolchain wrapper scripts";
        eprintln!("[kc-cliupdate] update wrapper: {message}");
        if let Some(project) = ctx.project() {
            notify_in_project(
                &project,
                NotificationLevel::Warning,
                NOTIFICATION_TITLE,
                message,
                &[],
            );
        }
        return Ok(None);
    };
    let root = normalize_root(&project.root()?);
    let read = |p: &str| project.read_file(p).ok();
    let bat_path = format!("{root}/{}", wrapper::WRAPPER_BAT_PATH);
    let sh_path = format!("{root}/{}", wrapper::WRAPPER_SH_PATH);
    // Never clobber a same-named file that is not a CLI wrapper.
    for (path, raw) in [(&bat_path, read(&bat_path)), (&sh_path, read(&sh_path))] {
        if let Some(text) = raw
            && !wrapper::is_wrapper_text(&text)
        {
            let message = format!(
                "Refusing to overwrite {path}: it is not a Kotlin Toolchain wrapper script"
            );
            eprintln!("[kc-cliupdate] update wrapper: {message}");
            notify_in_project(
                &project,
                NotificationLevel::Warning,
                NOTIFICATION_TITLE,
                &message,
                &[],
            );
            return Ok(None);
        }
    }
    let current = current_version(&root, &read);
    let fetched = {
        let _task = host::begin_task(TASK_TITLE, true);
        wrappernet::latest_version_and_sha_for_update(&wrappernet::update_fetch_result)
    };
    let (version, sha256) = match fetched {
        Ok(pair) => pair,
        Err(reason) => {
            let message = format!(
                "CLI update check failed: {reason}. Check the network or grant the optional \
                     net:cache-redirector.jetbrains.com and \
                     net:artifacts-caching-proxy.aws.intellij.net permissions, then try again."
            );
            eprintln!("[kc-cliupdate] update wrapper: {message}");
            notify_in_project(
                &project,
                NotificationLevel::Warning,
                NOTIFICATION_TITLE,
                &message,
                &[],
            );
            return Ok(None);
        }
    };
    if !update_available(&current, &version) {
        publish_status(Some(&current), None);
        let message = up_to_date_body(&current);
        notify_in_project(
            &project,
            NotificationLevel::Info,
            NOTIFICATION_TITLE,
            &message,
            &[],
        );
        return Ok(Some(message));
    }
    let (bat_text, sh_text) = wrappernet::stamped_scripts(&version, &sha256);
    let version_marker = format!("kotlin_cli_version={version}");
    let sha_marker = format!("kotlin_cli_sha256={sha256}");
    let bat_ok = bat_text.contains(&version_marker)
        && bat_text.contains(&sha_marker)
        && bat_text.contains("\r\n")
        && !bat_text.replace("\r\n", "").contains('\n');
    let sh_ok = sh_text.contains(&version_marker)
        && sh_text.contains(&sha_marker)
        && !sh_text.contains('\r');
    if !bat_ok || !sh_ok {
        let message = format!("Could not stamp the wrapper scripts for {version}");
        eprintln!("[kc-cliupdate] update wrapper: {message}");
        notify_in_project(
            &project,
            NotificationLevel::Warning,
            NOTIFICATION_TITLE,
            &message,
            &[],
        );
        return Ok(None);
    }
    let body = update_confirm_body(&current, &version);
    match host::confirm("Update Kotlin Toolchain wrapper scripts", &body) {
        Ok(true) => {}
        Ok(false) => {
            eprintln!("[kc-cliupdate] update wrapper cancelled root={root}");
            return Ok(None);
        }
        Err(e) => {
            eprintln!("[kc-cliupdate] update wrapper confirm failed root={root}: {e}");
            return Ok(None);
        }
    }
    if let Err(e) = project.write_file(&bat_path, &bat_text) {
        let message = format!("Could not write {bat_path}: {e}");
        eprintln!("[kc-cliupdate] update wrapper: {message}");
        notify_in_project(
            &project,
            NotificationLevel::Warning,
            NOTIFICATION_TITLE,
            &message,
            &[],
        );
        return Ok(None);
    }
    if let Err(e) = project.write_file(&sh_path, &sh_text) {
        let message = format!("{bat_path} was updated but writing {sh_path} failed: {e}");
        eprintln!("[kc-cliupdate] update wrapper: {message}");
        notify_in_project(
            &project,
            NotificationLevel::Warning,
            NOTIFICATION_TITLE,
            &message,
            &[],
        );
        return Ok(None);
    }
    publish_status(Some(&version), None);
    let message = format!("Kotlin Toolchain wrapper scripts updated to {version} (was {current})");
    notify_in_project(
        &project,
        NotificationLevel::Info,
        NOTIFICATION_TITLE,
        &message,
        &[],
    );
    eprintln!("[kc-cliupdate] update wrapper ok root={root} current={current} latest={version}");
    Ok(Some(message))
}

// ----------------------------------------------------------------- tests ---

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::HttpResponse;
    use openidea_plugin::mock::MockHost;

    const META_URL: &str = "https://cache-redirector.jetbrains.com/maven/ultimate-public/org/jetbrains/kotlin/kotlin-cli/maven-metadata.xml";

    fn meta_with(versions: &[&str]) -> String {
        let mut body = String::from("<metadata><versioning><versions>");
        for v in versions {
            body.push_str(&format!("<version>{v}</version>"));
        }
        body.push_str("</versions></versioning></metadata>");
        body
    }

    fn sha_url_for(version: &str) -> String {
        format!(
            "https://cache-redirector.jetbrains.com/maven/ultimate-public/org/jetbrains/kotlin/kotlin-cli/{version}/kotlin-cli-{version}-dist.tgz.sha256"
        )
    }

    fn mock_fetch(
        latest: &str,
        sha_body: &str,
    ) -> impl Fn(&openidea_plugin::HttpRequest) -> Result<HttpResponse, openidea_plugin::Error> + 'static
    {
        // TEMP(dogfood): keep the mock dev build below the current pin so the
        // up-to-date scenarios still test "no update"; revert after verification.
        let meta = meta_with(&["0.15.0", "0.14.0-dev-4721", latest]);
        let sha = format!("{sha_body}\n");
        let sha_url = sha_url_for(latest);
        move |req: &openidea_plugin::HttpRequest| {
            if req.url == META_URL {
                Ok(HttpResponse {
                    status: 200,
                    headers: Vec::new(),
                    body: meta.clone().into_bytes(),
                })
            } else if req.url == sha_url {
                Ok(HttpResponse {
                    status: 200,
                    headers: Vec::new(),
                    body: sha.clone().into_bytes(),
                })
            } else {
                Err(openidea_plugin::Error::Denied("net".into()))
            }
        }
    }

    fn wrapper_mock(latest: &str, sha_body: &str) -> MockHost {
        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "storage",
            "net:cache-redirector.jetbrains.com",
        ]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.add_file("/proj/kotlin.bat", crate::wrapper::WRAPPER_BAT_TEXT);
        mock.add_file("/proj/kotlin", crate::wrapper::WRAPPER_SH_TEXT);
        mock.on_fetch(mock_fetch(latest, sha_body));
        wrappernet::reset_session_cache();
        completion::reset_cli_version_cache();
        mock
    }

    fn test_sha() -> String {
        "abcdef0123456789".repeat(4)
    }

    #[test]
    fn version_comparison_only_prompts_when_latest_is_newer() {
        assert!(update_available("0.15.0", "0.16.0"));
        assert!(update_available("0.9.0", "0.10.0"), "numeric ordering");
        assert!(!update_available("0.15.0", "0.15.0"), "equal is silent");
        assert!(
            !update_available("0.16.0", "0.15.0"),
            "current newer is silent"
        );
        assert!(
            update_available("0.16.0-rc1", "0.16.0"),
            "stable newer than rc"
        );
        assert!(!update_available("0.16.0", "0.16.0-rc1"));
        assert!(update_available("v0.15.0", "0.16.0"));
        assert_eq!(normalize_version("  v0.15.0  "), Some("0.15.0".into()));
        // Non-standard input never prompts.
        assert!(!update_available("junk", "0.16.0"));
        assert!(!update_available("0.15.0", "not a version"));
        assert!(!update_available("", "0.16.0"));
        assert!(!update_available("0.15.0", "0.16.0 beta"));
    }

    #[test]
    fn notification_and_confirmation_bodies_name_both_versions() {
        let body = available_body("0.15.0", "0.16.0");
        assert!(body.contains("0.16.0"), "{body}");
        assert!(body.contains("0.15.0"), "{body}");
        let up = up_to_date_body("0.15.0");
        assert!(up.contains("up to date"), "{up}");
        assert!(up.contains("0.15.0"), "{up}");
        let confirm = update_confirm_body("0.15.0", "0.16.0");
        assert!(confirm.contains("0.15.0 → 0.16.0"), "{confirm}");
        assert!(confirm.contains("kotlin.bat"), "{confirm}");
        assert!(confirm.contains("kotlin"), "{confirm}");
        assert!(confirm.contains("git"), "{confirm}");
        assert!(confirm.contains("Cancel"), "{confirm}");
        let failed = check_failed_body("HTTP 503");
        assert!(failed.contains("CLI update check failed"), "{failed}");
        assert!(failed.contains("HTTP 503"), "{failed}");
        assert!(failed.contains("try again"), "{failed}");
    }

    #[test]
    fn status_item_transitions_between_neutral_and_update() {
        let neutral = status_item_for(Some("0.15.0"), None);
        assert_eq!(neutral.text, "CLI 0.15.0");
        assert_eq!(neutral.command.as_deref(), Some(COMMAND_CHECK_ID));
        assert!(neutral.tooltip.unwrap_or_default().contains("0.15.0"));

        let update = status_item_for(Some("0.15.0"), Some("0.16.0"));
        assert_eq!(update.text, "⚠ 0.16.0");
        assert_eq!(update.command.as_deref(), Some(COMMAND_CHECK_ID));
        let tip = update.tooltip.unwrap_or_default();
        assert!(tip.contains("0.15.0") && tip.contains("0.16.0"), "{tip}");

        let current = status_item_for(Some("0.16.0"), Some("0.16.0"));
        assert_eq!(current.text, "CLI 0.16.0");
        let unknown = status_item_for(None, None);
        assert_eq!(unknown.text, STATUS_NEUTRAL_TEXT);
        assert_eq!(unknown.command.as_deref(), Some(COMMAND_CHECK_ID));
    }

    #[test]
    fn project_arg_round_trips() {
        assert_eq!(
            encode_project_arg("/proj/"),
            "project:/proj",
            "trailing slash normalized"
        );
        assert_eq!(parse_project_arg("project:/proj"), Some("/proj".into()));
        assert_eq!(
            parse_project_arg("project:C:\\work\\proj"),
            Some("C:/work/proj".into())
        );
        assert_eq!(parse_project_arg("project:"), None);
        assert_eq!(parse_project_arg("other:/proj"), None);
        assert_eq!(parse_project_arg("project:/a\nb"), None);
    }

    #[test]
    fn auto_check_uses_wrapper_pin_and_notifies_with_two_action_buttons() {
        let sha = test_sha();
        let mock = wrapper_mock("0.16.0", &sha);
        let project = mock.invocation().project().expect("project");
        let mut state = NotifyState::default();
        auto_check_project(&project, &mut state);

        let item = mock
            .status_items()
            .get(STATUS_ITEM_ID)
            .expect("status item updated")
            .clone();
        assert_eq!(item.text, "⚠ 0.16.0");
        assert_eq!(item.command.as_deref(), Some(COMMAND_CHECK_ID));

        let notes = mock.project_notifications();
        assert_eq!(notes.len(), 1, "auto check notifies once");
        let (root, action_note) = &notes[0];
        assert_eq!(root, "/proj");
        assert_eq!(action_note.notification.level, NotificationLevel::Info);
        assert!(
            action_note.notification.body.contains("0.16.0")
                && action_note.notification.body.contains("0.15.0"),
            "{}",
            action_note.notification.body
        );
        assert_eq!(action_note.actions.len(), 2);
        assert_eq!(action_note.actions[0].label, "Open release");
        assert_eq!(action_note.actions[0].command, COMMAND_CHECK_ID);
        assert_eq!(
            action_note.actions[0].argument.as_deref(),
            Some(OPEN_RELEASE_ARG)
        );
        assert_eq!(action_note.actions[1].label, "Update wrapper");
        assert_eq!(action_note.actions[1].command, COMMAND_UPDATE_WRAPPER_ID);
        assert_eq!(
            action_note.actions[1].argument.as_deref(),
            Some("project:/proj")
        );
        // Only the metadata GET is needed for the check (no sha fetch).
        let requests = mock.requests();
        assert_eq!(requests.len(), 1, "metadata only: {requests:?}");
        assert_eq!(requests[0].url, META_URL);

        // Second automatic check in the same process is deduped.
        auto_check_project(&project, &mut state);
        assert_eq!(mock.project_notifications().len(), 1);
        assert_eq!(mock.requests().len(), 1, "cached version makes no request");
    }

    #[test]
    fn auto_check_is_silent_when_up_to_date() {
        let sha = test_sha();
        let mock = wrapper_mock("0.15.0", &sha);
        let project = mock.invocation().project().expect("project");
        let mut state = NotifyState::default();
        auto_check_project(&project, &mut state);
        assert!(mock.project_notifications().is_empty());
        assert_eq!(
            mock.status_items()
                .get(STATUS_ITEM_ID)
                .map(|i| i.text.as_str()),
            Some("CLI 0.15.0")
        );
    }

    #[test]
    fn auto_check_failure_notifies_once_and_resets_after_success() {
        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "storage",
            "net:cache-redirector.jetbrains.com",
        ]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/kotlin.bat", crate::wrapper::WRAPPER_BAT_TEXT);
        let offline = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let flag = offline.clone();
        mock.on_fetch(move |req: &openidea_plugin::HttpRequest| {
            if flag.load(std::sync::atomic::Ordering::SeqCst) {
                return Err(openidea_plugin::Error::Failed("offline".into()));
            }
            if req.url == META_URL {
                Ok(HttpResponse {
                    status: 200,
                    headers: Vec::new(),
                    body: meta_with(&["0.15.0"]).into_bytes(),
                })
            } else {
                Err(openidea_plugin::Error::Failed("unexpected request".into()))
            }
        });
        wrappernet::reset_session_cache();
        completion::reset_cli_version_cache();
        let project = mock.invocation().project().expect("project");
        let mut state = NotifyState::default();

        auto_check_project(&project, &mut state);
        let notes = mock.project_notifications();
        assert_eq!(notes.len(), 1, "first failure notifies");
        assert_eq!(notes[0].1.notification.level, NotificationLevel::Warning);
        let body = &notes[0].1.notification.body;
        assert!(body.contains("CLI update check failed"), "{body}");
        assert!(body.contains("offline"), "{body}");
        assert!(body.to_lowercase().contains("try again"), "{body}");
        assert_eq!(
            mock.status_items()
                .get(STATUS_ITEM_ID)
                .map(|i| i.text.as_str()),
            Some("CLI 0.15.0")
        );

        auto_check_project(&project, &mut state);
        assert_eq!(
            mock.project_notifications().len(),
            1,
            "consecutive failures are deduped"
        );

        offline.store(false, std::sync::atomic::Ordering::SeqCst);
        auto_check_project(&project, &mut state);
        assert_eq!(
            mock.project_notifications().len(),
            1,
            "a successful up-to-date check stays silent"
        );

        // Expire the storage cache so the next call hits the network again.
        wrappernet::put_cached_version_for_test("0.15.0", 0);
        offline.store(true, std::sync::atomic::Ordering::SeqCst);
        auto_check_project(&project, &mut state);
        assert_eq!(
            mock.project_notifications().len(),
            2,
            "failure after a success notifies again"
        );
        assert!(
            mock.project_notifications()[1]
                .1
                .notification
                .body
                .contains("offline")
        );
    }

    #[test]
    fn manual_check_forces_refresh_bypassing_ttl_and_records_notification() {
        let sha = test_sha();
        // Fresh cache says 0.15.0; the network now has 0.16.0.
        let mock = wrapper_mock("0.16.0", &sha);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        wrappernet::put_cached_version_for_test("0.15.0", now);
        let mut state = NotifyState::default();
        let result = check_command(&mock.invocation(), None, &mut state).expect("command ok");
        assert!(
            result.as_deref().unwrap_or("").contains("0.16.0"),
            "{result:?}"
        );
        assert!(
            mock.requests().iter().any(|r| r.url == META_URL),
            "forced refresh hits metadata despite fresh cache"
        );
        assert_eq!(
            mock.status_items()
                .get(STATUS_ITEM_ID)
                .map(|i| i.text.as_str()),
            Some("⚠ 0.16.0")
        );
        let notes = mock.project_notifications();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].1.actions.len(), 2);
        // The manual reminder suppresses a later automatic one.
        let project = mock.invocation().project().expect("project");
        auto_check_project(&project, &mut state);
        assert_eq!(mock.project_notifications().len(), 1);
    }

    #[test]
    fn manual_check_notifies_up_to_date_and_every_failure_with_reason() {
        let sha = test_sha();
        let mock = wrapper_mock("0.15.0", &sha);
        let mut state = NotifyState::default();
        let result = check_command(&mock.invocation(), None, &mut state).expect("command ok");
        assert_eq!(
            result.as_deref(),
            Some("Kotlin Toolchain CLI is up to date (0.15.0).")
        );
        assert_eq!(
            mock.status_items()
                .get(STATUS_ITEM_ID)
                .map(|i| i.text.as_str()),
            Some("CLI 0.15.0")
        );
        let notes = mock.project_notifications();
        assert_eq!(notes.len(), 1);
        assert!(notes[0].1.actions.is_empty());

        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "storage",
            "net:cache-redirector.jetbrains.com",
        ]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/kotlin.bat", crate::wrapper::WRAPPER_BAT_TEXT);
        mock.on_fetch(|_req| Err(openidea_plugin::Error::Failed("offline".into())));
        wrappernet::reset_session_cache();
        completion::reset_cli_version_cache();
        let mut state = NotifyState::default();
        let result = check_command(&mock.invocation(), None, &mut state).expect("command ok");
        let body = result.expect("failure message");
        assert!(body.contains("CLI update check failed"), "{body}");
        assert!(body.contains("offline"), "{body}");
        assert!(body.to_lowercase().contains("try again"), "{body}");
        let notes = mock.project_notifications();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].1.notification.level, NotificationLevel::Warning);
        assert_eq!(notes[0].1.notification.body, body);
        // Every manual failure notifies (no dedupe on the manual channel).
        check_command(&mock.invocation(), None, &mut state).expect("command ok");
        assert_eq!(mock.project_notifications().len(), 2);
    }

    #[test]
    fn open_release_argument_opens_the_github_releases_page_without_a_project() {
        let mock = MockHost::install();
        let result = check_command(
            &mock.invocation(),
            Some(OPEN_RELEASE_ARG),
            &mut NotifyState::default(),
        )
        .expect("command ok");
        assert!(result.is_some());
        assert_eq!(mock.opened_urls(), vec![RELEASE_URL.to_string()]);
        assert_eq!(
            RELEASE_URL,
            "https://github.com/JetBrains/kotlin-toolchain/releases"
        );
    }

    #[test]
    fn update_wrapper_writes_stamped_scripts_with_crlf_lf_and_pins_after_confirm() {
        let sha = test_sha();
        let mock = wrapper_mock("0.16.0", &sha);
        mock.answer_next_prompt(Some(&["ok"]));
        let result = update_wrapper_command(&mock.invocation(), Some("project:/proj"))
            .expect("command ok")
            .expect("message");
        assert!(
            result.contains("0.16.0") && result.contains("0.15.0"),
            "{result}"
        );
        let project = mock.invocation().project().expect("project");
        let bat = project.read_file("/proj/kotlin.bat").expect("read bat");
        let sh = project.read_file("/proj/kotlin").expect("read sh");
        assert!(bat.contains("set kotlin_cli_version=0.16.0"));
        assert!(bat.contains(&format!("set kotlin_cli_sha256={sha}")));
        assert!(bat.contains("\r\n"), "bat keeps CRLF");
        assert!(!bat.replace("\r\n", "").contains('\n'), "no bare LF in bat");
        assert!(sh.contains("\nkotlin_cli_version=0.16.0"));
        assert!(sh.contains(&format!("kotlin_cli_sha256={sha}")));
        assert!(!sh.contains('\r'), "sh keeps LF");
        assert!(
            bat.contains("KOTLIN_CLI_DOWNLOAD_ROOT") && sh.contains("KOTLIN_CLI_DOWNLOAD_ROOT"),
            "bootstrap body intact"
        );
        assert_eq!(
            mock.status_items()
                .get(STATUS_ITEM_ID)
                .map(|i| i.text.as_str()),
            Some("CLI 0.16.0")
        );
        let notes = mock.project_notifications();
        assert_eq!(notes.len(), 1, "success feedback");
        assert!(notes[0].1.notification.body.contains("updated to 0.16.0"));
    }

    #[test]
    fn update_wrapper_cancel_leaves_both_scripts_unchanged() {
        let sha = test_sha();
        let mock = wrapper_mock("0.16.0", &sha);
        // Unscripted prompt -> confirm dismissed (false).
        let result =
            update_wrapper_command(&mock.invocation(), Some("project:/proj")).expect("command ok");
        assert!(result.is_none());
        let project = mock.invocation().project().expect("project");
        assert_eq!(
            project.read_file("/proj/kotlin.bat").expect("read bat"),
            crate::wrapper::WRAPPER_BAT_TEXT
        );
        assert_eq!(
            project.read_file("/proj/kotlin").expect("read sh"),
            crate::wrapper::WRAPPER_SH_TEXT
        );
        assert!(mock.project_notifications().is_empty());
        assert!(mock.status_items().is_empty());
    }

    #[test]
    fn update_wrapper_refuses_to_overwrite_non_wrapper_files() {
        let sha = test_sha();
        let mock = wrapper_mock("0.16.0", &sha);
        mock.add_file("/proj/kotlin.bat", "@echo off\r\necho user script\r\n");
        let result =
            update_wrapper_command(&mock.invocation(), Some("project:/proj")).expect("command ok");
        assert!(result.is_none());
        let project = mock.invocation().project().expect("project");
        assert_eq!(
            project.read_file("/proj/kotlin.bat").expect("read"),
            "@echo off\r\necho user script\r\n"
        );
        assert_eq!(
            project.read_file("/proj/kotlin").expect("read"),
            crate::wrapper::WRAPPER_SH_TEXT
        );
        let notes = mock.project_notifications();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].1.notification.level, NotificationLevel::Warning);
    }

    #[test]
    fn update_wrapper_failure_notifies_with_reason_and_writes_nothing() {
        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "storage",
            "net:cache-redirector.jetbrains.com",
        ]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/kotlin.bat", crate::wrapper::WRAPPER_BAT_TEXT);
        mock.add_file("/proj/kotlin", crate::wrapper::WRAPPER_SH_TEXT);
        mock.on_fetch(|_req| Err(openidea_plugin::Error::Failed("offline".into())));
        wrappernet::reset_session_cache();
        completion::reset_cli_version_cache();
        let result =
            update_wrapper_command(&mock.invocation(), Some("project:/proj")).expect("command ok");
        assert!(result.is_none());
        let project = mock.invocation().project().expect("project");
        assert_eq!(
            project.read_file("/proj/kotlin.bat").expect("read bat"),
            crate::wrapper::WRAPPER_BAT_TEXT
        );
        assert_eq!(
            project.read_file("/proj/kotlin").expect("read sh"),
            crate::wrapper::WRAPPER_SH_TEXT
        );
        let notes = mock.project_notifications();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].1.notification.level, NotificationLevel::Warning);
        let body = &notes[0].1.notification.body;
        assert!(body.contains("CLI update check failed"), "{body}");
        assert!(body.contains("offline"), "{body}");
        assert!(body.to_lowercase().contains("try again"), "{body}");
    }

    #[test]
    fn update_wrapper_without_update_notifies_and_writes_nothing() {
        let sha = test_sha();
        let mock = wrapper_mock("0.15.0", &sha);
        let result =
            update_wrapper_command(&mock.invocation(), Some("project:/proj")).expect("command ok");
        assert_eq!(
            result.as_deref(),
            Some("Kotlin Toolchain CLI is up to date (0.15.0).")
        );
        assert_eq!(
            mock.status_items()
                .get(STATUS_ITEM_ID)
                .map(|i| i.text.as_str()),
            Some("CLI 0.15.0")
        );
    }

    #[test]
    fn file_open_event_arms_cli_update_timer_and_runs_auto_check_once() {
        let sha = test_sha();
        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "storage",
            "events",
            "net:cache-redirector.jetbrains.com",
        ]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.add_file("/proj/app/module.yaml", "product:\n  type: lib\n");
        mock.add_file("/proj/kotlin.bat", crate::wrapper::WRAPPER_BAT_TEXT);
        mock.add_file("/proj/kotlin", crate::wrapper::WRAPPER_SH_TEXT);
        mock.on_fetch(mock_fetch("0.16.0", &sha));
        wrappernet::reset_session_cache();
        completion::reset_cli_version_cache();

        let mut m = crate::Main::default();
        use openidea_plugin::Plugin as _;
        let open = openidea_plugin::Event::FileOpened("/proj/app/module.yaml".into());
        m.handle_events(std::slice::from_ref(&open), &mock.invocation());
        assert_eq!(
            mock.timers().get(CLI_UPDATE_TIMER_ID),
            Some(&CLI_OPEN_DELAY_MS)
        );
        let ev = mock.fire_timer(CLI_UPDATE_TIMER_ID).expect("timer fired");
        m.handle_events(std::slice::from_ref(&ev), &mock.invocation());

        assert_eq!(
            mock.status_items()
                .get(STATUS_ITEM_ID)
                .map(|i| i.text.as_str()),
            Some("⚠ 0.16.0")
        );
        let notes = mock.project_notifications();
        assert_eq!(notes.len(), 1, "auto check notifies once");
        assert_eq!(notes[0].1.actions.len(), 2);

        // Reopening in the same process does not re-arm the CLI check.
        m.handle_events(std::slice::from_ref(&open), &mock.invocation());
        assert!(!mock.timers().contains_key(CLI_UPDATE_TIMER_ID));
        assert_eq!(mock.project_notifications().len(), 1);
    }

    #[test]
    fn manifest_declares_cli_status_item_commands_and_keeps_permissions() {
        let manifest = include_str!("../plugin.toml");
        assert!(
            manifest.contains("id = \"kotlin-toolchain.cli\""),
            "CLI status bar item declared"
        );
        assert!(manifest.contains("command = \"kt-check-cli-update\""));
        assert!(manifest.contains("id = \"kt-check-cli-update\""));
        assert!(manifest.contains("id = \"kt-update-wrapper\""));
        assert!(
            manifest.contains("title = \"Kotlin Toolchain: Check CLI Update\""),
            "manual check command title"
        );
        assert!(
            manifest.contains("title = \"Kotlin Toolchain: Update Wrapper Scripts\""),
            "update wrapper command title"
        );
        let optional_line = manifest
            .lines()
            .find(|line| line.trim_start().starts_with("optional = ["))
            .expect("manifest declares optional capabilities");
        for cap in [
            "net:cache-redirector.jetbrains.com",
            "net:artifacts-caching-proxy.aws.intellij.net",
        ] {
            assert!(
                optional_line.contains(cap),
                "optional capabilities must contain {cap}: {optional_line}"
            );
        }
        assert!(
            optional_line.contains(
                "net:cache-redirector.jetbrains.com\", \"net:artifacts-caching-proxy.aws.intellij.net\""
            ),
            "mirror grant and its redirect target are declared side by side"
        );
        assert!(
            !manifest.contains("net:api.github.com"),
            "no new network permission is needed (open-url needs none)"
        );
        assert_eq!(
            manifest
                .lines()
                .filter(|line| line.starts_with("[[contributes.statusBar]]"))
                .count(),
            2,
            "dependencies + CLI status bar items"
        );
    }
}
