//! Batch 9: Kotlin Toolchain tools for the IDE's built-in MCP server
//! (`[[contributes.mcpTools]]` + the `mcp-provider.call` export, host API 1.4).
//!
//! Safe subset only: eight read-only tools (`structure`, `dependencies`, `tasks`,
//! `checks`, `commands`, `outdated`, `diagnostics`, `versions`) and four
//! execution tools (`build`, `test`, `check`, `task`). No tool writes, deletes
//! or upgrades files, and `task` only runs task names on the measured
//! build/test allowlist (registry #1145). The `checks` and `commands` tools
//! only LIST the project's checks and custom commands; they never run them.
//!
//! Host contract (crates/ide-host/src/plugins/mcp.rs, src/mcp/mod.rs, SDK
//! docs/en/plugins/guides/mcp.mdx):
//! - arguments are JSON text already checked against the tool's input schema;
//!   results are plain text (at most 4 MiB);
//! - the call runs in the plugin's own instance with its own capability
//!   grants, fuel and a 5-second command budget;
//! - `host::begin_task` raises that budget to 60 s, and `Task::report` /
//!   `Task::is_cancelled` renew the 60 s window, so long commands stream in a
//!   loop with these calls;
//! - an MCP client cancellation is a soft cancel token followed by a 50 ms
//!   grace period, then an instance trap: `child.wait` / `run_process` observe
//!   the token and return `Error::Cancelled`, which the loop maps to killing
//!   the child and returning `Error::Cancelled` at once;
//! - `readOnly = false` tools are hidden and uncallable in Restricted Mode;
//!   `destructive = true` calls ask for the project window's confirmation
//!   before the plugin runs (module prompt is unavailable inside an MCP call).

use crate::cli;
use crate::cliupdate;
use crate::completion;
use crate::depview::DepQuery;
use crate::model::{self, ProductKind, ToolchainProject};
use openidea_plugin::host;
use openidea_plugin::host::ProcessOptions;
use openidea_plugin::{Error, Invocation, McpProvider, Project};
use serde_json::{Map, Value};
use std::time::{Duration, Instant};

/// Local tool names declared in `plugin.toml` (used in error hints and tests).
pub const TOOL_NAMES: [&str; 12] = [
    "structure",
    "dependencies",
    "tasks",
    "checks",
    "commands",
    "outdated",
    "diagnostics",
    "build",
    "test",
    "check",
    "task",
    "versions",
];

/// Output lines kept in the `build` / `test` / `task` result tail.
const TAIL_LINES: usize = 50;
/// Bytes kept per output stream while streaming (we only report the tail).
const MAX_CAPTURE_BYTES: usize = 256 * 1024;
/// Wait between output reads; every loop step renews the 60 s task budget.
const POLL_MS: u32 = 500;
/// Hard wall-clock bound for one `build` / `test` / `task` run.
const LONG_TASK_TIMEOUT: Duration = Duration::from_secs(30 * 60);
const LONG_TASK_TIMEOUT_LABEL: &str = "30 minutes";
const MAX_TASK_NAMES: usize = 16;
const MAX_TASK_NAME_BYTES: usize = 256;
/// Host capture cap per stream for `start_stream` (default is 16 MiB).
const MAX_STREAM_OUTPUT_BYTES: u32 = 32 << 20;
const MAX_FAILURE_REASON_CHARS: usize = 4000;

impl McpProvider for crate::Main {
    fn call(&mut self, tool: &str, arguments: &str, ctx: &Invocation) -> Result<String, Error> {
        call_tool(tool, arguments, ctx)
    }
}

/// Dispatches one `mcp-provider.call` (also the direct unit-test entry point).
pub(crate) fn call_tool(tool: &str, arguments: &str, ctx: &Invocation) -> Result<String, Error> {
    match tool {
        "structure" => {
            let args = parse_object(arguments, tool)?;
            check_keys(tool, &args, &[])?;
            structure(ctx)
        }
        "dependencies" => {
            let args = parse_object(arguments, tool)?;
            check_keys(tool, &args, &["module"])?;
            dependencies(ctx, &args)
        }
        "tasks" => {
            let args = parse_object(arguments, tool)?;
            check_keys(tool, &args, &[])?;
            tasks(ctx)
        }
        "outdated" => {
            let args = parse_object(arguments, tool)?;
            check_keys(tool, &args, &[])?;
            outdated(ctx)
        }
        "diagnostics" => {
            let args = parse_object(arguments, tool)?;
            check_keys(tool, &args, &[])?;
            diagnostics(ctx)
        }
        "checks" | "commands" => {
            let args = parse_object(arguments, tool)?;
            check_keys(tool, &args, &["module"])?;
            show_report(ctx, tool, &args)
        }
        "build" | "test" | "check" => {
            let args = parse_object(arguments, tool)?;
            check_keys(tool, &args, &["module"])?;
            run_build_or_test(ctx, &args, tool)
        }
        "task" => {
            let args = parse_object(arguments, tool)?;
            check_keys(tool, &args, &["tasks"])?;
            run_task(ctx, &args)
        }
        "versions" => {
            let args = parse_object(arguments, tool)?;
            check_keys(tool, &args, &[])?;
            versions(ctx)
        }
        other => Err(Error::NotFound(format!(
            "unknown tool {other:?}; available tools: {}",
            TOOL_NAMES.join(", ")
        ))),
    }
}

// ------------------------------------------------------------ arguments ----

fn parse_object(arguments: &str, tool: &str) -> Result<Map<String, Value>, Error> {
    let value: Value = serde_json::from_str(arguments)
        .map_err(|e| Error::Invalid(format!("{tool}: arguments must be a JSON object: {e}")))?;
    let Value::Object(map) = value else {
        return Err(Error::Invalid(format!(
            "{tool}: arguments must be a JSON object (for example {{}})"
        )));
    };
    Ok(map)
}

fn check_keys(tool: &str, args: &Map<String, Value>, allowed: &[&str]) -> Result<(), Error> {
    for key in args.keys() {
        // The host adds projectPath for routing and strips it again unless the
        // schema accepts it; tolerate it for direct calls too.
        if key == "projectPath" {
            continue;
        }
        if !allowed.contains(&key.as_str()) {
            let supported = if allowed.is_empty() {
                "this tool takes no arguments".to_string()
            } else {
                format!("supported arguments: {}", allowed.join(", "))
            };
            return Err(Error::Invalid(format!(
                "{tool}: unknown argument `{key}` ({supported}); see the tool's input schema."
            )));
        }
    }
    Ok(())
}

fn optional_module(tool: &str, args: &Map<String, Value>) -> Result<Option<String>, Error> {
    match args.get("module") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Err(Error::Invalid(format!(
                    "{tool}: `module` must not be empty; omit it to act on the whole project, or pass a module id from the `structure` tool."
                )));
            }
            Ok(Some(trimmed.to_string()))
        }
        Some(_) => Err(Error::Invalid(format!(
            "{tool}: `module` must be a string holding a module id from the `structure` tool."
        ))),
    }
}

/// Allowlisted build/test task names (without the leading `:<module>:`).
/// The set is measured from `kotlin show tasks` on the CLI's own project
/// templates (`jvm/app`, `jvm/lib`, `kmp/lib` with every supported platform,
/// CLI 0.15.0); anything not matching it is rejected, so launching the app
/// (`runJvm`, `runExecutableJarJvm`) and publishing/deploying cannot be
/// smuggled through under a broad build/test approval (registry #1145).
const ALLOWED_TASK_NAMES: [&str; 41] = [
    // jvm/app + jvm/lib
    "classesJvm",
    "compileJvm",
    "compileJvmTest",
    "downloadCompilerPluginsMain",
    "downloadCompilerPluginsTest",
    "executableJarJvm",
    "jarJvm",
    "javadocJarJvm",
    "mergedClassesJvm",
    "resolveDependenciesJvm",
    "resolveDependenciesJvmTest",
    "runtimeClasspathJvm",
    "runtimeClasspathJvmTest",
    "sourcesJarJvm",
    "testJvm",
    // kmp/lib common
    "assembleMetadata",
    "commonizeNativeDistribution",
    // kmp/lib jvm
    "downloadCompilerPluginsCommon",
    "downloadCompilerPluginsCommonTest",
    // kmp/lib android
    "aarAndroidDebug",
    "aarAndroidRelease",
    "bundleAndroid",
    "compileAndroidDebug",
    "compileAndroidRelease",
    "compileAndroidTestDebug",
    "compileAndroidTestRelease",
    "downloadCompilerPluginsAndroid",
    "downloadCompilerPluginsAndroidTest",
    "jarAndroidDebug",
    "jarAndroidRelease",
    "javadocJarAndroid",
    "mockablePlatformJarAndroid",
    "resolveDependenciesAndroid",
    "resolveDependenciesAndroidTest",
    "runtimeClasspathAndroidDebug",
    "runtimeClasspathAndroidRelease",
    "runtimeClasspathAndroidTestDebug",
    "runtimeClasspathAndroidTestRelease",
    "sourcesJarAndroid",
    "testAndroidDebug",
    "testAndroidRelease",
];

/// Allowlisted environment-provisioning task names (measured, prefix-matched:
/// `provideJdk<version>-auto-distributions-any` and `provideKotlin*<version>`
/// carry the compiler/JDK version in the name). These only download and cache
/// toolchain artifacts and are prerequisites of the build/test tasks above.
const ALLOWED_PROVIDE_TASK_PREFIXES: [&str; 4] = [
    "provideJdk",
    "provideKotlinCompiler",
    "provideKotlinToolchains",
    "installGradleDistribution",
];

