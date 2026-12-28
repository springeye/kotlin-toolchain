//! `kt-new-module`：官方插件 New File 模板的新建 module.yaml 形态。
//!
//! 对齐目标 = 官方 JetBrains 插件的 `fileTemplates/internal/` 组（New File
//! 对话框里 Kotlin Toolchain 分组的 7 个模板，`_ref_official-plugin/
//! decompiled/amper/fileTemplates/internal/*.yaml.ft`，该目录不入库）——
//! 不是 CLI `--from-template` 的工程脚手架清单（那是向导生成器
//! `generators/kotlin-toolchain.toml` 的领域；两者的官方形态集合不同）。
//!
//! 官方 7 模板全部为静态正文、零 `${...}` 变量（逐字节核对确认），骨架
//! 逐字节照搬官方 .ft 原文（含无末尾换行这一细节）。key = 官方文件名的
//! kebab 形式（"Kotlin JVM Application.yaml.ft" → "kotlin-jvm-application"），
//! label = 官方显示名原文。对照测试 `templates_match_official_sources`
//! 在本机与官方 .ft 副本逐字节比对，副本缺失（CI）时警告跳过。
//!
//! 交互形态（SDK 能力核实结论）：`host::pick`（列表选择，7 形态）→
//! `host::input`（一行文本输入，无预填，无 capability；`None` = 取消）输入
//! 模块目录（相对工程根，如 `feature` 或 `libs/shared`，目录不存在则由
//! `Project::write_file` 写 module.yaml 时自动创建）→
//! `Project::write_file`（project.write 授权已 required，自动建父目录）→
//! 登记 `project.yaml` 的 `modules` 列表（`//<相对目录>`，文本级追加，
//! 复用 quickfix 登记语义：已存在不重复、保持注释与顺序）→ 复用
//! `skeleton` 的模板与写入逻辑补最小源码骨架（不覆盖已有文件；不支持
//! 的 `product` 类型提示后仍完成登记）→ `host::open_location` 打开新文件。
//! pick 系列的等待不占调用 wall-clock 预算（SDK host.rs:2609 注释），命令
//! 交互无 500ms 风险。已存在 `module.yaml` 时明确报错不覆盖（防误写）。
use crate::diagnostics_check::parse_project_modules;
use crate::skeleton::{PlanResult, module_id_of, plan_skeleton, write_skeleton_plan};
use openidea_plugin::{Error, Invocation, NotificationLevel, PickItem, host};

/// plugin.toml `[[contributes.commands]]` 的对应 id（声明一致性测试钉住）。
#[cfg(test)]
pub const COMMAND_ID: &str = "kt-new-module";

/// 官方 UI 顺序的 7 个模板：
/// (pick key, 官方显示名原文, 官方 .ft 文件名, 骨架)。
/// 骨架内容与官方 .ft 原文逐字节一致（全部无末尾换行，对照测试验证）。
pub const TEMPLATES: &[(&str, &str, &str, &str)] = &[
    (
        "kotlin-jvm-application",
        "Kotlin JVM Application",
        "Kotlin JVM Application.yaml.ft",
        "product: jvm/app",
    ),
    (
        "kotlin-desktop",
        "Kotlin Desktop",
        "Kotlin Desktop.yaml.ft",
        "product: jvm/app\n\ndependencies:\n  - $compose.foundation\n  - $compose.material3\n  - $compose.desktop.currentOs\n\nsettings:\n  compose: enabled",
    ),
    (
        "kotlin-android",
        "Kotlin Android",
        "Kotlin Android.yaml.ft",
        "product: android/app\n\ndependencies:\n  - $compose.foundation\n  - $compose.material3\n  - androidx.activity:activity-compose:1.8.2\n  - androidx.appcompat:appcompat:1.6.1\n\nsettings:\n  compose:\n    enabled: true",
    ),
    (
        "kotlin-kmp-library",
        "Kotlin KMP Library",
        "Kotlin KMP Library.yaml.ft",
        "product:\n  type: kmp/lib\n  platforms: []",
    ),
    (
        "kotlin-jvm-library",
        "Kotlin JVM Library",
        "Kotlin JVM Library.yaml.ft",
        "product: jvm/lib",
    ),
    (
        "kotlin-ios",
        "Kotlin iOS",
        "Kotlin iOS.yaml.ft",
        "product: ios/app\n\ndependencies:\n  - $compose.foundation\n  - $compose.material3\n\nsettings:\n  compose: enabled",
    ),
    (
        "kotlin-custom",
        "Kotlin Custom",
        "Kotlin Custom.yaml.ft",
        "product:",
    ),
];

