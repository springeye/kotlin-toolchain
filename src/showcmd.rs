//! show 家族视图（计划二 Task 3，P2②）：把 `kotlin show <sub>` 的 CLI 输出
//! 解析为工具窗口树。
//!
//! 子命令清单为 2026-12-16 本机 CLI `kotlin show --help` 的**字节级**实测
//! （显示层词污染不采信，用十六进制逐字节核对）：modules / settings /
//! dependencies / tasks / checks / commands。
//!
//! 输出通道裁定：视图渲染（`Views::render`）而非 log-tab——`kotlin show`
//! 有结构化产物（表/任务图/依赖树），适合树视图；一次性拉取语义（每次
//! 渲染即拉取，渲染不在 provider 热路径，工具栏刷新按钮触发重拉）。
//! CLI 失败或无输出时显示错误节点，不 panic。

use crate::cli;
use openidea_plugin::views::{Body, Button, TreeItem, View};
use openidea_plugin::{Error, Invocation};

/// The view id declared in `plugin.toml` (`[[contributes.views]] id`).
pub const SHOW_VIEW_ID: &str = "kotlin-show";
/// Toolbar refresh button id (`ViewEvent::Button`).
pub const REFRESH_BUTTON: &str = "kt-show-refresh";

/// `kotlin show` 的子命令（真实 CLI 词，字节级实测见模块注释）。
#[allow(dead_code)] // Settings/Checks/CustomCommands 为 CLI 词表占位，当前 UI 仅暴露部分子命令
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShowCommand {
    /// `kotlin show modules` — 模块清单表。
    Modules,
    /// `kotlin show settings` — 每模块生效配置（YAML 文本）。
    Settings,
    /// `kotlin show dependencies` — 依赖图。
    Dependencies,
    /// `kotlin show tasks` — 任务列表与依赖。
    Tasks,
    /// `kotlin show checks` — 可用检查表。
    Checks,
    /// `kotlin show commands` — 自定义命令。
    CustomCommands,
}

impl ShowCommand {
    /// The real CLI subcommand word passed after `show`.
    pub fn subcommand(self) -> &'static str {
        match self {
            ShowCommand::Modules => "modules",
            ShowCommand::Settings => "settings",
            ShowCommand::Dependencies => "dependencies",
            ShowCommand::Tasks => "tasks",
            ShowCommand::Checks => "checks",
            ShowCommand::CustomCommands => "commands",
        }
    }

    /// Full CLI args handed to `Project::run_process`.
    pub fn cli_args(self) -> Vec<String> {
        vec!["show".into(), self.subcommand().into()]
    }

    /// Human view title.
    #[allow(dead_code)] // 保留给未来视图标题渲染，当前 show 视图未消费
    pub fn title(self) -> &'static str {
        match self {
            ShowCommand::Modules => "Modules",
            ShowCommand::Settings => "settings",
            ShowCommand::Dependencies => "dependencies",
            ShowCommand::Tasks => "Tasks",
            ShowCommand::Checks => "Checks",
            ShowCommand::CustomCommands => "Custom Commands",
        }
    }
}

/// Maps a `[[contributes.commands]]` id to the show subcommand it reveals.
pub fn command_for_id(id: &str) -> Option<ShowCommand> {
    match id {
        "kt-show-modules" => Some(ShowCommand::Modules),
        "kt-show-tasks" => Some(ShowCommand::Tasks),
        "kt-show-deps" => Some(ShowCommand::Dependencies),
        _ => None,
    }
}

// ---- 输出解析（对 0.14.1 实测格式稳健；空输出 → 错误节点） ----

/// Box 表（`│ Name │ Type │` 行）的数据行：跳过边框行与表头。
pub fn parse_box_table(stdout: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    for line in stdout.lines() {
        if !line.contains('│') {
            continue;
        }
        let cells: Vec<String> = line
            .split('│')
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty())
            .collect();
        if cells.is_empty() {
            continue;
        }
        rows.push(cells);
    }
    // T3 Important 移交：表头按字样识别（Name/Type 列），识别不到不跳行。
    let has_header = rows
        .first()
        .is_some_and(|r| r.iter().any(|c| c == "Name" || c == "Type"));
    if has_header {
        rows.remove(0);
    }
    rows
}