/// True when `name` (the part after the last `:` of a possibly
/// module-qualified task name) is on the measured build/test allowlist.
fn is_allowed_task_name(name: &str) -> bool {
    if ALLOWED_TASK_NAMES.contains(&name) {
        return true;
    }
    // The provision tasks carry the compiler/JDK version in their name
    // (e.g. `provideKotlinCompilerEmbeddable2.5.0`); prefix-match them.
    ALLOWED_PROVIDE_TASK_PREFIXES
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

/// Returns the canonical task name when it hits the measured build/test
/// allowlist, or a rejection error otherwise. A module-qualified name
/// (`:<module>:<task>`) is reduced to its task part; bare names must match
/// directly. Every not-explicitly-allowlisted task is rejected, including
/// launch tasks like `:app:runJvm` and publishing tasks like `:app:publish`.
fn check_task_name(name: &str) -> Result<(), Error> {
    let task_part = name.rsplit(':').next().unwrap_or(name);
    if is_allowed_task_name(task_part) {
        return Ok(());
    }
    Err(Error::Invalid(format!(
        "task: task name \"{name}\" is not a build or test task and is rejected by this tool: it only runs the known compile/test/package tasks (compile*, test*, jar*, classes*, resolveDependencies*, sourcesJar*, javadocJar*, and the provide*/install* prerequisites), measured from `kotlin show tasks`. Launching the app (runJvm) or publishing is not supported; run the app from the IDE run configurations, and to publish run the IDE command palette command \"Kotlin Toolchain: Publish\", which asks you to confirm the target repository."
    )))
}

fn parse_tasks(args: &Map<String, Value>) -> Result<Vec<String>, Error> {
    let value = args.get("tasks").ok_or_else(|| {
        Error::Invalid(
            "task: missing required argument `tasks`: pass a non-empty array of task names from `kotlin show tasks`, for example {\"tasks\": [\":app:compileJvm\"]}."
                .into(),
        )
    })?;
    let items = value.as_array().ok_or_else(|| {
        Error::Invalid(
            "task: `tasks` must be an array of task names, for example [\":app:compileJvm\"]."
                .into(),
        )
    })?;
    if items.is_empty() {
        return Err(Error::Invalid(
            "task: `tasks` must contain at least one task name (list tasks with `kotlin show tasks`)."
                .into(),
        ));
    }
    if items.len() > MAX_TASK_NAMES {
        return Err(Error::Invalid(format!(
            "task: `tasks` accepts at most {MAX_TASK_NAMES} task names per call."
        )));
    }
    let mut names = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let raw = item.as_str().ok_or_else(|| {
            Error::Invalid(format!(
                "task: `tasks[{index}]` must be a string holding a task name."
            ))
        })?;
        let name = raw.trim();
        if name.is_empty() {
            return Err(Error::Invalid(format!(
                "task: `tasks[{index}]` must not be empty."
            )));
        }
        if name.split_whitespace().count() != 1 || name.chars().any(char::is_control) {
            return Err(Error::Invalid(format!(
                "task: `tasks[{index}]` ({raw:?}) must be a single task name without spaces; pass multiple names as separate array items."
            )));
        }
        if name.starts_with('-') {
            return Err(Error::Invalid(format!(
                "task: `tasks[{index}]` ({raw:?}) must be a task name, not an option; names starting with `-` are rejected (list tasks with `kotlin show tasks`)."
            )));
        }
        if name.len() > MAX_TASK_NAME_BYTES {
            return Err(Error::Invalid(format!(
                "task: `tasks[{index}]` is longer than {MAX_TASK_NAME_BYTES} bytes."
            )));
        }
        check_task_name(name)?;
        names.push(name.to_string());
    }
    Ok(names)
}

// -------------------------------------------------------------- project ----

struct ProjectContext {
    project: Project,
    root: String,
    model: ToolchainProject,
}

fn normalize_root(root: &str) -> String {
    let mut s = root.replace('\\', "/");
    while s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    s
}

fn project_for(ctx: &Invocation, tool: &str) -> Result<Project, Error> {
    ctx.project().ok_or_else(|| {
        Error::Failed(format!(
            "{tool}: needs an open Kotlin Toolchain project window; open the project in OpenIDEA first."
        ))
    })
}

fn read_optional(project: &Project, path: &str, tool: &str) -> Result<Option<String>, Error> {
    match project.read_file(path) {
        Ok(text) => Ok(Some(text)),
        Err(Error::NotFound(_)) => Ok(None),
        Err(Error::Denied(capability)) => Err(Error::Failed(format!(
            "{tool}: permission denied: {capability} is not granted. Grant the plugin's `{capability}` permission in Settings → Plugins → Kotlin Toolchain and try again."
        ))),
        Err(error) => Err(Error::Failed(format!(
            "{tool}: could not read {path}: {error}"
        ))),
    }
}

fn root_of(project: &Project, tool: &str) -> Result<String, Error> {
    match project.root() {
        Ok(root) => Ok(normalize_root(&root)),
        Err(Error::Denied(capability)) => Err(Error::Failed(format!(
            "{tool}: permission denied: {capability} is not granted. Grant the plugin's `{capability}` permission in Settings → Plugins → Kotlin Toolchain and try again."
        ))),
        Err(error) => Err(Error::Failed(format!(
            "{tool}: reading the project root: {error}"
        ))),
    }
}

fn load_project(ctx: &Invocation, tool: &str) -> Result<ProjectContext, Error> {
    let project = project_for(ctx, tool)?;
    let root = root_of(&project, tool)?;
    let has_project_yaml =
        read_optional(&project, &format!("{root}/project.yaml"), tool)?.is_some();
    let has_root_module_yaml = if has_project_yaml {
        false
    } else {
        read_optional(&project, &format!("{root}/module.yaml"), tool)?.is_some()
    };
    if !has_project_yaml && !has_root_module_yaml {
        return Err(Error::Failed(format!(
            "{tool}: this is not a Kotlin Toolchain project: no project.yaml or root module.yaml in {root}. Open a Kotlin Toolchain project first."
        )));
    }
    let read = |p: &str| project.read_file(&p.replace('\\', "/")).ok();
    let model = model::read_project(&root, &read);
    Ok(ProjectContext {
        project,
        root,
        model,
    })
}

fn resolve_module(context: &ProjectContext, tool: &str, requested: &str) -> Result<String, Error> {
    let trimmed = requested.trim().trim_matches('/');
    if let Some(module) = context.model.modules.iter().find(|module| {
        module.id == trimmed
            || (!module.path.is_empty() && module.path.trim_matches('/') == trimmed)
    }) {
        return Ok(module.id.clone());
    }
    let available: Vec<&str> = context
        .model
        .modules
        .iter()
        .map(|module| module.id.as_str())
        .collect();
    let available_text = if available.is_empty() {
        "this project lists no modules".to_string()
    } else {
        format!("available modules: {}", available.join(", "))
    };
    Err(Error::Invalid(format!(
        "{tool}: unknown module {requested:?} ({available_text}). Use the `structure` tool to list module ids."
    )))
}

// ------------------------------------------------------------- structure ----

fn structure(ctx: &Invocation) -> Result<String, Error> {
    let context = load_project(ctx, "structure")?;
    Ok(format_structure(&context.root, &context.model))
}

fn format_structure(root: &str, project: &ToolchainProject) -> String {
    let mut out = format!("Project: {root}\nModules: {}\n", project.modules.len());
    for module in &project.modules {
        let path = if module.path.is_empty() {
            "."
        } else {
            module.path.as_str()
        };
        let product = match &module.product {
            Some(ProductKind::JvmApp) => "jvm/app".to_string(),
            Some(ProductKind::JvmLib) => "jvm/lib".to_string(),
            Some(ProductKind::Kmp) => "kmp/lib".to_string(),
            Some(ProductKind::Other(raw)) => raw.clone(),
            None => "(none)".to_string(),
        };
        out.push_str(&format!(
            "- {}  path={}  product={}",
            module.id, path, product
        ));
        if let Some(platforms) = &module.platforms
            && !platforms.is_empty()
        {
            out.push_str(&format!("  platforms=[{}]", platforms.join(", ")));
        }
        out.push('\n');
    }
    if !project.errors.is_empty() {
        out.push_str("\nWarnings:\n");
        for error in &project.errors {
            out.push_str(&format!("- {error}\n"));
        }
    }
    out.trim_end().to_string()
}

// ---------------------------------------------------------- dependencies ----

fn dependencies(ctx: &Invocation, args: &Map<String, Value>) -> Result<String, Error> {
    let context = load_project(ctx, "dependencies")?;
    let requested = optional_module("dependencies", args)?;
    let query = match requested {
        Some(requested) => DepQuery::Module {
            id: resolve_module(&context, "dependencies", &requested)?,
        },
        None => DepQuery::All,
    };
    let cli_args = query.cli_args();
    let out = run_kotlin_readonly(
        &context,
        "dependencies",
        &cli_args,
        "Kotlin Toolchain: resolving dependencies",
    )?;
    Ok(format_dependency_output(&out.stdout, &out.stderr))
}

/// Lists the project's task-graph task names with `kotlin show tasks`
/// (`ShowTasksCommand` takes no options, `src/cli.rs`). Complements the
/// `task` tool, which only accepts names from this list.
fn tasks(ctx: &Invocation) -> Result<String, Error> {
    let context = load_project(ctx, "tasks")?;
    let cli_args = vec!["show".to_string(), "tasks".to_string()];
    let out = run_kotlin_readonly(
        &context,
        "tasks",
        &cli_args,
        "Kotlin Toolchain: listing kotlin tasks",
    )?;
    Ok(format_dependency_output(&out.stdout, &out.stderr))
}

/// Lists the checks available in the project with `kotlin show checks`
/// (`-m/--module` optional per `SHOW_REPORT_OPTIONS`, `src/cli.rs`). A
/// read-only CLI query: it reports what exists but never runs any check.
fn show_report(ctx: &Invocation, tool: &str, args: &Map<String, Value>) -> Result<String, Error> {
    let context = load_project(ctx, tool)?;
    let requested = optional_module(tool, args)?;
    let module = match requested {
        Some(requested) => Some(resolve_module(&context, tool, &requested)?),
        None => None,
    };
    let mut cli_args = vec![String::from("show"), String::from(tool)];
    if let Some(module) = &module {
        cli_args.push(String::from("-m"));
        cli_args.push(module.clone());
    }
    let title = format!("Kotlin Toolchain: listing kotlin {tool}");
    let out = run_kotlin_readonly(&context, tool, &cli_args, &title)?;
    Ok(format_dependency_output(&out.stdout, &out.stderr))
}