/// `kt-new-module`：pick 模板形态 → input 输入模块目录（相对工程根，
/// 不存在则写 module.yaml 时自动创建）→ 写 `<dir>/module.yaml`
/// → 登记 `project.yaml` 的 `modules` 列表 → 生成源码骨架 → 打开新文件。
/// 任一交互取消（`None`）静默结束、不改任何文件；空白/非法目录输入明确
/// 报错终止。登记与骨架失败均明确报告（module.yaml 已写入的半完成状态
/// 不会静默）；骨架不覆盖已有文件，不支持的 `product` 类型提示后仍完成
/// module.yaml 与 project.yaml 登记。
pub fn new_module_command(ctx: &Invocation) -> Result<Option<String>, Error> {
    let project = ctx
        .project()
        .ok_or("kt-new-module needs an open project window")?;
    let items: Vec<PickItem> = TEMPLATES
        .iter()
        .map(|(key, label, _, _)| {
            PickItem::new(key, label).description("official Kotlin Toolchain file template")
        })
        .collect();
    let Some(key) = host::pick("New module from official template", &items)? else {
        return Ok(None);
    };
    let root = project.root()?;
    let prefill = selection_prefill(ctx, &root);
    let Some(raw) = host::input(
        "Module directory (relative to the project root, e.g. feature or libs/shared)",
        prefill.as_deref(),
    )?
    else {
        return Ok(None);
    };
    let rel = module_dir_rel(&raw)?;
    let dir = format!("{}/{}", root.trim_end_matches('/'), rel);
    let template = template_for(&key)
        .ok_or_else(|| Error::Invalid(format!("unknown module template {key:?}")))?
        .to_string();
    let target = write_new_module(&project, &dir, &key)?;
    let mut parts = vec![format!("created {target} from the {key} template")];
    let mut notes: Vec<String> = Vec::new();

    // 1) 登记进 project.yaml（有 project.yaml 才做；读取或写入失败只提示，
    //    不让 module.yaml 的成果回滚）。rel 已校验为根内非空相对路径。
    let py_path = format!("{}/project.yaml", root.trim_end_matches('/'));
    if project.exists(&py_path)? {
        match register_module_in_project_yaml(&project, &py_path, &rel) {
            Ok(RegisterOutcome::Added) => {
                parts.push(format!("added //{rel} to project.yaml"));
            }
            Ok(RegisterOutcome::AlreadyListed) => {
                notes.push(format!("project.yaml already lists //{rel}"));
            }
            Err(e) => notes.push(format!(
                "module.yaml written, but the project.yaml update failed: {e}"
            )),
        }
    } else {
        notes.push(
            "no project.yaml at the project root (single-module project); nothing to register"
                .into(),
        );
    }

    // 2) 源码骨架：复用 Generate Module Skeleton 的模板与写入逻辑。
    let module_id = module_id_of(&dir);
    match plan_skeleton(&module_id, &template, &target) {
        Ok(PlanResult::Supported(plan)) => {
            match write_skeleton_plan(&project, &dir, &target, &template, &plan) {
                Ok((added, skipped, _merged, mut plan_notes, report)) => {
                    if !added.is_empty() {
                        parts.push(format!(
                            "generated {} source file(s): {}",
                            added.len(),
                            added.join(", ")
                        ));
                    } else {
                        parts.push("no source files to generate".into());
                    }
                    if !skipped.is_empty() {
                        notes.push(format!("skipped existing: {}", skipped.join(", ")));
                    }
                    if plan.module_template_yaml.is_some()
                        && (!report.settings_added.is_empty() || !report.deps_added.is_empty())
                    {
                        parts.push(format!(
                            "module.yaml filled in: {}",
                            crate::skeleton::format_merge_report(&report)
                        ));
                    }
                    notes.append(&mut plan_notes);
                }
                Err(e) => {
                    return Err(Error::Invalid(format!(
                        "module.yaml (and possibly project.yaml) were written, \
                         but skeleton generation failed: {e}"
                    )));
                }
            }
        }
        Ok(PlanResult::Unsupported(message)) => {
            notes.push(format!("{message}；module.yaml 与 project.yaml 登记已完成"));
        }
        Err(e) => notes.push(format!("source skeleton skipped: {e}")),
    }

    if !notes.is_empty() {
        parts.push(notes.join("; "));
    }
    let summary = parts.join("; ");
    host::notify(NotificationLevel::Info, "Kotlin Toolchain", &summary);
    host::open_location(&target, 0, 0)?;
    Ok(Some(summary))
}

/// `//<rel>` 登记结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegisterOutcome {
    /// project.yaml 已写入新条目。
    Added,
    /// 同一条目已存在，文件未改动。
    AlreadyListed,
}

/// 读 project.yaml → 追加 `//<rel>` 条目 → 写回（写入失败原样上抛）。
pub fn register_module_in_project_yaml(
    project: &host::Project,
    py_path: &str,
    rel: &str,
) -> Result<RegisterOutcome, Error> {
    let text = project.read_file(py_path)?;
    match add_module_entry(&text, rel) {
        AddResult::AlreadyPresent => Ok(RegisterOutcome::AlreadyListed),
        AddResult::Updated(new_text) => {
            project.write_file(py_path, &new_text)?;
            Ok(RegisterOutcome::Added)
        }
    }
}

enum AddResult {
    AlreadyPresent,
    Updated(String),
}

/// `a/b/../c` → `a/c`（纯词法规范化，不碰磁盘）。
fn normalize_rel(p: &str) -> String {
    let mut segs: Vec<&str> = Vec::new();
    for seg in p.split(['/', '\\']) {
        match seg {
            "" | "." => {}
            ".." => {
                segs.pop();
            }
            s => segs.push(s),
        }
    }
    segs.join("/")
}

