//! Batch 9: Kotlin Toolchain tools for the IDE's built-in MCP server
//! (`[[contributes.mcpTools]]` + the `mcp-provider.call` export, host API 1.4).
//!
//! Safe subset only: three read-only tools (`structure`, `dependencies`,
//! `versions`) and three execution tools (`build`, `test`, `task`). No tool
//! writes, deletes or upgrades files, and `task` only runs task names on the
//! measured build/test allowlist (registry #1145).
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
pub const TOOL_NAMES: [&str; 6] = [
    "structure",
    "dependencies",
    "build",
    "test",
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
        "build" | "test" => {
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
    let command = command_line(&cli_args);
    let task = host::begin_task("Kotlin Toolchain: resolving dependencies", true);
    let running = format!("Running {command}");
    task.report(0, None, Some(&running));
    let outcome = context
        .project
        .run_process(cli::KOTLIN_PROGRAM, &cli_args, None);
    let cancelled = task.is_cancelled() || matches!(&outcome, Err(Error::Cancelled));
    if cancelled {
        task.report(1, Some(1), Some("cancelled"));
        return Err(Error::Cancelled);
    }
    match outcome {
        Ok(out) => match out.status {
            Some(0) => {
                task.report(1, Some(1), Some("done"));
                Ok(format_dependency_output(&out.stdout, &out.stderr))
            }
            Some(code) => {
                task.report(1, Some(1), Some("failed"));
                Err(Error::Failed(format!(
                    "dependencies: `{command}` failed (exit code {code}): {}",
                    cli_failure_reason(&out.stdout, &out.stderr)
                )))
            }
            None => {
                task.report(1, Some(1), Some("failed"));
                Err(Error::Failed(format!(
                    "dependencies: `{command}` ended without an exit status: {}",
                    cli_failure_reason(&out.stdout, &out.stderr)
                )))
            }
        },
        Err(error) => {
            task.report(1, Some(1), Some("failed"));
            Err(process_error("dependencies", &command, &error))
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
    let cli_args = if tool == "build" {
        build_command_args(module.as_deref())
    } else {
        test_command_args(module.as_deref())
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
    fn manifest_declares_the_six_tools_flags_and_valid_schema_files() {
        let blocks = tool_blocks();
        let expected = [
            ("structure", true, false),
            ("dependencies", true, false),
            ("build", false, true),
            ("test", false, true),
            ("task", false, true),
            ("versions", true, false),
        ];
        assert_eq!(
            blocks.len(),
            expected.len(),
            "plugin.toml declares six tools"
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
}