/// Runs one read-only `kotlin ...` process under a task budget (the shared
/// path of the `dependencies` and `tasks` tools) and returns the raw output.
fn run_kotlin_readonly(
    context: &ProjectContext,
    tool: &str,
    cli_args: &[String],
    task_title: &str,
) -> Result<openidea_plugin::ProcessOutput, Error> {
    let command = command_line(cli_args);
    let task = host::begin_task(task_title, true);
    let running = format!("Running {command}");
    task.report(0, None, Some(&running));
    let outcome = context
        .project
        .run_process(cli::KOTLIN_PROGRAM, cli_args, None);
    let cancelled = task.is_cancelled() || matches!(&outcome, Err(Error::Cancelled));
    if cancelled {
        task.report(1, Some(1), Some("cancelled"));
        return Err(Error::Cancelled);
    }
    match outcome {
        Ok(out) => match out.status {
            Some(0) => {
                task.report(1, Some(1), Some("done"));
                Ok(out)
            }
            Some(code) => {
                task.report(1, Some(1), Some("failed"));
                Err(Error::Failed(format!(
                    "{tool}: `{command}` failed (exit code {code}): {}",
                    cli_failure_reason(&out.stdout, &out.stderr)
                )))
            }
            None => {
                task.report(1, Some(1), Some("failed"));
                Err(Error::Failed(format!(
                    "{tool}: `{command}` ended without an exit status: {}",
                    cli_failure_reason(&out.stdout, &out.stderr)
                )))
            }
        },
        Err(error) => {
            task.report(1, Some(1), Some("failed"));
            Err(process_error(tool, &command, &error))
        }
    }
}

fn format_dependency_output(stdout: &str, stderr: &str) -> String {
    let stdout = stdout.trim();
    let stderr = stderr.trim();
    let mut out = String::new();
    if !stdout.is_empty() {
        out.push_str(stdout);
    }
    if !stderr.is_empty() {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str("stderr:\n");
        out.push_str(stderr);
    }
    if out.is_empty() {
        "(kotlin show dependencies produced no output)".into()
    } else {
        out
    }
}

fn cli_failure_reason(stdout: &str, stderr: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    for text in [stdout, stderr] {
        for line in text.lines() {
            let trimmed = line.trim_end();
            if !trimmed.trim().is_empty() {
                lines.push(trimmed);
            }
        }
    }
    if lines.is_empty() {
        return "(no output)".into();
    }
    let start = lines.len().saturating_sub(20);
    let mut reason = String::new();
    if start > 0 {
        reason.push_str(&format!("({start} earlier lines omitted)\n"));
    }
    reason.push_str(&lines[start..].join("\n"));
    clip_chars(&reason, MAX_FAILURE_REASON_CHARS)
}

fn clip_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars).collect();
    out.push_str("\n... (truncated)");
    out
}

fn process_error(tool: &str, command: &str, error: &Error) -> Error {
    match error {
        Error::Cancelled => Error::Cancelled,
        Error::Denied(capability) => Error::Failed(format!(
            "{tool}: could not start `{command}`: permission denied: {capability} is not granted. Grant the plugin's `{capability}` permission in Settings → Plugins → Kotlin Toolchain, then retry."
        )),
        other => Error::Failed(format!(
            "{tool}: could not run `{command}`: {other}. Check that the Kotlin Toolchain CLI (`kotlin`) is installed and on PATH, and that the plugin's `process:kotlin` permission is granted."
        )),
    }
}

// ------------------------------------------------------ build/test/task ----

fn build_command_args(module: Option<&str>) -> Vec<String> {
    let mut args = vec!["build".to_string()];
    if let Some(module) = module {
        args.push("-m".to_string());
        args.push(module.to_string());
    }
    args
}

fn test_command_args(module: Option<&str>) -> Vec<String> {
    let mut args = vec!["test".to_string()];
    if let Some(module) = module {
        // `kotlin test -m <module>` is `--include-module` (official TestCommand).
        args.push("-m".to_string());
        args.push(module.to_string());
    }
    args
}

fn check_command_args(module: Option<&str>) -> Vec<String> {
    let mut args = vec!["check".to_string()];
    if let Some(module) = module {
        // `kotlin check -m <module>` is `--module` (official CheckCommand).
        args.push("-m".to_string());
        args.push(module.to_string());
    }
    args
}

fn task_command_args(tasks: &[String]) -> Vec<String> {
    let mut args = vec!["task".to_string()];
    args.extend(tasks.iter().cloned());
    args
}

fn command_line(args: &[String]) -> String {
    let mut out = String::from(cli::KOTLIN_PROGRAM);
    for arg in args {
        out.push(' ');
        out.push_str(arg);
    }
    out
}

fn run_build_or_test(
    ctx: &Invocation,
    args: &Map<String, Value>,
    tool: &str,
) -> Result<String, Error> {
    let context = load_project(ctx, tool)?;
    let requested = optional_module(tool, args)?;
    let module = match requested {
        Some(requested) => Some(resolve_module(&context, tool, &requested)?),
        None => None,
    };
    let cli_args = match tool {
        "build" => build_command_args(module.as_deref()),
        "test" => test_command_args(module.as_deref()),
        _ => check_command_args(module.as_deref()),
    };
    let task_title = format!("Kotlin Toolchain: running kotlin {tool}");
    run_kotlin_stream(&context, tool, &cli_args, &task_title)
}

fn run_task(ctx: &Invocation, args: &Map<String, Value>) -> Result<String, Error> {
    let context = load_project(ctx, "task")?;
    let tasks = parse_tasks(args)?;
    let cli_args = task_command_args(&tasks);
    run_kotlin_stream(
        &context,
        "task",
        &cli_args,
        "Kotlin Toolchain: running kotlin task",
    )
}

struct TailBuffer {
    text: String,
    truncated: bool,
}

impl TailBuffer {
    fn new() -> Self {
        Self {
            text: String::new(),
            truncated: false,
        }
    }

    fn push(&mut self, chunk: &str) {
        if chunk.is_empty() {
            return;
        }
        self.text.push_str(chunk);
        if self.text.len() > MAX_CAPTURE_BYTES {
            self.truncated = true;
            let mut cut = self.text.len() - MAX_CAPTURE_BYTES;
            while cut < self.text.len() && !self.text.is_char_boundary(cut) {
                cut += 1;
            }
            self.text.drain(..cut);
        }
    }
}

fn tail_section(label: &str, buffer: &TailBuffer) -> Option<String> {
    let trimmed = buffer.text.trim_end();
    if trimmed.trim().is_empty() {
        return None;
    }
    let lines: Vec<&str> = trimmed.lines().collect();
    let start = lines.len().saturating_sub(TAIL_LINES);
    let shown = lines.len() - start;
    let mut out = if buffer.truncated {
        format!("{label} (last {shown} lines; earlier output was omitted):\n")
    } else if lines.len() > TAIL_LINES {
        format!("{label} (last {shown} of {} lines):\n", lines.len())
    } else {
        format!("{label}:\n")
    };
    out.push_str(&lines[start..].join("\n"));
    Some(out)
}

fn format_run_output(
    command: &str,
    code: i32,
    elapsed: Duration,
    stdout: &TailBuffer,
    stderr: &TailBuffer,
) -> String {
    let mut out = format!(
        "exit code: {code}\nelapsed: {:.1}s\ncommand: {command}",
        elapsed.as_secs_f64()
    );
    let stdout_section = tail_section("stdout", stdout);
    let stderr_section = tail_section("stderr", stderr);
    if stdout_section.is_none() && stderr_section.is_none() {
        out.push_str("\n\n(no output)");
        return out;
    }
    for section in [stdout_section, stderr_section].into_iter().flatten() {
        out.push_str("\n\n");
        out.push_str(&section);
    }
    out
}

fn run_kotlin_stream(
    context: &ProjectContext,
    tool: &str,
    cli_args: &[String],
    task_title: &str,
) -> Result<String, Error> {
    let command = command_line(cli_args);
    let arg_refs: Vec<&str> = cli_args.iter().map(String::as_str).collect();
    let cmd = cli::kotlin_host_command(&arg_refs);
    let task = host::begin_task(task_title, true);
    let running = format!("Running {command}");
    task.report(0, None, Some(&running));
    let child = match host::start_stream(
        &cmd,
        Some(&context.project),
        Some(ProcessOptions {
            max_output_bytes: Some(MAX_STREAM_OUTPUT_BYTES),
            buffer_bytes: None,
        }),
    ) {
        Ok(child) => child,
        Err(error) => {
            task.report(1, Some(1), Some("failed"));
            return Err(process_error(tool, &command, &error));
        }
    };
    let started = Instant::now();
    let mut stdout = TailBuffer::new();
    let mut stderr = TailBuffer::new();
    let mut exit_code: Option<i32> = None;
    let mut cancelled = false;
    let mut timed_out = false;
    let mut read_error: Option<String> = None;
    loop {
        if task.is_cancelled() {
            let _ = child.kill();
            cancelled = true;
            break;
        }
        if started.elapsed() >= LONG_TASK_TIMEOUT {
            let _ = child.kill();
            timed_out = true;
            break;
        }
        match child.wait(POLL_MS) {
            Ok(chunk) => {
                stdout.push(&chunk.stdout);
                stderr.push(&chunk.stderr);
                if let Some(code) = chunk.status {
                    if task.is_cancelled() {
                        let _ = child.kill();
                        cancelled = true;
                    } else {
                        exit_code = Some(code);
                    }
                    break;
                }
            }
            Err(Error::Cancelled) => {
                let _ = child.kill();
                cancelled = true;
                break;
            }
            Err(error) => {
                let _ = child.kill();
                if task.is_cancelled() {
                    cancelled = true;
                } else {
                    read_error = Some(error.to_string());
                }
                break;
            }
        }
        // Reporting also renews the host's 60 s task budget for this call.
        task.report(0, None, Some(&running));
    }
    let elapsed = started.elapsed();
    if cancelled {
        task.report(1, Some(1), Some("cancelled"));
        return Err(Error::Cancelled);
    }
    if timed_out {
        task.report(1, Some(1), Some("timed out"));
        return Err(Error::Failed(format!(
            "{tool}: `{command}` was still running after {LONG_TASK_TIMEOUT_LABEL} and was stopped. Re-run the tool to try again, or run the command in a terminal."
        )));
    }
    if let Some(reason) = read_error {
        task.report(1, Some(1), Some("failed"));
        return Err(Error::Failed(format!(
            "{tool}: could not read the output of `{command}`: {reason}. The command was stopped."
        )));
    }
    let Some(code) = exit_code else {
        task.report(1, Some(1), Some("failed"));
        return Err(Error::Failed(format!(
            "{tool}: `{command}` ended without an exit status."
        )));
    };
    task.report(1, Some(1), Some(if code == 0 { "done" } else { "failed" }));
    Ok(format_run_output(&command, code, elapsed, &stdout, &stderr))
}