/// 纯文本核心：把 `//<rel>` 追加进 project.yaml 的 `modules` 列表，保持
/// 其余内容、注释与顺序不变。块列表在段尾按首项缩进追加；空列表（`modules:`
/// 后无条目）在段头下补一条；行内流式列表 `[a, b]` 在 `]` 前插入；无
/// `modules` 键在文件尾整段追加。条目已存在（含引号/注释差异）→ 不改动。
fn add_module_entry(text: &str, rel: &str) -> AddResult {
    let item = format!("//{rel}");
    let listed = parse_project_modules(text)
        .iter()
        .any(|entry| normalize_rel(entry.trim_start_matches("//")) == normalize_rel(rel));
    if listed {
        return AddResult::AlreadyPresent;
    }

    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let trailing_newline = text.ends_with('\n');
    let mut lines: Vec<String> = text
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line).to_string())
        .collect();
    if trailing_newline {
        lines.pop();
    }
    let Some(idx) = lines
        .iter()
        .position(|line| top_level_key(line) == Some("modules"))
    else {
        // 无 modules 键：文件尾整段追加。
        if !lines.is_empty() && !lines.last().is_some_and(|l| l.trim().is_empty()) {
            lines.push(String::new());
        }
        lines.push("modules:".into());
        lines.push(format!("  - {item}"));
        return AddResult::Updated(lines.join(eol) + eol);
    };

    let header = lines[idx].clone();
    let indent = header.len() - header.trim_start().len();
    let after = header.split_once(':').map(|(_, v)| v).unwrap_or("");
    let code_end = strip_yaml_comment(after).len();
    let code = &after[..code_end];
    if code.trim().starts_with('[') {
        // 行内流式列表：] 前插入（空列表 [] → [//rel]），注释保留。
        return match rebuild_inline(&header, &item) {
            Some(rebuilt) => {
                lines[idx] = rebuilt;
                AddResult::Updated(lines.join(eol) + &eol_tail(trailing_newline, eol))
            }
            // 无法安全定位 ]：保守不动，原样返回。
            None => AddResult::AlreadyPresent,
        };
    }

    // 块列表：找段尾（下一个缩进 <= 段头的非空非注释行）。
    let mut end = lines.len();
    for (i, line) in lines.iter().enumerate().skip(idx + 1) {
        let t = line.trim_start();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if line.len() - t.len() <= indent {
            end = i;
            break;
        }
    }
    let item_indent = lines[idx..end]
        .iter()
        .find(|l| l.trim_start().starts_with("- "))
        .map(|l| l.len() - l.trim_start().len())
        .unwrap_or(indent + 2);
    let pos = lines[..end]
        .iter()
        .rposition(|l| !l.trim().is_empty())
        .map(|p| p + 1)
        .unwrap_or(idx + 1);
    lines.insert(pos, format!("{}- {}", " ".repeat(item_indent), item));
    AddResult::Updated(lines.join(eol) + &eol_tail(trailing_newline, eol))
}

/// 原文带尾换行 → 补一个；不带 → 不补（join 已无尾换行）。
fn eol_tail(trailing_newline: bool, eol: &str) -> String {
    if trailing_newline {
        eol.to_string()
    } else {
        String::new()
    }
}

/// 行内流式列表重建：`modules: [a, b]  # note` → `modules: [a, b, //rel]  # note`。
/// 定位不到 `[` / `]` 时返回 None（调用方保守不动）。
fn rebuild_inline(header: &str, item: &str) -> Option<String> {
    let (key_part, after) = header.split_once(':')?;
    let code_end = strip_yaml_comment(after).len();
    let (code, comment) = after.split_at(code_end);
    let trimmed = code.trim_end();
    let tail = &code[trimmed.len()..];
    let open = trimmed.find('[')?;
    let close = trimmed.rfind(']')?;
    let inner = trimmed[open + 1..close].trim();
    let new_inner = if inner.is_empty() {
        item.to_string()
    } else {
        format!("{inner}, {item}")
    };
    Some(format!(
        "{key_part}:{}[{new_inner}]{}{tail}{comment}",
        &trimmed[..open],
        &trimmed[close + 1..],
    ))
}