/// `task :app:name -> dep1, dep2` 行 → (任务，依赖)。无依赖行 deps 为空。
pub fn parse_tasks(stdout: &str) -> Vec<(String, Vec<String>)> {
    stdout
        .lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("task ")?;
            let (name, deps) = match rest.split_once(" -> ") {
                Some((n, d)) => (n.trim(), d),
                None => (rest.trim(), ""),
            };
            let deps = deps
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            Some((name.to_string(), deps))
        })
        .collect()
}

/// 依赖图输出 → 每模块一个 (模块名, 树行) 组。
/// 树行深度：`╰───`/`│ -` 前缀按 5 列缩进一级（0.14.1 实测格式）。
pub fn parse_deps(stdout: &str) -> Vec<(String, Vec<(usize, String)>)> {
    let mut groups: Vec<(String, Vec<(usize, String)>)> = Vec::new();
    for line in stdout.lines() {
        if let Some(module) = line.strip_prefix("Dependencies of module ") {
            let module = module.trim_end_matches(':').trim();
            if !groups.iter().any(|(m, _)| m == module) {
                groups.push((module.to_string(), Vec::new()));
            }
            continue;
        }
        let (depth, label) = if let Some(rest) = line.strip_prefix("╰─── ") {
            (1, rest.trim())
        } else if let Some(rest) = line.strip_prefix("│ - ") {
            (1, rest.trim())
        } else {
            // 嵌套行：5 空格一级缩进后跟 `╰───`。
            let indent = line.len() - line.trim_start().len();
            match line.trim_start().strip_prefix("╰─── ") {
                Some(rest) if indent % 5 == 0 => (1 + indent / 5, rest.trim()),
                _ => continue,
            }
        };
        if let Some(last) = groups.last_mut() {
            last.1.push((depth, label.to_string()));
        }
    }
    groups
}

/// 纯文本输出（settings / 自定义命令清单）→ 逐行。
pub fn parse_lines(stdout: &str) -> Vec<String> {
    stdout.lines().map(|l| l.trim_end().to_string()).filter(|l| !l.trim().is_empty()).collect()
}

/// 由 CLI 输出构造视图 body。`ok=false` 或输出为空 → 错误节点树（不 panic）。
pub fn build_body(cmd: ShowCommand, ok: bool, stdout: &str, stderr: &str) -> Body {
    if !ok || stdout.trim().is_empty() {
        let detail = stderr.lines().next().unwrap_or("无输出").trim().to_string();
        return Body::Tree(vec![
            TreeItem::new("show-error", &format!("kotlin show {} 失败", cmd.subcommand()))
                .detail(if detail.is_empty() { "无输出" } else { &detail }),
        ]);
    }
    let items: Vec<TreeItem> = match cmd {
        ShowCommand::Modules | ShowCommand::Checks => parse_box_table(stdout)
            .iter()
            .enumerate()
            .map(|(i, cells)| {
                let label = cells.first().cloned().unwrap_or_default();
                let detail = cells.get(1).cloned().unwrap_or_default();
                TreeItem::new(&format!("row:{i}"), &label)
                    .detail(if detail.is_empty() { "" } else { &detail })
            })
            .collect(),
        ShowCommand::Tasks => parse_tasks(stdout)
            .iter()
            .enumerate()
            .flat_map(|(i, (task, deps))| {
                let key = format!("task:{i}");
                let mut items = vec![TreeItem::new(&key, task).expandable(!deps.is_empty())];
                for (j, dep) in deps.iter().enumerate() {
                    items.push(TreeItem::new(&format!("task:{i}:{j}"), dep).parent(&key));
                }
                items
            })
            .collect(),
        ShowCommand::Dependencies => parse_deps(stdout)
            .iter()
            .enumerate()
            .flat_map(|(i, (module, rows))| {
                let key = format!("module:{i}");
                let mut items =
                    vec![TreeItem::new(&key, module).expandable(!rows.is_empty())];
                // (depth, label) → 栈式挂父。
                let mut stack: Vec<String> = vec![key.clone()];
                for (depth, label) in rows {
                    stack.truncate(*depth);
                    let parent = stack.last().cloned().unwrap_or_else(|| key.clone());
                    let child = format!("dep:{i}:{}", items.len());
                    let expandable = rows.iter().any(|(d, _)| d > depth);
                    items.push(TreeItem::new(&child, label).parent(&parent).expandable(expandable));
                    stack.push(child.clone());
                }
                items
            })
            .collect(),
        ShowCommand::Settings => parse_lines(stdout)
            .iter()
            .enumerate()
            .map(|(i, line)| TreeItem::new(&format!("line:{i}"), line))
            .collect(),
        ShowCommand::CustomCommands => {
            if stdout.contains("No custom commands found") {
                vec![TreeItem::new("none", "无自定义命令")]
            } else {
                parse_lines(stdout)
                    .iter()
                    .enumerate()
                    .map(|(i, line)| TreeItem::new(&format!("cmd:{i}"), line))
                    .collect()
            }
        }
    };
    Body::Tree(items)
}