// -------------------------------------------------------------- versions ----

fn versions(ctx: &Invocation) -> Result<String, Error> {
    let project = project_for(ctx, "versions")?;
    let root = root_of(&project, "versions")?;
    let read = |p: &str| project.read_file(&p.replace('\\', "/")).ok();
    let current = cliupdate::format_version(completion::cli_version_for(&root, &read));
    let latest = cliupdate::auto_latest();
    Ok(format_versions(&current, latest))
}

fn format_versions(current: &str, latest: Result<String, String>) -> String {
    match latest {
        Ok(latest) => {
            let update = if cliupdate::update_available(current, &latest) {
                "yes"
            } else {
                "no"
            };
            format!("current: {current}\nlatest: {latest}\nupdate_available: {update}")
        }
        Err(reason) => format!(
            "current: {current}\nlatest: unavailable\nreason: {reason}\nCheck your network connection and the plugin's optional `net:cache-redirector.jetbrains.com` and `net:artifacts-caching-proxy.aws.intellij.net` permissions, then try again."
        ),
    }
}

// -------------------------------------------------------------- outdated ----

/// Reports the saved outdated-dependency check results for the *calling
/// project* only (from the per-project buckets in plugin storage). Read-only
/// by design: no network request, no storage write; a project that has never
/// been checked points at the IDE command instead of silently returning
/// nothing.
fn outdated(ctx: &Invocation) -> Result<String, Error> {
    // Needs an open project window like every other tool, but reads only the
    // plugin's saved check results (never the network, never the CLI).
    let project = project_for(ctx, "outdated")?;
    let root = root_of(&project, "outdated")?;
    let cache = crate::outdated::load_project_cache(&root).unwrap_or_default();
    Ok(format_outdated_cache(&cache))
}

fn format_outdated_cache(cache: &crate::outdated::UpdateCache) -> String {
    if cache.is_empty() {
        return "No saved outdated-dependency check results yet. Run the IDE command palette command \"Kotlin Toolchain: Check Outdated Dependencies\" first, then query again. This tool only reports saved results and never accesses the network.".into();
    }
    let newest = cache
        .values()
        .map(|info| info.checked_at_ms)
        .max()
        .unwrap_or(0);
    let mut out = format!(
        "Saved outdated-dependency check results ({} entries; newest check at {}):\n",
        cache.len(),
        format_utc_ms(newest)
    );
    for (module, info) in cache {
        let latest = info
            .latest_stable
            .as_deref()
            .unwrap_or("(no stable release)");
        out.push_str(&format!(
            "- {module} -> latest stable {latest} (checked {})\n",
            format_utc_ms(info.checked_at_ms)
        ));
    }
    out.push_str(
        "\nThese are the results saved by the IDE's outdated-dependency checks; the version your files currently use is compared by the IDE's inline hints. Run \"Kotlin Toolchain: Check Outdated Dependencies\" in the IDE to refresh the saved results. This tool never accesses the network.",
    );
    out
}

/// Formats Unix milliseconds as `YYYY-MM-DD HH:MM:SS UTC` (no host clock API).
fn format_utc_ms(millis: u64) -> String {
    let secs = (millis / 1000) as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (h, m, s) = (rem / 3_600, (rem % 3_600) / 60, rem % 60);
    // civil-from-days (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mth = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if mth <= 2 { y + 1 } else { y };
    format!("{y:04}-{mth:02}-{d:02} {h:02}:{m:02}:{s:02} UTC")
}

// ----------------------------------------------------------- diagnostics ----

/// Offline validation of `project.yaml` and every `module.yaml` (the same
/// offline rules the editor diagnostics use), reported as plain text. No CLI
/// run, no network; all file reads go through `Project::read_file`.
fn diagnostics(ctx: &Invocation) -> Result<String, Error> {
    let context = load_project(ctx, "diagnostics")?;
    // The editor provider runs the same checks under the host's diagnostics
    // budget; here one begin_task raises the 5 s MCP budget to 60 s so a
    // project with many modules does not trip the per-call deadline.
    let task = host::begin_task("Kotlin Toolchain: checking configuration files", true);
    let out = format_diagnostics(&context);
    task.report(1, Some(1), Some("done"));
    Ok(out)
}

fn format_diagnostics(context: &ProjectContext) -> String {
    let project = &context.project;
    let root = context.root.clone();
    // One memoized reader: every Project::read_file is an IPC round trip.
    let memo: std::cell::RefCell<std::collections::HashMap<String, Option<String>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    let read = move |p: &str| {
        let key = p.replace('\\', "/");
        let mut map = memo.borrow_mut();
        if let Some(hit) = map.get(&key) {
            return hit.clone();
        }
        let text = project.read_file(&key).ok();
        map.insert(key, text.clone());
        text
    };
    let mut entries: Vec<(String, openidea_plugin::Diagnostic)> = Vec::new();
    let project_text = read(&format!("{root}/project.yaml"));
    if let Some(text) = &project_text {
        if serde_yaml::from_str::<serde_yaml::Value>(text).is_err() {
            entries.push((
                "project.yaml".into(),
                openidea_plugin::Diagnostic::new(
                    Default::default(),
                    openidea_plugin::Severity::Error,
                    "invalid YAML",
                ),
            ));
        }
        let stat = |p: &str| project.stat(p).ok().map(|s| s.kind);
        for d in crate::diagnostics_check::check_project_yaml_with_context(
            text,
            Some(&root),
            Some(&stat),
            None,
        ) {
            entries.push(("project.yaml".into(), d));
        }
    }
    // Catalog entries shared by every module's context (read once).
    let catalog_entries: Vec<(String, String)> =
        project_text.as_ref().map_or_else(Vec::new, |_| {
            let mut out = Vec::new();
            for (name, extract) in [
                (
                    "catalog.yaml",
                    &crate::quickfix::catalog_gav_yaml as &dyn Fn(&str) -> Vec<(String, String)>,
                ),
                ("libs.versions.toml", &crate::quickfix::catalog_gav_toml),
            ] {
                if let Some(text) = read(&format!("{root}/{name}")) {
                    for (k, g) in extract(&text) {
                        if !out.iter().any(|(ek, _)| *ek == k) {
                            out.push((k, g));
                        }
                    }
                }
            }
            out
        });
    let project_modules: Option<Vec<String>> = project_text
        .as_ref()
        .map(|t| crate::diagnostics_check::parse_project_modules(t));
    // Check every module listed in project.yaml (even ones whose module.yaml
    // is broken, which the project model drops into warnings), and the root
    // module when there is no project.yaml.
    let module_dirs: Vec<String> = match &project_modules {
        Some(listed) => listed
            .iter()
            .map(|entry| entry.trim().trim_matches('/').to_string())
            .filter(|entry| !entry.is_empty() && !entry.contains('*') && !entry.contains('?'))
            .collect(),
        None => context
            .model
            .modules
            .iter()
            .map(|module| module.path.trim_matches('/').to_string())
            .collect(),
    };
    for rel in &module_dirs {
        let dir = if rel.is_empty() {
            root.clone()
        } else {
            format!("{}/{}", root.trim_end_matches('/'), rel)
        };
        let label = if rel.is_empty() {
            "module.yaml".to_string()
        } else {
            format!("{}/module.yaml", rel)
        };
        let Some(text) = read(&format!("{dir}/module.yaml")) else {
            entries.push((
                label.clone(),
                openidea_plugin::Diagnostic::new(
                    Default::default(),
                    openidea_plugin::Severity::Error,
                    "file is missing (the module is listed in project.yaml)",
                ),
            ));
            continue;
        };
        if serde_yaml::from_str::<serde_yaml::Value>(&text).is_err() {
            entries.push((
                label.clone(),
                openidea_plugin::Diagnostic::new(
                    Default::default(),
                    openidea_plugin::Severity::Error,
                    "invalid YAML",
                ),
            ));
            continue;
        }
        // Memoized apply-chain gates (same construction as the diagnostics
        // provider in src/lib.rs; the gates cache their own IPC reads).
        let (feature_state, compose_version) =
            crate::completion::chain_alias_gates(&text, root.clone(), dir.clone(), &read);
        let module_dir_rel = rel.to_string();
        let source_dir = dir.clone();
        let has_source = move |names: &[String]| -> bool {
            names.iter().any(|n| {
                project
                    .exists(&format!("{source_dir}/{n}"))
                    .unwrap_or(false)
            })
        };
        let ctx = crate::diagnostics_check::ModuleContext {
            catalog_entries: &catalog_entries,
            project_modules: project_modules.as_deref(),
            module_dir_rel: Some(module_dir_rel.as_str()),
            has_source_folder: Some(&has_source),
            project_root: Some(root.as_str()),
            module_dir: Some(dir.as_str()),
            read_file: Some(&read),
            stat: None,
            cli_version: None,
            find_files: None,
        };
        for d in crate::diagnostics_check::check_module_yaml_with_context(
            &text,
            &feature_state,
            &compose_version,
            Some(&ctx),
        ) {
            entries.push((label.clone(), d));
        }
    }
    if entries.is_empty() {
        return "No problems found in project.yaml or module.yaml.".into();
    }
    entries.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then(a.1.range.start.line.cmp(&b.1.range.start.line))
    });
    let mut out = format!("Found {} problem(s):\n", entries.len());
    for (label, d) in &entries {
        let code = d.code.as_deref().unwrap_or("diagnostic");
        out.push_str(&format!(
            "{label}:{}: {} {} ({code})\n",
            d.range.start.line + 1,
            severity_text(d.severity),
            d.message,
        ));
    }
    out.trim_end().to_string()
}