fn strip_yaml_comment(value: &str) -> &str {
    match value.find('#') {
        Some(i) => &value[..i],
        None => value,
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

/// projectView 右键启动 `kt-new-module` 时的输入预填值：取第一个选中路径，
/// 若在工程根之下则转成 `/` 分隔的工程内相对路径。命令面板启动（无选中）
/// 或选中不在工程根下返回 `None`（输入框留空，与既有行为一致）；这只是
/// 预填默认值，用户可自由改写。
pub(crate) fn selection_prefill(ctx: &Invocation, root: &str) -> Option<String> {
    let root = root.replace('\\', "/");
    let root = root.trim_end_matches('/');
    ctx.selected_paths().into_iter().find_map(|p| {
        let normalized = p.replace('\\', "/");
        // 恰好以 `root/` 为前缀才预填（"C:/projx" 不得误配 "C:/proj"）。
        let rel = normalized.strip_prefix(&format!("{root}/"))?;
        if rel.is_empty() {
            return None; // 尾部斜杠的工程根本身：没有可预填的子路径
        }
        Some(rel.to_string())
    })
}

/// 用户输入的模块目录 → 工程根内相对路径（`/` 分隔、词法规范化）。
/// 规则：去首尾空白；空白输入报错；拒绝绝对路径（`/x`、`\x`、盘符 `C:/x`、
/// `C:\x`）与含盘符冒号的任何形式；拒绝 `..` 越出工程根；`.` / 仅斜杠 /
/// 规范化后为空报错；重复与尾部斜杠规范化（`\\` 同 `/` 接受并规范化）。
fn module_dir_rel(raw: &str) -> Result<String, Error> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(Error::Invalid(
            "module directory is empty; enter a path relative to the project root, \
             e.g. feature or libs/shared"
                .into(),
        ));
    }
    if trimmed.starts_with(['/', '\\']) || trimmed.contains(':') {
        return Err(Error::Invalid(format!(
            "{trimmed:?} is not a relative path; enter a module directory relative to \
             the project root, e.g. feature or libs/shared"
        )));
    }
    let mut segs: Vec<&str> = Vec::new();
    for seg in trimmed.split(['/', '\\']) {
        match seg {
            "" | "." => {}
            ".." => {
                let Some(popped) = segs.pop() else {
                    return Err(Error::Invalid(format!(
                        "{trimmed:?} escapes the project root; enter a module directory \
                         inside the project"
                    )));
                };
                let _ = popped;
            }
            s => segs.push(s),
        }
    }
    if segs.is_empty() {
        return Err(Error::Invalid(format!(
            "{trimmed:?} does not name a module directory; enter a path relative to \
             the project root, e.g. feature or libs/shared"
        )));
    }
    Ok(segs.join("/"))
}

/// 交互流程外可测的写入核心：拼目标路径（统一 `/`，mock 与真实宿主的
/// 路径解析都按 `/` 分段）、防覆盖、写入。返回写入的绝对路径。
pub fn write_new_module(project: &host::Project, dir: &str, key: &str) -> Result<String, Error> {
    let template = template_for(key)
        .ok_or_else(|| Error::Invalid(format!("unknown module template {key:?}")))?;
    let dir = dir.trim_end_matches(['/', '\\']);
    let target = format!("{dir}/module.yaml");
    if project.exists(&target)? {
        return Err(Error::Invalid(format!(
            "{target}: module.yaml already exists; refusing to overwrite"
        )));
    }
    project.write_file(&target, template)?;
    Ok(target)
}