/// 拉取 CLI 输出并渲染视图 body（工具栏带刷新按钮）。
/// 渲染只在用户打开视图 / 点刷新时发生（非 provider 热路径），每次
/// 渲染即重新拉取——即「一次性拉取 + refresh_view 重拉」的简化实现。
pub fn render(ctx: &Invocation, tab: Option<ShowCommand>) -> Result<View, Error> {
    let project = ctx.project().ok_or("视图需要在打开的项目窗口中使用")?;
    let cmd = tab.unwrap_or(ShowCommand::Modules);
    let args = cmd.cli_args();
    let body = match project.run_process(cli::KOTLIN_PROGRAM, &args, None) {
        Ok(out) => {
            let ok = out.status.map(|s| s == 0).unwrap_or(false);
            build_body(cmd, ok, &out.stdout, &out.stderr)
        }
        Err(e) => build_body(cmd, false, "", &e.to_string()),
    };
    Ok(View::new(body)
        .button(Button::new(REFRESH_BUTTON, "刷新").icon("refresh"))
        .status(&format!("kotlin show {}", cmd.subcommand())))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_MODULES: &str = "\
╭──────┬─────────┬───────────────────╮
│ Name │ Type    │ Short description │
├──────┼─────────┼───────────────────┤
│ app  │ jvm/app │                   │
╰──────┴─────────┴───────────────────╯
";
    const SAMPLE_TASKS: &str = "\
task :app:classesJvm -> :app:compileJvm
task :app:compileJvm -> provideKotlinToolchains2.4.20, :app:resolveDependenciesJvm
task :app:resolveDependenciesJvm
";
    const SAMPLE_DEPS: &str = "\
Dependencies of module app:

Module app
│ - main
│ - scope = COMPILE
│ - platforms = [jvm]
╰─── app:main:org.jetbrains.kotlin:kotlin-stdlib:2.4.20, implicit
     ╰─── org.jetbrains.kotlin:kotlin-stdlib:2.4.20
          ╰─── org.jetbrains:annotations:13.0
";
    const SAMPLE_COMMANDS_EMPTY: &str = "No custom commands found in the project.\n";

    // ①子命令 → CLI args 断言矩阵
    #[test]
    fn cli_args_matrix() {
        let cases = [
            (ShowCommand::Modules, vec!["show", "modules"]),
            (ShowCommand::Settings, vec!["show", "settings"]),
            (ShowCommand::Dependencies, vec!["show", "dependencies"]),
            (ShowCommand::Tasks, vec!["show", "tasks"]),
            (ShowCommand::Checks, vec!["show", "checks"]),
            (ShowCommand::CustomCommands, vec!["show", "commands"]),
        ];
        for (cmd, args) in cases {
            let expected: Vec<String> = args.iter().map(|s| s.to_string()).collect();
            assert_eq!(cmd.cli_args(), expected, "{:?}", cmd);
            assert_eq!(cmd.cli_args()[0], "show");
        }
    }

    #[test]
    fn command_ids_map_to_subcommands() {
        assert_eq!(command_for_id("kt-show-modules").map(|c| c.subcommand()), Some("modules"));
        assert_eq!(command_for_id("kt-show-tasks").map(|c| c.subcommand()), Some("tasks"));
        assert_eq!(command_for_id("kt-show-deps").map(|c| c.subcommand()), Some("dependencies"));
        assert_eq!(command_for_id("kt-show-nope"), None);
    }

    // ②输出解析：box 表 / tasks / deps / 空输出
    #[test]
    fn parse_box_table_skips_header_and_borders() {
        let rows = parse_box_table(SAMPLE_MODULES);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0], vec!["app".to_string(), "jvm/app".to_string()]);
    }

    // T3 Important 移交：无表头的 box 表不许吞掉第一条数据行。
    #[test]
    fn parse_box_table_keeps_rows_when_header_absent() {
        let out = "\
╭──────┬─────────╮
│ app  │ jvm/app │
╰──────┴─────────╯
";
        let rows = parse_box_table(out);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0], vec!["app".to_string(), "jvm/app".to_string()]);
    }

    #[test]
    fn parse_tasks_extracts_task_and_deps() {
        let tasks = parse_tasks(SAMPLE_TASKS);
        assert_eq!(tasks.len(), 3);
        assert_eq!(tasks[0].0, ":app:classesJvm");
        assert_eq!(tasks[0].1, vec![":app:compileJvm".to_string()]);
        assert_eq!(tasks[1].1.len(), 2);
        assert!(tasks[2].1.is_empty(), "no-deps task has empty list");
    }

    #[test]
    fn parse_deps_tracks_module_groups_and_depths() {
        let groups = parse_deps(SAMPLE_DEPS);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].0, "app");
        let rows = &groups[0].1;
        assert_eq!(rows[0], (1usize, "main".to_string()));
        let stdlib = rows.iter().position(|(_, l)| l.starts_with("app:main:")).unwrap();
        assert_eq!(rows[stdlib].0, 1);
        assert_eq!(rows[stdlib + 1].0, 2);
        assert_eq!(rows[stdlib + 2].0, 3);
    }

    #[test]
    fn build_body_modules_tree() {
        match build_body(ShowCommand::Modules, true, SAMPLE_MODULES, "") {
            Body::Tree(items) => {
                assert_eq!(items.len(), 1);
                assert_eq!(items[0].label, "app");
                assert_eq!(items[0].detail.as_deref(), Some("jvm/app"));
            }
            _ => panic!("expected tree"),
        }
    }

    #[test]
    fn build_body_tasks_expandable_with_dep_children() {
        match build_body(ShowCommand::Tasks, true, SAMPLE_TASKS, "") {
            Body::Tree(items) => {
                assert_eq!(items.len(), 3 + 3, "3 tasks + 3 dep children");
                assert!(items[0].expandable);
                assert_eq!(items[1].parent.as_deref(), Some("task:0"));
            }
            _ => panic!("expected tree"),
        }
    }

    #[test]
    fn build_body_deps_nested_tree() {
        match build_body(ShowCommand::Dependencies, true, SAMPLE_DEPS, "") {
            Body::Tree(items) => {
                assert_eq!(items[0].label, "app");
                assert!(items[0].expandable);
                // 嵌套叶子挂在正确的父上。
                let leaf = items.iter().find(|i| i.label == "org.jetbrains:annotations:13.0").unwrap();
                let stdlib = items.iter().find(|i| i.label == "org.jetbrains.kotlin:kotlin-stdlib:2.4.20").unwrap();
                assert_eq!(leaf.parent.as_deref(), Some(stdlib.key.as_str()));
            }
            _ => panic!("expected tree"),
        }
    }

    #[test]
    fn build_body_error_node_on_empty_output() {
        // CLI 失败 → 错误节点，不 panic。
        let body = build_body(ShowCommand::Tasks, false, "", "ERROR: No Kotlin project found.");
        match body {
            Body::Tree(items) => {
                assert_eq!(items.len(), 1);
                assert!(items[0].label.contains("tasks 失败"));
                assert_eq!(items[0].detail.as_deref(), Some("ERROR: No Kotlin project found."));
            }
            _ => panic!("expected tree"),
        }
        // 成功但无输出 → 同样错误节点。
        match build_body(ShowCommand::Checks, true, "   \n", "") {
            Body::Tree(items) => assert_eq!(items.len(), 1),
            _ => panic!("expected tree"),
        }
    }

    #[test]
    fn build_body_custom_commands_and_settings() {
        match build_body(ShowCommand::CustomCommands, true, SAMPLE_COMMANDS_EMPTY, "") {
            Body::Tree(items) => assert_eq!(items[0].label, "无自定义命令"),
            _ => panic!("expected tree"),
        }
        match build_body(ShowCommand::Settings, true, "settings@jvm:\n  jvm:\n", "") {
            Body::Tree(items) => assert_eq!(items.len(), 2),
            _ => panic!("expected tree"),
        }
    }
}