fn severity_text(severity: openidea_plugin::Severity) -> &'static str {
    match severity {
        openidea_plugin::Severity::Error => "error",
        openidea_plugin::Severity::Warning => "warning",
        _ => "info",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Main;
    use openidea_plugin::ProcessOutput;
    use openidea_plugin::mock::MockHost;

    const REGISTERED_PREFIX: &str = "springeye_kotlin_toolchain__";

    fn mock_project(root: &str) -> MockHost {
        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "process:kotlin",
            "storage",
            "net:cache-redirector.jetbrains.com",
            "net:artifacts-caching-proxy.aws.intellij.net",
        ]);
        mock.set_project_root(Some(root));
        mock.add_file(
            &format!("{root}/project.yaml"),
            "modules:\n  - app\n  - lib\n  - noprod\n",
        );
        mock.add_file(&format!("{root}/app/module.yaml"), "product: jvm/app\n");
        mock.add_file(
            &format!("{root}/lib/module.yaml"),
            "product:\n  type: kmp/lib\n  platforms: [jvm, android, ios]\n",
        );
        mock.add_file(
            &format!("{root}/noprod/module.yaml"),
            "dependencies:\n  - org.example:tool:2.0\n",
        );
        mock
    }

    fn call(mock: &MockHost, tool: &str, arguments: &str) -> Result<String, Error> {
        call_tool(tool, arguments, &mock.invocation())
    }

    fn tool_blocks() -> Vec<&'static str> {
        let manifest = include_str!("../plugin.toml");
        let marker = "[[contributes.mcpTools]]";
        let mut out = Vec::new();
        let mut rest = manifest;
        while let Some(pos) = rest.find(marker) {
            let body = &rest[pos + marker.len()..];
            let end = body.find("\n[[").unwrap_or(body.len());
            out.push(&body[..end]);
            rest = &body[end..];
        }
        out
    }

    fn field(block: &str, key: &str) -> String {
        let prefix = format!("{key} = ");
        block
            .lines()
            .find_map(|line| line.trim().strip_prefix(&prefix))
            .map(|value| value.trim().trim_matches('"').to_string())
            .unwrap_or_default()
    }

    #[test]
    fn manifest_declares_the_twelve_tools_flags_and_valid_schema_files() {
        let blocks = tool_blocks();
        let expected = [
            ("structure", true, false),
            ("dependencies", true, false),
            ("tasks", true, false),
            ("checks", true, false),
            ("commands", true, false),
            ("outdated", true, false),
            ("diagnostics", true, false),
            ("build", false, true),
            ("test", false, true),
            ("check", false, true),
            ("task", false, true),
            ("versions", true, false),
        ];
        assert_eq!(
            blocks.len(),
            expected.len(),
            "plugin.toml declares twelve tools"
        );
        let mut schemas = Vec::new();
        for (block, (name, read_only, destructive)) in blocks.iter().zip(expected) {
            assert_eq!(field(block, "name"), name, "{block}");
            let description = field(block, "description");
            assert!(
                !description.is_empty() && description.len() <= 4096,
                "{name}: description length"
            );
            assert_eq!(field(block, "readOnly"), read_only.to_string(), "{name}");
            assert_eq!(
                field(block, "destructive"),
                destructive.to_string(),
                "{name}"
            );
            assert!(
                !name.is_empty()
                    && name.len() <= 40
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'),
                "{name}: invalid local tool name"
            );
            assert!(
                format!("{REGISTERED_PREFIX}{name}").len() <= 64,
                "{name}: registered name too long"
            );
            let schema_path = field(block, "inputSchema");
            assert!(schema_path.starts_with("mcp/"), "{name}: {schema_path}");
            schemas.push(schema_path.clone());
            let path = format!("{}/{}", env!("CARGO_MANIFEST_DIR"), schema_path);
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
            assert!(text.len() <= 256 << 10, "{schema_path}: too large");
            let schema: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(schema["type"], "object", "{schema_path}");
            assert!(schema["properties"].is_object(), "{schema_path}");
            assert_eq!(schema["additionalProperties"], false, "{schema_path}");
            if name == "task" {
                assert_eq!(schema["required"], serde_json::json!(["tasks"]));
            } else {
                assert!(
                    schema.get("required").is_none(),
                    "{schema_path}: no required arguments"
                );
            }
        }
        assert_eq!(
            TOOL_NAMES.to_vec(),
            expected
                .iter()
                .map(|(name, _, _)| *name)
                .collect::<Vec<_>>()
        );
        let mut unique = schemas.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), schemas.len(), "each tool has its own schema");
    }

    #[test]
    fn main_exposes_the_mcp_provider_export() {
        let mock = mock_project("/proj");
        let mut main = Main::default();
        let out = McpProvider::call(&mut main, "structure", "{}", &mock.invocation()).unwrap();
        assert!(out.contains("Modules: 3"), "{out}");
    }

    #[test]
    fn call_rejects_unknown_tools_and_bad_arguments() {
        let mock = mock_project("/proj");
        let err = call(&mock, "nope", "{}").unwrap_err().to_string();
        assert!(err.contains("unknown tool"), "{err}");
        assert!(err.contains("structure"), "{err}");

        for bad in ["not json", "[]", "null", "\"text\""] {
            let err = call(&mock, "structure", bad).unwrap_err().to_string();
            assert!(
                err.contains("arguments must be a JSON object"),
                "{bad}: {err}"
            );
        }
        let err = call(&mock, "structure", r#"{"bogus":true}"#)
            .unwrap_err()
            .to_string();
        assert!(err.contains("unknown argument `bogus`"), "{err}");
        assert!(err.contains("takes no arguments"), "{err}");
        // projectPath is routed by the host and stripped; direct calls tolerate it.
        let out = call(&mock, "structure", r#"{"projectPath":"/proj"}"#).unwrap();
        assert!(out.contains("Modules: 3"), "{out}");
    }

    #[test]
    fn structure_lists_modules_products_and_platforms() {
        let mock = mock_project("/proj");
        let out = call(&mock, "structure", "{}").unwrap();
        assert!(out.contains("Project: /proj"), "{out}");
        assert!(out.contains("Modules: 3"), "{out}");
        assert!(out.contains("- app  path=app  product=jvm/app"), "{out}");
        assert!(
            out.contains("- lib  path=lib  product=kmp/lib  platforms=[jvm, android, ios]"),
            "{out}"
        );
        assert!(
            out.contains("- noprod  path=noprod  product=(none)"),
            "{out}"
        );
        assert!(!out.contains("Warnings:"), "{out}");

        // Single-module project at the root: id is the root dir name, path ".".
        let single = MockHost::install().with_capabilities(&["project.read"]);
        single.set_project_root(Some("/p/demo"));
        single.add_file("/p/demo/module.yaml", "product: jvm/lib\n");
        let out = call(&single, "structure", "{}").unwrap();
        assert!(out.contains("- demo  path=.  product=jvm/lib"), "{out}");

        // A malformed module file is collected as a warning, not dropped.
        let broken = MockHost::install().with_capabilities(&["project.read"]);
        broken.set_project_root(Some("/p/broken"));
        broken.add_file("/p/broken/project.yaml", "modules:\n  - app\n  - bad\n");
        broken.add_file("/p/broken/app/module.yaml", "product: jvm/app\n");
        broken.add_file("/p/broken/bad/module.yaml", "product: [oops\n");
        let out = call(&broken, "structure", "{}").unwrap();
        assert!(out.contains("Modules: 1"), "{out}");
        assert!(out.contains("Warnings:"), "{out}");
        assert!(out.contains("bad/module.yaml"), "{out}");
    }

    #[test]
    fn structure_rejects_non_toolchain_and_missing_projects() {
        let mock = MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/empty"));
        let err = call(&mock, "structure", "{}").unwrap_err().to_string();
        assert!(err.contains("not a Kotlin Toolchain project"), "{err}");
        mock.set_project_root(None);
        let err = call(&mock, "structure", "{}").unwrap_err().to_string();
        assert!(err.contains("project window"), "{err}");

        let no_read = MockHost::install().with_capabilities(&[]);
        no_read.set_project_root(Some("/proj"));
        let err = call(&no_read, "structure", "{}").unwrap_err().to_string();
        assert!(err.contains("permission denied"), "{err}");
        assert!(err.contains("project.read"), "{err}");
        assert!(
            err.contains("Grant the plugin's `project.read` permission"),
            "{err}"
        );
    }

    #[test]
    fn dependencies_runs_the_cli_for_one_module_and_for_all_modules() {
        let mock = mock_project("/proj");
        mock.on_process("kotlin", |args, _stdin| {
            Ok(ProcessOutput {
                status: Some(0),
                stdout: format!("tree for {}", args.join(" ")),
                stderr: String::new(),
            })
        });
        let out = call(&mock, "dependencies", r#"{"module":"lib"}"#).unwrap();
        assert!(out.contains("tree for show dependencies -m lib"), "{out}");
        let runs = mock.process_runs();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].program, "kotlin");
        assert_eq!(runs[0].args, vec!["show", "dependencies", "-m", "lib"]);
        assert_eq!(runs[0].cwd.as_deref(), Some("/proj"));
        let tasks = mock.tasks();
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].title, "Kotlin Toolchain: resolving dependencies");
        assert!(tasks[0].ended);
        assert_eq!(
            tasks[0].reports.first().unwrap().2.as_deref(),
            Some("Running kotlin show dependencies -m lib")
        );
        assert_eq!(tasks[0].reports.last().unwrap().2.as_deref(), Some("done"));

        let out = call(&mock, "dependencies", "{}").unwrap();
        assert!(
            out.contains("tree for show dependencies --all-modules"),
            "{out}"
        );
        let runs = mock.process_runs();
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[1].args, vec!["show", "dependencies", "--all-modules"]);
    }

    #[test]
    fn dependencies_validates_module_arguments_and_errors_are_actionable() {
        let mock = mock_project("/proj");
        let err = call(&mock, "dependencies", r#"{"module":"nope"}"#)
            .unwrap_err()
            .to_string();
        assert!(err.contains("unknown module \"nope\""), "{err}");
        assert!(err.contains("available modules: app, lib, noprod"), "{err}");
        assert!(err.contains("structure"), "{err}");
        assert!(mock.process_runs().is_empty());

        let err = call(&mock, "dependencies", r#"{"module":3}"#)
            .unwrap_err()
            .to_string();
        assert!(err.contains("`module` must be a string"), "{err}");
        let err = call(&mock, "dependencies", r#"{"module":"  "}"#)
            .unwrap_err()
            .to_string();
        assert!(err.contains("`module` must not be empty"), "{err}");
        assert!(mock.tasks().is_empty());
    }

    #[test]
    fn dependencies_reports_cli_failure_cancellation_and_missing_permission() {
        let mock = mock_project("/proj");
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(ProcessOutput {
                status: Some(2),
                stdout: String::new(),
                stderr: "ERROR: Couldn't find module(s) named: nope\n".into(),
            })
        });
        let err = call(&mock, "dependencies", r#"{"module":"app"}"#)
            .unwrap_err()
            .to_string();
        assert!(err.contains("failed (exit code 2)"), "{err}");
        assert!(err.contains("Couldn't find module"), "{err}");

        let cancelled = mock_project("/proj");
        cancelled.on_process("kotlin", |_args, _stdin| Err(Error::Cancelled));
        let err = call(&cancelled, "dependencies", "{}").unwrap_err();
        assert!(matches!(err, Error::Cancelled), "{err:?}");
        let task = cancelled.tasks().pop().unwrap();
        assert_eq!(task.reports.last().unwrap().2.as_deref(), Some("cancelled"));

        let denied = MockHost::install().with_capabilities(&["project.read"]);
        denied.set_project_root(Some("/proj"));
        denied.add_file("/proj/project.yaml", "modules:\n  - app\n");
        denied.add_file("/proj/app/module.yaml", "product: jvm/app\n");
        let err = call(&denied, "dependencies", "{}").unwrap_err().to_string();
        assert!(err.contains("permission denied"), "{err}");
        assert!(err.contains("process:kotlin"), "{err}");
        assert!(
            err.contains("Grant the plugin's `process:kotlin` permission"),
            "{err}"
        );
    }

    #[test]
    fn build_test_and_task_stream_report_progress_and_return_exit_code_and_tail() {
        let mock = mock_project("/proj");
        let out = call(&mock, "build", "{}").unwrap();
        assert!(out.contains("exit code: 0"), "{out}");
        assert!(out.contains("command: kotlin build"), "{out}");
        assert!(out.contains("started: kotlin"), "{out}");

        let out = call(&mock, "test", r#"{"module":"app"}"#).unwrap();
        assert!(out.contains("command: kotlin test -m app"), "{out}");

        let out = call(&mock, "task", r#"{"tasks":[":app:compileJvm","jarJvm"]}"#).unwrap();
        assert!(
            out.contains("command: kotlin task :app:compileJvm jarJvm"),
            "{out}"
        );

        let tasks = mock.tasks();
        assert_eq!(tasks.len(), 3);
        assert_eq!(tasks[0].title, "Kotlin Toolchain: running kotlin build");
        assert_eq!(tasks[1].title, "Kotlin Toolchain: running kotlin test");
        assert_eq!(tasks[2].title, "Kotlin Toolchain: running kotlin task");
        assert_eq!(
            tasks[0].reports.first().unwrap().2.as_deref(),
            Some("Running kotlin build")
        );
        assert_eq!(
            tasks[1].reports.first().unwrap().2.as_deref(),
            Some("Running kotlin test -m app")
        );
        assert_eq!(
            tasks[2].reports.first().unwrap().2.as_deref(),
            Some("Running kotlin task :app:compileJvm jarJvm")
        );
        for task in &tasks {
            assert!(task.ended, "{task:?}");
            let last = task.reports.last().unwrap();
            assert_eq!((last.0, last.1), (1, Some(1)));
            assert_eq!(last.2.as_deref(), Some("done"));
        }
    }

    #[test]
    fn build_test_and_task_validate_arguments_before_spawning() {
        let mock = mock_project("/proj");
        let many = (0..17)
            .map(|i| format!("\"t{i}\""))
            .collect::<Vec<_>>()
            .join(",");
        let many = format!("{{\"tasks\":[{many}]}}");
        let cases: Vec<(&str, &str, &str)> = vec![
            ("build", r#"{"module":42}"#, "`module` must be a string"),
            ("build", r#"{"module":""}"#, "`module` must not be empty"),
            ("build", r#"{"module":"nope"}"#, "unknown module"),
            ("test", r#"{"module":"nope"}"#, "unknown module"),
            ("check", r#"{"module":"nope"}"#, "unknown module"),
            ("check", r#"{"module":42}"#, "`module` must be a string"),
            ("check", r#"{"module":""}"#, "`module` must not be empty"),
            ("check", r#"{"bogus":true}"#, "unknown argument"),
            ("checks", r#"{"module":"nope"}"#, "unknown module"),
            ("checks", r#"{"module":42}"#, "`module` must be a string"),
            ("checks", r#"{"module":""}"#, "`module` must not be empty"),
            ("checks", r#"{"bogus":true}"#, "unknown argument"),
            ("commands", r#"{"module":"nope"}"#, "unknown module"),
            ("commands", r#"{"extra":1}"#, "unknown argument"),
            ("tasks", r#"{"extra":1}"#, "unknown argument"),
            ("outdated", r#"{"extra":1}"#, "unknown argument"),
            ("diagnostics", r#"{"extra":1}"#, "unknown argument"),
            ("build", r#"{"bogus":true}"#, "unknown argument"),
            ("task", "{}", "missing required argument `tasks`"),
            ("task", r#"{"tasks":[]}"#, "at least one task name"),
            ("task", r#"{"tasks":"x"}"#, "must be an array"),
            ("task", r#"{"tasks":[42]}"#, "must be a string"),
            ("task", r#"{"tasks":[""]}"#, "must not be empty"),
            ("task", r#"{"tasks":["a b"]}"#, "single task name"),
            ("task", r#"{"tasks":["-x"]}"#, "not an option"),
            ("task", r#"{"tasks":["ok"],"extra":1}"#, "unknown argument"),
            ("task", &many, "at most 16"),
            (
                "task",
                r#"{"tasks":[":app:runJvm"]}"#,
                "not a build or test task",
            ),
            ("task", r#"{"tasks":["clean"]}"#, "not a build or test task"),
        ];
        for (tool, args, needle) in cases {
            let err = call(&mock, tool, args).unwrap_err().to_string();
            assert!(err.contains(needle), "{tool} {args}: {err}");
        }
        assert!(
            mock.tasks().is_empty(),
            "invalid arguments never start a task"
        );
    }

    fn parse_tasks_args(names: &[&str]) -> Result<Vec<String>, Error> {
        let mut args = Map::new();
        args.insert(
            "tasks".to_string(),
            Value::Array(
                names
                    .iter()
                    .map(|name| Value::String((*name).to_string()))
                    .collect(),
            ),
        );
        parse_tasks(&args)
    }

    #[test]
    fn task_tool_rejects_launch_publish_and_unknown_task_names() {
        for name in [
            ":app:runJvm",
            "runJvm",
            ":jvm:runExecutableJarJvm",
            "runExecutableJarJvm",
            ":mod:publish",
            "publishToMavenCentral",
            ":lib:deployJs",
            ":app:PublishRelease",
            "PUBLISH",
            "DePlOy",
            ":app:PuBlIsH",
            "bundleJvmApp",
            "notARealTask",
            "clean",
        ] {
            let err = parse_tasks_args(&[name]).unwrap_err().to_string();
            assert!(err.contains(name), "{name}: {err}");
            assert!(err.contains("not a build or test task"), "{name}: {err}");
            assert!(err.contains("runJvm"), "{name}: {err}");
            assert!(err.contains("Kotlin Toolchain: Publish"), "{name}: {err}");
            assert!(err.contains("target repository"), "{name}: {err}");
        }
    }

    #[test]
    fn task_tool_allows_the_measured_build_and_test_task_names() {
        for name in [
            ":app:compileJvm",
            "compileJvm",
            ":lib:compileJvmTest",
            "testJvm",
            ":app:testJvm",
            "jarJvm",
            ":app:jarJvm",
            "classesJvm",
            "mergedClassesJvm",
            "sourcesJarJvm",
            "javadocJarJvm",
            ":app:resolveDependenciesJvm",
            "runtimeClasspathJvm",
            "downloadCompilerPluginsMain",
            "assembleMetadata",
            "commonizeNativeDistribution",
            "compileAndroidDebug",
            ":lib:compileAndroidRelease",
            "aarAndroidDebug",
            "jarAndroidRelease",
            ":lib:testAndroidDebug",
            "provideJdk25-auto-distributions-any",
            "provideKotlinToolchains2.5.0",
            "provideKotlinCompilerEmbeddable2.5.0",
            "provideKotlinCompilerRuntime",
        ] {
            let names = parse_tasks_args(&[name]).unwrap();
            assert_eq!(names, vec![name.to_string()], "{name}");
        }
    }

    #[test]
    fn task_tool_rejects_mixed_lists_with_a_disallowed_name() {
        let err = parse_tasks_args(&[":app:compileJvm", ":app:runJvm"])
            .unwrap_err()
            .to_string();
        assert!(err.contains(":app:runJvm"), "{err}");
        assert!(err.contains("not a build or test task"), "{err}");

        let mock = mock_project("/proj");
        let err = call(
            &mock,
            "task",
            r#"{"tasks":[":app:compileJvm",":app:publishToMavenCentral"]}"#,
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains(":app:publishToMavenCentral"), "{err}");
        assert!(err.contains("Kotlin Toolchain: Publish"), "{err}");
        assert!(
            mock.tasks().is_empty(),
            "a rejected task name starts no task"
        );
        assert!(
            mock.process_runs().is_empty(),
            "a rejected task name spawns no process"
        );
    }

    #[test]
    fn execution_tools_report_missing_process_permission_actionably() {
        let mock = MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/project.yaml", "modules:\n  - app\n");
        mock.add_file("/proj/app/module.yaml", "product: jvm/app\n");
        for (tool, args) in [
            ("build", "{}"),
            ("test", "{}"),
            ("task", r#"{"tasks":["compileJvm"]}"#),
        ] {
            let err = call(&mock, tool, args).unwrap_err().to_string();
            assert!(err.contains("permission denied"), "{tool}: {err}");
            assert!(err.contains("process:kotlin"), "{tool}: {err}");
            assert!(err.contains("grant"), "{tool}: {err}");
        }
        let tasks = mock.tasks();
        assert_eq!(tasks.len(), 3);
        for task in tasks {
            assert!(task.ended);
            assert_eq!(task.reports.last().unwrap().2.as_deref(), Some("failed"));
        }
    }

    #[test]
    fn cli_argument_builders_match_the_official_cli() {
        assert_eq!(build_command_args(None), vec!["build"]);
        assert_eq!(build_command_args(Some("app")), vec!["build", "-m", "app"]);
        assert_eq!(test_command_args(None), vec!["test"]);
        assert_eq!(test_command_args(Some("lib")), vec!["test", "-m", "lib"]);
        assert_eq!(check_command_args(None), vec!["check"]);
        assert_eq!(check_command_args(Some("app")), vec!["check", "-m", "app"]);
        assert_eq!(
            task_command_args(&["a".into(), "b".into()]),
            vec!["task", "a", "b"]
        );
        assert_eq!(
            DepQuery::Module { id: "app".into() }.cli_args(),
            vec!["show", "dependencies", "-m", "app"]
        );
        assert_eq!(
            DepQuery::All.cli_args(),
            vec!["show", "dependencies", "--all-modules"]
        );
    }

    #[test]
    fn tail_buffer_and_run_output_keep_the_last_fifty_lines_and_exit_code() {
        let mut stdout = TailBuffer::new();
        for i in 1..=60 {
            stdout.push(&format!("line-{i}\n"));
        }
        let text = format_run_output(
            "kotlin build",
            1,
            Duration::from_millis(1500),
            &stdout,
            &TailBuffer::new(),
        );
        assert!(text.contains("exit code: 1"), "{text}");
        assert!(text.contains("command: kotlin build"), "{text}");
        assert!(text.contains("stdout (last 50 of 60 lines):"), "{text}");
        assert!(text.contains("line-60"), "{text}");
        assert!(text.contains("line-11"), "{text}");
        assert!(!text.contains("line-10\n"), "{text}");
        assert!(!text.contains("stderr:"), "{text}");

        let empty = format_run_output(
            "kotlin test",
            0,
            Duration::from_millis(0),
            &TailBuffer::new(),
            &TailBuffer::new(),
        );
        assert!(empty.contains("(no output)"), "{empty}");

        let mut big = TailBuffer::new();
        big.push(&"x".repeat(MAX_CAPTURE_BYTES));
        big.push("tail\n");
        assert!(big.truncated);
        let text = format_run_output(
            "kotlin build",
            0,
            Duration::from_secs(1),
            &big,
            &TailBuffer::new(),
        );
        assert!(text.contains("earlier output was omitted"), "{text}");
        assert!(text.contains("tail"), "{text}");
    }

    #[test]
    fn cli_failure_reason_keeps_the_end_of_output_and_clips_long_text() {
        let stdout = (1..=30)
            .map(|i| format!("out-{i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let reason = cli_failure_reason(&stdout, "ERROR: boom\n");
        assert!(reason.contains("ERROR: boom"), "{reason}");
        assert!(reason.contains("out-30"), "{reason}");
        assert!(!reason.contains("out-1\n"), "{reason}");
        assert!(reason.contains("earlier lines omitted"), "{reason}");
        assert_eq!(cli_failure_reason("", "  \n"), "(no output)");
        let long = "y".repeat(MAX_FAILURE_REASON_CHARS + 50);
        assert!(clip_chars(&long, MAX_FAILURE_REASON_CHARS).ends_with("(truncated)"));
    }

    fn version_mock(capabilities: &[&str]) -> MockHost {
        wrappernet_reset();
        completion::reset_cli_version_cache();
        let mock = MockHost::install().with_capabilities(capabilities);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/project.yaml", "modules:\n  - app\n");
        mock.add_file("/proj/kotlin.bat", crate::wrapper::WRAPPER_BAT_TEXT);
        mock
    }

    fn wrappernet_reset() {
        crate::wrappernet::reset_session_cache();
    }

    #[test]
    fn versions_reads_current_from_the_wrapper_and_latest_from_a_fresh_cache() {
        let mock = version_mock(&["project.read", "storage"]);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        crate::wrappernet::put_cached_version_for_test("0.16.0", now);
        let out = call(&mock, "versions", "{}").unwrap();
        assert!(out.contains("current: 0.15.0"), "{out}");
        assert!(out.contains("latest: 0.16.0"), "{out}");
        assert!(out.contains("update_available: yes"), "{out}");
        assert!(
            mock.requests().is_empty(),
            "a fresh cache makes no network request"
        );
        assert!(mock.tasks().is_empty(), "a fresh cache needs no task");
    }

    #[test]
    fn versions_reports_an_unavailable_latest_with_the_reason_and_permission_hint() {
        let mock = version_mock(&["project.read", "storage"]);
        let out = call(&mock, "versions", "{}").unwrap();
        assert!(out.contains("current: 0.15.0"), "{out}");
        assert!(out.contains("latest: unavailable"), "{out}");
        assert!(out.contains("reason:"), "{out}");
        assert!(out.contains("net:cache-redirector.jetbrains.com"), "{out}");
        assert!(out.contains("not granted"), "{out}");
        assert!(
            out.contains("net:artifacts-caching-proxy.aws.intellij.net"),
            "{out}"
        );
        assert!(
            mock.requests().is_empty(),
            "a denied fetch makes no network request"
        );
        let tasks = mock.tasks();
        assert_eq!(
            tasks.len(),
            1,
            "network fallback runs in a begin_task scope"
        );
        assert!(tasks[0].ended);
    }

    #[test]
    fn versions_rejects_missing_project_and_bad_arguments() {
        let mock = MockHost::install().with_capabilities(&["project.read", "storage"]);
        mock.set_project_root(None);
        let err = call(&mock, "versions", "{}").unwrap_err().to_string();
        assert!(err.contains("project window"), "{err}");
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/project.yaml", "modules:\n  - app\n");
        let err = call(&mock, "versions", r#"{"extra":1}"#)
            .unwrap_err()
            .to_string();
        assert!(err.contains("unknown argument `extra`"), "{err}");
    }

    #[test]
    fn tasks_lists_the_task_graph_via_kotlin_show_tasks() {
        let mock = mock_project("/proj");
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(ProcessOutput {
                status: Some(0),
                stdout: ":app:compileJvm\n:app:jarJvm\n:testJvm\n".into(),
                stderr: String::new(),
            })
        });
        let out = call(&mock, "tasks", "{}").unwrap();
        assert!(out.contains(":app:compileJvm"), "{out}");
        assert!(out.contains(":app:jarJvm"), "{out}");
        let runs = mock.process_runs();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].program, "kotlin");
        assert_eq!(
            runs[0].args,
            vec![String::from("show"), String::from("tasks")]
        );
        assert_eq!(runs[0].cwd.as_deref(), Some("/proj"));
        let tasks = mock.tasks();
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].title, "Kotlin Toolchain: listing kotlin tasks");
        assert!(tasks[0].ended);
        assert_eq!(
            tasks[0].reports.first().unwrap().2.as_deref(),
            Some("Running kotlin show tasks")
        );
        assert_eq!(tasks[0].reports.last().unwrap().2.as_deref(), Some("done"));

        let failing = mock_project("/proj");
        failing.on_process("kotlin", |_args, _stdin| {
            Ok(ProcessOutput {
                status: Some(1),
                stdout: String::new(),
                stderr: "boom\n".into(),
            })
        });
        let err = call(&failing, "tasks", "{}").unwrap_err().to_string();
        assert!(
            err.contains("tasks: `kotlin show tasks` failed (exit code 1)"),
            "{err}"
        );
    }

    #[test]
    fn outdated_reads_the_saved_cache_without_network_or_writes() {
        let mock = mock_project("/proj");
        let out = call(&mock, "outdated", "{}").unwrap();
        assert!(
            out.contains("No saved outdated-dependency check results yet"),
            "{out}"
        );
        assert!(out.contains("Check Outdated Dependencies"), "{out}");

        // A global-cache entry alone (lookup channel) does NOT leak into the
        // per-project MCP channel.
        let payload = r#"{"org.example:tool": {"latest_stable": "2.5.0", "released_at_millis": null, "checked_at_ms": 1798436000000}}"#;
        openidea_plugin::host::storage::set(crate::outdated::CACHE_KEY, payload).unwrap();
        let out = call(&mock, "outdated", "{}").unwrap();
        assert!(
            out.contains("No saved outdated-dependency check results yet"),
            "global-key entries must not surface for /proj: {out}"
        );

        // A per-project bucket for /proj is what the tool reports.
        let buckets = format!(r#"{{"/proj": {payload}}}"#);
        openidea_plugin::host::storage::set(crate::outdated::PER_PROJECT_CACHE_KEY, &buckets)
            .unwrap();
        let before = mock.storage();
        let out = call(&mock, "outdated", "{}").unwrap();
        assert!(out.contains("org.example:tool"), "{out}");
        assert!(out.contains("latest stable 2.5.0"), "{out}");
        assert!(out.contains("2026-12"), "{out}");
        assert!(out.contains("never accesses the network"), "{out}");
        assert!(
            mock.requests().is_empty(),
            "the cache read makes no network request"
        );
        assert!(mock.tasks().is_empty(), "the cache read needs no task");
        assert_eq!(mock.storage(), before, "the cache read writes nothing");
    }

    /// Registry #1187 (review 6530879193): project A's saved results must not
    /// appear in project B's outdated tool output.
    #[test]
    fn outdated_scopes_results_to_the_calling_project() {
        let mock = mock_project("/p/a");
        let entry = r#"{"latest_stable": "3.0.0", "released_at_millis": null, "checked_at_ms": 1798436000000}"#;
        let buckets = format!(r#"{{"/p/a": {{"g:only-in-a": {entry}}}}}"#);
        openidea_plugin::host::storage::set(crate::outdated::PER_PROJECT_CACHE_KEY, &buckets)
            .unwrap();

        let out = call(&mock, "outdated", "{}").unwrap();
        assert!(out.contains("g:only-in-a"), "{out}");

        // Same storage environment, same mock, now acting as project B.
        mock.set_project_root(Some("/p/b"));
        let out = call(&mock, "outdated", "{}").unwrap();
        assert!(
            !out.contains("g:only-in-a"),
            "project B must not see project A's results: {out}"
        );
        assert!(
            out.contains("No saved outdated-dependency check results yet"),
            "project B gets the empty state: {out}"
        );
    }

    /// Minimal HttpClient serving one stable version per module; everything
    /// unknown answers 9.9.9.
    struct StaticVersionsClient;

    impl crate::klibs::HttpClient for StaticVersionsClient {
        fn request(
            &self,
            _method: &str,
            url: &str,
            _body: Option<&str>,
        ) -> crate::outdated::KResult<crate::klibs::RawResponse> {
            let path = url.strip_prefix(crate::klibs::API_BASE).unwrap_or(url);
            let rest = path.strip_prefix("/package/").unwrap_or(path);
            let rest = rest.strip_suffix("/versions").unwrap_or(rest);
            let latest = match rest {
                "g/only-a" => "2.0.0",
                "g/only-b" => "3.0.0",
                _ => "9.9.9",
            };
            let body = format!(
                r#"[{{"id":1,"groupId":"g","artifactId":"a","version":"{latest}","releasedAtMillis":1,"targetGroups":{{"JVM":["17"]}}}}]"#
            );
            Ok(crate::klibs::RawResponse {
                status: 200,
                body: body.into_bytes(),
            })
        }
    }

    /// Registry #1202 regression (review of registry PR #1202): both
    /// projects go through the real `check_files` scan/write path; after
    /// project B's first successful scan the MCP `outdated` tool in B reports
    /// only B's referenced modules, and A still reports only its own.
    #[test]
    fn outdated_mcp_returns_only_second_projects_scanned_dependencies() {
        let mock = mock_project("/p/a");
        // A previously checked module sits in the global cache: it is a
        // relevant cache hit for both projects' scans.
        let now: u64 = 1_700_000_000_000;
        let mut warm = crate::outdated::UpdateCache::new();
        warm.insert(
            "g:hit".into(),
            crate::outdated::UpdateInfo {
                latest_stable: Some("5.0.0".into()),
                released_at_millis: None,
                checked_at_ms: now,
            },
        );
        crate::outdated::save_cache(&warm);

        let read = |_p: &str| None;
        let client = StaticVersionsClient;
        let files_a = vec![(
            "/p/a/app/module.yaml".to_string(),
            "dependencies:\n  - g:only-a:1.0.0\n  - g:hit:1.0.0\n".to_string(),
        )];
        let summary_a =
            crate::outdated::check_files(&files_a, &client, false, true, now, &read, Some("/p/a"));
        assert!(summary_a.files_scanned > 0);
        let bucket_a = crate::outdated::load_project_cache("/p/a").expect("bucket A saved");
        assert!(bucket_a.contains_key("g:only-a"), "{bucket_a:?}");
        assert!(bucket_a.contains_key("g:hit"), "{bucket_a:?}");

        // Project B scans second: first successful scan of B.
        mock.set_project_root(Some("/p/b"));
        let files_b = vec![(
            "/p/b/app/module.yaml".to_string(),
            "dependencies:\n  - g:only-b:1.0.0\n  - g:hit:1.0.0\n".to_string(),
        )];
        let summary_b =
            crate::outdated::check_files(&files_b, &client, false, true, now, &read, Some("/p/b"));
        assert!(summary_b.files_scanned > 0);

        // The MCP tool in B reports only B's modules.
        let out_b = call(&mock, "outdated", "{}").unwrap();
        assert!(out_b.contains("g:only-b"), "{out_b}");
        assert!(
            out_b.contains("g:hit"),
            "relevant cache hit reported: {out_b}"
        );
        assert!(
            !out_b.contains("g:only-a"),
            "A's module must not leak into B's output: {out_b}"
        );
        assert!(
            !out_b.contains("2.0.0"),
            "A's fetched version must not appear in B: {out_b}"
        );

        // Switching back, A still reports only its own modules.
        mock.set_project_root(Some("/p/a"));
        let out_a = call(&mock, "outdated", "{}").unwrap();
        assert!(out_a.contains("g:only-a"), "{out_a}");
        assert!(!out_a.contains("g:only-b"), "{out_a}");

        // Storage holds exactly one bucket per project, each with its own
        // referenced modules only.
        let raw = openidea_plugin::host::storage::get(crate::outdated::PER_PROJECT_CACHE_KEY)
            .ok()
            .flatten()
            .expect("per-project key present");
        let map: crate::outdated::ProjectCacheMap = serde_json::from_str(&raw).unwrap();
        assert_eq!(map.len(), 2, "{map:?}");
        assert!(!map["/p/a"].contains_key("g:only-b"));
        assert!(!map["/p/b"].contains_key("g:only-a"));
        assert!(map["/p/b"].contains_key("g:only-b") && map["/p/b"].contains_key("g:hit"));
        assert!(
            mock.requests().is_empty(),
            "the fake client makes no host request"
        );
    }

    #[test]
    fn diagnostics_reports_offline_problems_or_a_clean_result() {
        // A clean single-module project reports nothing.
        let clean = MockHost::install().with_capabilities(&["project.read"]);
        clean.set_project_root(Some("/p/demo"));
        clean.add_file("/p/demo/module.yaml", "product: jvm/app\n");
        clean.add_dir("/p/demo/src");
        let out = call(&clean, "diagnostics", "{}").unwrap();
        assert!(out.contains("No problems found"), "{out}");
        assert_eq!(clean.tasks().len(), 1, "diagnostics runs in a task budget");

        let broken = MockHost::install().with_capabilities(&["project.read"]);
        broken.set_project_root(Some("/p/broken"));
        broken.add_file("/p/broken/project.yaml", "modules:\n  - app\n  - ghost\n");
        broken.add_file("/p/broken/app/module.yaml", "product: [oops\n");
        let out = call(&broken, "diagnostics", "{}").unwrap();
        assert!(out.contains("Found "), "{out}");
        assert!(out.contains("app/module.yaml"), "{out}");
        assert!(out.contains("invalid YAML"), "{out}");
        assert!(out.contains("ghost/module.yaml"), "{out}");
        assert!(out.contains("file is missing"), "{out}");

        let empty = MockHost::install().with_capabilities(&["project.read"]);
        empty.set_project_root(Some("/empty"));
        let err = call(&empty, "diagnostics", "{}").unwrap_err().to_string();
        assert!(err.contains("not a Kotlin Toolchain project"), "{err}");
    }

    #[test]
    fn check_runs_kotlin_check_with_optional_module() {
        let mock = mock_project("/proj");
        let out = call(&mock, "check", "{}").unwrap();
        assert!(out.contains("exit code: 0"), "{out}");
        assert!(out.contains("command: kotlin check"), "{out}");
        let out = call(&mock, "check", r#"{"module":"app"}"#).unwrap();
        assert!(out.contains("command: kotlin check -m app"), "{out}");
        let tasks = mock.tasks();
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[0].title, "Kotlin Toolchain: running kotlin check");
        for task in &tasks {
            assert!(task.ended, "{task:?}");
            assert_eq!(task.reports.last().unwrap().2.as_deref(), Some("done"));
        }
    }

    #[test]
    fn checks_and_commands_list_definitions_via_the_show_reports() {
        let mock = mock_project("/proj");
        mock.on_process("kotlin", |args, _stdin| {
            Ok(ProcessOutput {
                status: Some(0),
                stdout: format!("report for {}", args.join(" ")),
                stderr: String::new(),
            })
        });
        let out = call(&mock, "checks", "{}").unwrap();
        assert!(out.contains("report for show checks"), "{out}");
        let out = call(&mock, "checks", r#"{"module":"app"}"#).unwrap();
        assert!(out.contains("report for show checks -m app"), "{out}");
        let out = call(&mock, "commands", r#"{"module":"lib"}"#).unwrap();
        assert!(out.contains("report for show commands -m lib"), "{out}");
        let runs = mock.process_runs();
        assert_eq!(runs.len(), 3);
        assert_eq!(
            runs[0].args,
            vec![String::from("show"), String::from("checks")]
        );
        assert_eq!(
            runs[1].args,
            vec![
                String::from("show"),
                String::from("checks"),
                String::from("-m"),
                String::from("app")
            ]
        );
        assert_eq!(
            runs[2].args,
            vec![
                String::from("show"),
                String::from("commands"),
                String::from("-m"),
                String::from("lib")
            ]
        );
        assert_eq!(runs[0].cwd.as_deref(), Some("/proj"));
        let tasks = mock.tasks();
        assert_eq!(tasks.len(), 3);
        assert_eq!(tasks[0].title, "Kotlin Toolchain: listing kotlin checks");
        assert_eq!(tasks[2].title, "Kotlin Toolchain: listing kotlin commands");
        for task in &tasks {
            assert!(task.ended);
            assert_eq!(task.reports.last().unwrap().2.as_deref(), Some("done"));
        }
        assert!(
            mock.requests().is_empty(),
            "the show reports make no network request"
        );

        // CLI failure and cancellation are reported like every read-only tool.
        let failing = mock_project("/proj");
        failing.on_process("kotlin", |_args, _stdin| {
            Ok(ProcessOutput {
                status: Some(2),
                stdout: String::new(),
                stderr: "ERROR: boom\n".into(),
            })
        });
        let err = call(&failing, "checks", "{}").unwrap_err().to_string();
        assert!(
            err.contains("checks: `kotlin show checks` failed (exit code 2)"),
            "{err}"
        );

        let cancelled = mock_project("/proj");
        cancelled.on_process("kotlin", |_args, _stdin| Err(Error::Cancelled));
        let err = call(&cancelled, "commands", "{}").unwrap_err();
        assert!(matches!(err, Error::Cancelled), "{err:?}");
    }
}