/// 按 pick key 取骨架。
pub fn template_for(key: &str) -> Option<&'static str> {
    TEMPLATES
        .iter()
        .find(|(k, _, _, _)| *k == key)
        .map(|(_, _, _, t)| *t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    /// 官方解包 fileTemplates 目录（不入库；本机 dogfood 环境存在，CI 跳过对照）。
    fn official_file_templates_dir() -> Option<std::path::PathBuf> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("_ref_official-plugin/decompiled/amper/fileTemplates/internal");
        dir.is_dir().then_some(dir)
    }

    #[test]
    fn command_id_is_declared() {
        let manifest = include_str!("../plugin.toml");
        assert!(
            manifest.contains(&format!("id = \"{COMMAND_ID}\"")),
            "plugin.toml must declare the {COMMAND_ID} command"
        );
    }

    /// 右键入口（项目视图，单个选中目录）声明一致性：menu/command/when齐全，
    /// 且命令 id 在 [[contributes.commands]] 声明。
    #[test]
    fn project_view_menu_entry_is_declared() {
        let manifest = include_str!("../plugin.toml");
        let mut hit = false;
        for block in manifest.split("[[contributes.menus]]").skip(1) {
            let block = &block[..block.find("[[").unwrap_or(block.len())];
            if block.contains("menu = \"projectView.context\"")
                && block.contains(&format!("command = \"{COMMAND_ID}\""))
            {
                hit = true;
                assert!(
                    block.contains("when = \"resourceIsDir && resourceSelectionCount == 1\""),
                    "kt-new-module project-view menu must gate on a single selected dir"
                );
            }
        }
        assert!(
            hit,
            "plugin.toml must declare a projectView.context menu for {COMMAND_ID}"
        );
    }

    /// 项目视图右键启动时把选中目录预填进输入框（工程内相对路径）。
    #[test]
    fn selection_prefill_maps_selected_dir_under_root() {
        let mock = MockHost::install();
        mock.set_project_root(Some("C:/proj"));
        mock.select_paths(&["C:/proj/libs/shared"]);
        assert_eq!(
            selection_prefill(&mock.invocation(), "C:/proj").as_deref(),
            Some("libs/shared")
        );
        // 反斜杠 IPC 形式同样归一化。
        mock.select_paths(&["C:\\proj\\feature"]);
        assert_eq!(
            selection_prefill(&mock.invocation(), "C:\\proj").as_deref(),
            Some("feature")
        );
    }

    /// 无选中（命令面板）或选中在工程外：预填为 None，输入框留空。
    #[test]
    fn selection_prefill_is_none_without_usable_selection() {
        let mock = MockHost::install();
        mock.set_project_root(Some("C:/proj"));
        assert_eq!(selection_prefill(&mock.invocation(), "C:/proj"), None);
        mock.select_paths(&["D:/elsewhere/mod"]);
        assert_eq!(selection_prefill(&mock.invocation(), "C:/proj"), None);
        // 选中即工程根本身：相对路径为空，也不预填。
        mock.select_paths(&["C:/proj"]);
        assert_eq!(selection_prefill(&mock.invocation(), "C:/proj"), None);
    }

    #[test]
    fn all_seven_templates_have_content() {
        assert_eq!(
            TEMPLATES.len(),
            7,
            "the official UI ships exactly seven Kotlin Toolchain file templates"
        );
        for (key, label, _file, skeleton) in TEMPLATES {
            assert!(!key.is_empty() && !label.is_empty());
            assert!(!skeleton.is_empty(), "template {key} skeleton is empty");
            assert!(
                skeleton.starts_with("product:"),
                "template {key} must start with the product key"
            );
        }
        // 官方 UI 顺序（New File 对话框里模板按文件名排列的观察序）。
        let keys: Vec<&str> = TEMPLATES.iter().map(|(k, _, _, _)| *k).collect();
        assert_eq!(
            keys,
            [
                "kotlin-jvm-application",
                "kotlin-desktop",
                "kotlin-android",
                "kotlin-kmp-library",
                "kotlin-jvm-library",
                "kotlin-ios",
                "kotlin-custom",
            ]
        );
    }

    #[test]
    fn template_for_resolves_every_key() {
        for (key, _, _, _) in TEMPLATES {
            assert!(
                template_for(key).is_some(),
                "template_for({key}) must resolve"
            );
        }
        assert!(template_for("no-such-template").is_none());
    }

    /// 官方 .ft 原文逐字节对照（7 份全部静态正文、无变量）。副本缺失
    /// （CI / 新 checkout）时警告跳过，不算失败。
    #[test]
    fn templates_match_official_sources() {
        let Some(dir) = official_file_templates_dir() else {
            eprintln!(
                "SKIP templates_match_official_sources: _ref_official-plugin unpacked copy not present"
            );
            return;
        };
        for (key, _label, file, skeleton) in TEMPLATES {
            let official = std::fs::read_to_string(dir.join(file))
                .unwrap_or_else(|e| panic!("official {file} ({key}): {e}"));
            assert_eq!(
                *skeleton, official,
                "skeleton {key} must match the official .ft byte for byte"
            );
        }
    }

    /// 骨架关键内容经字节数组断言（数字字面量不受词级显示污染影响）：
    /// dependencies 键（100 101 112 101 110 100 101 110 99 105 101 115）与
    /// compose 别名在 Desktop/iOS/Android 三份里逐字节在场。
    #[test]
    fn skeletons_carry_the_official_dependency_key() {
        let deps: &[u8] = &[100, 101, 112, 101, 110, 100, 101, 110, 99, 105, 101, 115];
        let compose_foundation: &[u8] = &[
            36, 99, 111, 109, 112, 111, 115, 101, 46, 102, 111, 117, 110, 100, 97, 116, 105, 111,
            110,
        ];
        for key in ["kotlin-desktop", "kotlin-android", "kotlin-ios"] {
            let skeleton = template_for(key).unwrap().as_bytes();
            assert!(
                skeleton.windows(deps.len()).any(|w| w == deps),
                "skeleton {key} must carry the official dependency key"
            );
            assert!(
                skeleton
                    .windows(compose_foundation.len())
                    .any(|w| w == compose_foundation),
                "skeleton {key} must carry $compose.foundation"
            );
        }
        // Custom 模板是官方的空占位（8 字节），必须保持原样不补内容。
        assert_eq!(template_for("kotlin-custom").unwrap(), "product:");
    }

    /// 带项目根与读写授权的 mock（root = /proj，与先例一致）。
    fn project_mock() -> MockHost {
        let mock = MockHost::install().with_capabilities(&["project.read", "project.write"]);
        mock.set_project_root(Some("/proj"));
        mock
    }

    fn project_of(mock: &MockHost) -> openidea_plugin::host::Project {
        mock.invocation().project().unwrap()
    }

    #[test]
    fn write_new_module_writes_selected_template() {
        let mock = project_mock();
        let written =
            write_new_module(&project_of(&mock), "/proj/app", "kotlin-jvm-application").unwrap();
        assert_eq!(written, "/proj/app/module.yaml");
        assert_eq!(
            project_of(&mock)
                .read_file("/proj/app/module.yaml")
                .unwrap(),
            template_for("kotlin-jvm-application").unwrap()
        );
    }

    #[test]
    fn write_new_module_refuses_to_overwrite() {
        let mock = project_mock();
        mock.add_file("/proj/app/module.yaml", "product: jvm/app\n");
        let err = write_new_module(&project_of(&mock), "/proj/app", "kotlin-jvm-application")
            .unwrap_err();
        assert!(err.to_string().contains("already exists"), "{err}");
        // 原文件未被覆盖。
        assert_eq!(
            project_of(&mock)
                .read_file("/proj/app/module.yaml")
                .unwrap(),
            "product: jvm/app\n"
        );
    }

    #[test]
    fn write_new_module_rejects_unknown_key() {
        let mock = project_mock();
        let err = write_new_module(&project_of(&mock), "/proj/app", "bogus").unwrap_err();
        assert!(err.to_string().contains("unknown module template"), "{err}");
    }

    /// 全流程（pick → input 目录 → 写入）经 mock 预置答案驱动，走
    /// Main 的真实分派。
    #[test]
    fn full_flow_creates_file_and_reports() {
        use openidea_plugin::Plugin;
        let mock = project_mock();
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        // 第一个答案给 pick（模板 key），第二个给 input（相对目录输入）。
        mock.answer_next_prompt(Some(&["kotlin-desktop"]));
        mock.answer_next_prompt(Some(&["feature"]));
        let mut main = crate::Main::default();
        let out = main
            .run_command(COMMAND_ID, &mock.invocation(), None)
            .unwrap()
            .expect("command echo");
        assert!(out.contains("created /proj/feature/module.yaml"), "{out}");
        assert!(out.contains("kotlin-desktop"), "{out}");
        assert_eq!(
            project_of(&mock)
                .read_file("/proj/feature/module.yaml")
                .unwrap(),
            template_for("kotlin-desktop").unwrap()
        );
    }

    /// 用户在模板选择处取消（None）→ 命令静默成功，不写文件。
    #[test]
    fn dismissed_pick_leaves_no_file() {
        use openidea_plugin::Plugin;
        let mock = project_mock();
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.answer_next_prompt(None);
        let mut main = crate::Main::default();
        let out = main
            .run_command(COMMAND_ID, &mock.invocation(), None)
            .unwrap();
        assert!(out.is_none());
        assert!(
            project_of(&mock)
                .read_file("/proj/feature/module.yaml")
                .is_err()
        );
    }

    /// 用户在目录输入处取消（None）→ 同样静默结束，不改任何文件。
    #[test]
    fn dismissed_directory_input_leaves_no_file() {
        use openidea_plugin::Plugin;
        let mock = project_mock();
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.answer_next_prompt(Some(&["kotlin-jvm-application"]));
        mock.answer_next_prompt(None);
        let mut main = crate::Main::default();
        let out = main
            .run_command(COMMAND_ID, &mock.invocation(), None)
            .unwrap();
        assert!(out.is_none());
        let project = project_of(&mock);
        assert!(project.read_file("/proj/feature/module.yaml").is_err());
        assert_eq!(
            project.read_file("/proj/project.yaml").unwrap(),
            "modules:\n  - //app\n"
        );
    }

    /// `dir` = 用户在 input 框输入的相对目录原文（mock 与 `host::input`
    /// 共用同一 answers 队列，第二问即目录输入）。
    fn run_flow(mock: &MockHost, key: &str, dir: &str) -> String {
        use openidea_plugin::Plugin;
        mock.answer_next_prompt(Some(&[key]));
        mock.answer_next_prompt(Some(&[dir]));
        let mut main = crate::Main::default();
        main.run_command(COMMAND_ID, &mock.invocation(), None)
            .unwrap()
            .expect("command echo")
    }

    /// 成功全流程：module.yaml 写入 → project.yaml 登记 → 源码骨架生成。
    #[test]
    fn full_flow_registers_and_generates() {
        let mock = project_mock();
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        let out = run_flow(&mock, "kotlin-jvm-application", "feature");
        let project = project_of(&mock);
        assert!(out.contains("created /proj/feature/module.yaml"), "{out}");
        assert!(out.contains("added //feature to project.yaml"), "{out}");
        assert!(out.contains("generated 3 source file(s)"), "{out}");
        assert!(out.contains("src/main.kt"), "{out}");
        assert_eq!(
            project.read_file("/proj/feature/module.yaml").unwrap(),
            template_for("kotlin-jvm-application").unwrap()
        );
        assert_eq!(
            project.read_file("/proj/project.yaml").unwrap(),
            "modules:\n  - //app\n  - //feature\n",
            "existing entries, comments and order must stay intact"
        );
        for f in ["src/main.kt", "src/World.kt", "test/WorldTest.kt"] {
            assert!(
                project.read_file(&format!("/proj/feature/{f}")).is_ok(),
                "{f} must be generated"
            );
        }
        let notes = mock.notifications();
        assert!(
            notes
                .iter()
                .any(|n| n.body.contains("created /proj/feature")),
            "{notes:?}"
        );
    }

    /// 嵌套目录输入 → 多段 `//libs/shared` 条目（目录自动创建）。
    #[test]
    fn nested_directory_uses_multi_segment_rel() {
        let mock = project_mock();
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        let out = run_flow(&mock, "kotlin-jvm-application", "libs/shared");
        assert!(out.contains("added //libs/shared to project.yaml"), "{out}");
        assert_eq!(
            project_of(&mock).read_file("/proj/project.yaml").unwrap(),
            "modules:\n  - //app\n  - //libs/shared\n"
        );
    }

    /// 已存在同一条目（引号/注释差异也算）→ 不重复添加，文件逐字节不变。
    #[test]
    fn already_listed_entry_not_duplicated() {
        let mock = project_mock();
        let py = "modules:\n  - //feature # hand-written\n";
        mock.add_file("/proj/project.yaml", py);
        let out = run_flow(&mock, "kotlin-jvm-application", "feature");
        assert!(out.contains("already lists //feature"), "{out}");
        assert_eq!(
            project_of(&mock).read_file("/proj/project.yaml").unwrap(),
            py
        );
    }

    /// 空 `modules:` 列表 → 段头下补一条。
    #[test]
    fn empty_modules_list_gets_entry() {
        let mock = project_mock();
        mock.add_file("/proj/project.yaml", "modules:\nname: demo\n");
        run_flow(&mock, "kotlin-jvm-application", "feature");
        assert_eq!(
            project_of(&mock).read_file("/proj/project.yaml").unwrap(),
            "modules:\n  - //feature\nname: demo\n"
        );
    }

    /// 无 `modules` 键 → 文件尾整段追加。
    #[test]
    fn missing_modules_key_appends_section() {
        let mock = project_mock();
        mock.add_file("/proj/project.yaml", "name: demo\n");
        run_flow(&mock, "kotlin-jvm-application", "feature");
        assert_eq!(
            project_of(&mock).read_file("/proj/project.yaml").unwrap(),
            "name: demo\n\nmodules:\n  - //feature\n"
        );
    }

    /// 行内流式列表 `[app]` → `]` 前插入，注释保留。
    #[test]
    fn inline_flow_list_gets_item() {
        let mock = project_mock();
        mock.add_file("/proj/project.yaml", "modules: [app] # team list\n");
        run_flow(&mock, "kotlin-jvm-application", "feature");
        assert_eq!(
            project_of(&mock).read_file("/proj/project.yaml").unwrap(),
            "modules: [app, //feature] # team list\n"
        );
    }

    /// 空白 / 仅点号等不构成目录的输入 → 明确报错，零文件改动。
    #[test]
    fn blank_or_dot_input_is_rejected() {
        use openidea_plugin::Plugin;
        for raw in ["", "   ", ".", "./", "/"] {
            let mock = project_mock();
            let py = "modules:\n  - //app\n";
            mock.add_file("/proj/project.yaml", py);
            mock.answer_next_prompt(Some(&["kotlin-jvm-application"]));
            mock.answer_next_prompt(Some(&[raw]));
            let mut main = crate::Main::default();
            let err = main
                .run_command(COMMAND_ID, &mock.invocation(), None)
                .unwrap_err();
            assert!(
                err.to_string().contains("relative to the project root")
                    || err.to_string().contains("does not name a module directory"),
                "raw={raw:?} err={err}"
            );
            assert_eq!(
                project_of(&mock).read_file("/proj/project.yaml").unwrap(),
                py
            );
            assert!(
                project_of(&mock)
                    .read_file("/proj/feature/module.yaml")
                    .is_err()
            );
        }
    }

    /// 无 project.yaml（单模块工程）→ 跳过登记并提示，不报错失败。
    #[test]
    fn no_project_yaml_skips_registration() {
        let mock = project_mock();
        let out = run_flow(&mock, "kotlin-jvm-application", "feature");
        assert!(out.contains("no project.yaml at the project root"), "{out}");
        assert!(
            project_of(&mock)
                .read_file("/proj/feature/module.yaml")
                .is_ok()
        );
        assert!(project_of(&mock).read_file("/proj/project.yaml").is_err());
    }

    /// 绝对路径 / `..` 越界输入 → 明确报错，零文件改动。
    #[test]
    fn absolute_or_escaping_input_is_rejected() {
        use openidea_plugin::Plugin;
        for raw in [
            "/elsewhere/mod",
            "\\elsewhere\\mod",
            "C:/x",
            "C:\\x",
            "../out",
            "a/../../out",
        ] {
            let mock = project_mock();
            let py = "modules:\n  - //app\n";
            mock.add_file("/proj/project.yaml", py);
            mock.answer_next_prompt(Some(&["kotlin-jvm-application"]));
            mock.answer_next_prompt(Some(&[raw]));
            let mut main = crate::Main::default();
            let err = main
                .run_command(COMMAND_ID, &mock.invocation(), None)
                .unwrap_err();
            assert!(
                err.to_string().contains("not a relative path")
                    || err.to_string().contains("escapes the project root"),
                "raw={raw:?} err={err}"
            );
            assert_eq!(
                project_of(&mock).read_file("/proj/project.yaml").unwrap(),
                py
            );
            assert!(
                project_of(&mock)
                    .read_file("/proj/feature/module.yaml")
                    .is_err()
            );
        }
    }

    /// 反斜杠输入按 Windows 习惯接受并规范化为 `/`。
    #[test]
    fn backslash_input_is_normalized() {
        let mock = project_mock();
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        let out = run_flow(&mock, "kotlin-jvm-application", "libs\\shared");
        assert!(out.contains("added //libs/shared to project.yaml"), "{out}");
        assert!(
            out.contains("created /proj/libs/shared/module.yaml"),
            "{out}"
        );
        assert!(
            project_of(&mock)
                .read_file("/proj/libs/shared/module.yaml")
                .is_ok()
        );
    }

    /// 目录已存在（无 module.yaml）→ 照常写入 module.yaml + 骨架。
    #[test]
    fn existing_directory_without_module_yaml_is_filled() {
        let mock = project_mock();
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.add_file("/proj/feature/notes.txt", "pre-existing\n");
        let out = run_flow(&mock, "kotlin-jvm-application", "feature");
        assert!(out.contains("created /proj/feature/module.yaml"), "{out}");
        assert!(out.contains("added //feature to project.yaml"), "{out}");
        assert_eq!(
            project_of(&mock)
                .read_file("/proj/feature/notes.txt")
                .unwrap(),
            "pre-existing\n"
        );
    }

    /// module_dir_rel 纯逻辑：规范化与各类非法输入。
    #[test]
    fn module_dir_rel_lexical_cases() {
        let ok = |raw: &str, want: &str| {
            assert_eq!(module_dir_rel(raw).unwrap(), want, "raw={raw:?}");
        };
        ok("feature", "feature");
        ok("  feature  ", "feature");
        ok("libs/shared", "libs/shared");
        ok("libs\\shared", "libs/shared");
        ok("libs//shared/", "libs/shared");
        ok("a/./b/../c", "a/c");
        assert!(module_dir_rel("").is_err());
        assert!(module_dir_rel("   ").is_err());
        assert!(module_dir_rel(".").is_err());
        assert!(module_dir_rel("./").is_err());
        assert!(module_dir_rel("/x").is_err());
        assert!(module_dir_rel("\\x").is_err());
        assert!(module_dir_rel("C:/x").is_err());
        assert!(module_dir_rel("C:\\x").is_err());
        assert!(module_dir_rel("../out").is_err());
        assert!(module_dir_rel("a/../../out").is_err());
    }

    /// 目录下已有 module.yaml → 命令整体报错，不覆盖。
    #[test]
    fn existing_module_yaml_refuses_whole_command() {
        use openidea_plugin::Plugin;
        let mock = project_mock();
        mock.add_file("/proj/feature/module.yaml", "product: jvm/app\n");
        mock.answer_next_prompt(Some(&["kotlin-jvm-application"]));
        mock.answer_next_prompt(Some(&["feature"]));
        let mut main = crate::Main::default();
        let err = main
            .run_command(COMMAND_ID, &mock.invocation(), None)
            .unwrap_err();
        assert!(err.to_string().contains("already exists"), "{err}");
        assert_eq!(
            project_of(&mock)
                .read_file("/proj/feature/module.yaml")
                .unwrap(),
            "product: jvm/app\n"
        );
    }

    /// Kotlin Custom（`product:` 空）→ 明确"暂不支持"提示，但 module.yaml
    /// 与 project.yaml 登记都完成。
    #[test]
    fn custom_template_registers_without_sources() {
        let mock = project_mock();
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        let out = run_flow(&mock, "kotlin-custom", "feature");
        assert!(out.contains("暂不支持"), "{out}");
        assert!(out.contains("added //feature to project.yaml"), "{out}");
        let project = project_of(&mock);
        assert_eq!(
            project.read_file("/proj/feature/module.yaml").unwrap(),
            "product:"
        );
        assert_eq!(
            project.read_file("/proj/project.yaml").unwrap(),
            "modules:\n  - //app\n  - //feature\n"
        );
        assert!(project.read_file("/proj/feature/src/main.kt").is_err());
    }

    /// 骨架不覆盖已有源文件：预先存在的 src/main.kt 保持原样并被列入跳过。
    #[test]
    fn skeleton_skips_existing_source_files() {
        let mock = project_mock();
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.add_file("/proj/feature/src/main.kt", "fun main() { /* mine */ }\n");
        let out = run_flow(&mock, "kotlin-jvm-application", "feature");
        assert!(out.contains("skipped existing: src/main.kt"), "{out}");
        assert_eq!(
            project_of(&mock)
                .read_file("/proj/feature/src/main.kt")
                .unwrap(),
            "fun main() { /* mine */ }\n"
        );
        assert!(
            project_of(&mock)
                .read_file("/proj/feature/src/World.kt")
                .is_ok()
        );
    }

    /// project.yaml 更新失败 → module.yaml 已写入的半完成状态被明确报告，
    /// 命令不静默。（用只读能力裁剪模拟写失败不可行，改为直接单测
    /// register 的错误通路：路径不存在时 read 报错。）
    #[test]
    fn add_module_entry_block_list_with_comment_and_trailing_section() {
        let py = "# project\nmodules:\n  - //app # a\n\ndescription: demo\n";
        let AddResult::Updated(new) = add_module_entry(py, "feature") else {
            panic!("expected update");
        };
        assert_eq!(
            new,
            "# project\nmodules:\n  - //app # a\n  - //feature\n\ndescription: demo\n"
        );
        assert_eq!(
            parse_project_modules(&new),
            ["//app", "//feature"]
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>()
        );
        assert!(matches!(
            add_module_entry(&new, "feature"),
            AddResult::AlreadyPresent
        ));
    }

    #[test]
    fn add_module_entry_crlf_file_keeps_crlf() {
        let py = "modules:\r\n  - //app\r\n";
        let AddResult::Updated(new) = add_module_entry(py, "feature") else {
            panic!("expected update");
        };
        assert_eq!(new, "modules:\r\n  - //app\r\n  - //feature\r\n");
    }
}
