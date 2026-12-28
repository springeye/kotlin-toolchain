//! Kotlin Modules 页签（`[[contributes.views]]` id = `kotlin-modules`；与
//! Batch 7 依赖树 `kotlin-dependency-tree` 共享 `group = "kotlin-toolchain"`，
//! 宿主的视图组把它们合并为右侧同一个工具窗的两个页签，模块树是第一个
//! 成员即默认页签），阶段一：只读树——项目 → 模块（product 标注）→ 库模块
//! 独立分组（官方 JetBrains 插件的模块面板形态；竞品实证 OpenIDEA views
//! 可行）。
//! 阶段二：节点图标（IDE 内置名）、工具栏 refresh、Activate 定位 product
//! 行、依赖子节点懒加载（Expand/Collapse 事件驱动，状态存 host storage）。
//!
//! 数据协议（SDK 07f28f1 核实）：宿主拉取式调 `Views::render(view)`，
//! 返回 `View::new(Body::Tree(items))`；`TreeItem` 平铺、`parent` 挂接父
//! key；节点双击回 `ViewEvent::Activate(key)`——用 `host::open_location`
//! 打开对应 module.yaml 并停靠 product 行（line/col 0-based，宿主
//! api/mod.rs:4483 → runtimeUi.tsx:1061 实证生效）；`ViewEvent::Expand/
//! Collapse(key)` 回传展开/收起——模块子节点（依赖引用）仅在展开态输出，
//! 状态经 `host::storage` 持久（Main 是 unit struct，不用实例字段）；
//! `ViewEvent::Button("refresh")` → `host::refresh_view` 重拉。展开态节点
//! 重 render 输出子节点后需再收 Collapse 才回收。
//!
//! Select 联动（Activate → 原生 Project 树定位）经核实不可行：
//! `host::select_in_project_view` 要求插件声明原生 projectViewPane
//! （宿主 api/mod.rs:1472 project_view_pane，view=="project" 仅在插件有
//! panes 声明时放行）——本插件只有 HTML views，无 pane，调用必 Err。
//! 节点级 run 入口同理不可行：`ViewEvent` 无上下文菜单/节点 action 通道，
//! `TreeItem` 无 actions 字段——按红线不做 hack（工具栏全局 run 语义
//! 不对齐官方 per-module producer，也不做）。
//!
//! 求值时机即 render 调用（宿主拉取才执行），无后台轮询，天然守 500ms
//! 调用预算；展开态的依赖解析为单趟（每展开模块 1 次 module.yaml 读 +
//! 2 次 catalog 读，毫秒级），无逐引用重读放大（8fdcfc8 教训同型）。

use crate::model::{ProductKind, ToolchainProject};
use openidea_plugin::host;
use std::collections::{HashMap, HashSet};

/// plugin.toml 里声明的 view id（render/handle 按此分派）。
pub const VIEW_ID: &str = "kotlin-modules";

/// 根节点 key；模块节点 key 前缀（后接模块相对路径，`.` = 项目根自身）。
const ROOT_KEY: &str = "root";
const MODULE_PREFIX: &str = "module:";
/// 依赖引用子节点 key 前缀（`dep:<模块相对路径>:<序号>`）。
pub const DEPS_PREFIX: &str = "dep:";

/// 展开态的 storage 键：JSON 数组（展开的节点 key 列表）。Main 是 unit
/// struct，视图状态走 `host::storage` 持久，render/handle 都从这里读。
const EXPANDED_KEY: &str = "kotlin-toolchain/modules-view-expanded";

/// 节点图标（IDE 内置图标名，icons.tsx IconName union 确认："module"
/// 768/1538、"library" 1536；refresh 按钮名见 SDK views.rs:18 文档）。
const ICON_MODULE: &str = "module";
const ICON_LIBRARY: &str = "library";

/// 一个依赖引用子节点：`$libs.<key>`/`$catalog.<key>` 原样引用 + 解析出的
/// GAV（catalog 里查得到时）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepRef {
    pub key: String,
    pub label: String,
    pub detail: String,
}

/// 展开的节点 key 集合（storage 读；坏 JSON 视为空集，不 panic）。
pub fn expanded_keys() -> HashSet<String> {
    match host::storage::get(EXPANDED_KEY) {
        Ok(Some(json)) => serde_json::from_str::<Vec<String>>(&json)
            .map(|v| v.into_iter().collect())
            .unwrap_or_default(),
        _ => HashSet::new(),
    }
}

/// 更新一个节点的展开态并写回 storage。
pub fn set_expanded(key: &str, expanded: bool) {
    let mut keys = expanded_keys();
    if expanded {
        keys.insert(key.to_string());
    } else {
        keys.remove(key);
    }
    let list: Vec<&String> = keys.iter().collect();
    if let Ok(json) = serde_json::to_string(&list) {
        let _ = host::storage::set(EXPANDED_KEY, &json);
    }
}

/// 从 module.yaml 文本提取 catalog 引用子节点：全文本扫 `$libs.`/`$catalog.`
/// （parse_catalog_keys 复用，按 offset 回看前缀区分两种写法），GAV 用
/// catalog 表按 Gradle 段折叠匹配（completion::catalog_name_matches 复用，
/// 官方别名归一语义）。引用原样做 label；catalog 里查不到 GAV 时 detail
/// 只标来源，不猜坐标。
pub fn dep_refs(yaml_text: &str, module_rel: &str, gav: &[(String, String)]) -> Vec<DepRef> {
    dep_refs_with_lines(yaml_text, module_rel, gav)
        .into_iter()
        .map(|(dep, _)| dep)
        .collect()
}

/// [`dep_refs`] 的同源版本，附带每条引用在 `yaml_text` 中的 0-based 行号
/// （Search Everywhere 依赖条目跳 module.yaml 依赖行用）。
pub fn dep_refs_with_lines(
    yaml_text: &str,
    module_rel: &str,
    gav: &[(String, String)],
) -> Vec<(DepRef, u32)> {
    let mut out = Vec::new();
    for (idx, (key, offset)) in crate::model::parse_catalog_keys(yaml_text)
        .into_iter()
        .enumerate()
    {
        let bytes = yaml_text.as_bytes();
        let prefix = if bytes[offset..].starts_with(b"$libs.") {
            "$libs."
        } else {
            "$catalog."
        };
        let line = bytes[..offset.min(bytes.len())]
            .iter()
            .filter(|b| **b == b'\n')
            .count() as u32;
        // 折叠匹配：catalog 声明键与引用键段相等（ktor-server-core ↔ ktor.server.core）。
        let detail = gav
            .iter()
            .find(|(k, _)| crate::completion::catalog_name_matches(k, &key))
            .map(|(_, g)| g.clone())
            .unwrap_or_else(|| "catalog entry".to_string());
        out.push((
            DepRef {
                key: format!("{DEPS_PREFIX}{module_rel}:{idx}"),
                label: format!("{prefix}{key}"),
                detail,
            },
            line,
        ));
    }
    out
}

/// Product 一句话摘要：类型 + 平台列表（有则附）。
pub fn product_label(product: &Option<ProductKind>, platforms: &Option<Vec<String>>) -> String {
    let kind = match product {
        None => return "no product".to_string(),
        Some(k) => match k {
            ProductKind::JvmApp => "jvm/app",
            ProductKind::JvmLib => "jvm/lib",
            ProductKind::Kmp => "kmp/lib",
            ProductKind::Other(ty) => return ty.clone(),
        },
    };
    match platforms {
        Some(list) if !list.is_empty() => format!("{kind} · {}", list.join(", ")),
        _ => kind.to_string(),
    }
}

/// 是否模块节点 key（懒加载依赖解析只针对模块节点）。
pub fn is_module_key(key: &str) -> bool {
    key.starts_with(MODULE_PREFIX)
}

/// 从树节点 key 反推该模块 module.yaml 的绝对路径（`Activate` 打开用）。
/// `.` 表示项目根自身的单模块工程；无前缀的 key（根/分组节点）返回 None。
pub fn module_yaml_of(key: &str, root: &str) -> Option<String> {
    let rel = key.strip_prefix(MODULE_PREFIX)?;
    let root = root.trim_end_matches(['/', '\\']);
    let path = match rel {
        "." => "module.yaml".to_string(),
        _ => format!("{rel}/module.yaml"),
    };
    Some(format!("{root}/{path}"))
}

/// 构建只读树：根（项目名）→ 应用模块直接挂根，库模块（kmp/lib、jvm/lib）
/// 挂 Libraries 分组（官方形态；分组仅在有库模块时出现）。全展开——阶段一
/// 语义的包装（无依赖子节点、无收起态），既有测试的稳定入口。
#[cfg(test)]
pub fn tree_items(p: &ToolchainProject) -> Vec<openidea_plugin::views::TreeItem> {
    let expanded: HashSet<String> = p
        .modules
        .iter()
        .map(|m| {
            format!(
                "{MODULE_PREFIX}{}",
                if m.path.is_empty() {
                    "."
                } else {
                    m.path.as_str()
                }
            )
        })
        .chain([ROOT_KEY.to_string(), "libraries".to_string()])
        .collect();
    tree_items_expanded(p, &expanded, &HashMap::new())
}

/// 展开态核心：`expanded` 里的节点显示为展开；展开的模块节点输出依赖
/// 引用子节点（`deps` 按模块相对路径预解析，`.` = 根模块）。分组/根节点
/// 的子节点（分组结构）恒输出。
pub fn tree_items_expanded(
    p: &ToolchainProject,
    expanded: &HashSet<String>,
    deps: &HashMap<String, Vec<DepRef>>,
) -> Vec<openidea_plugin::views::TreeItem> {
    use openidea_plugin::views::TreeItem;

    let project_name = std::path::Path::new(&p.root)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.root.clone());

    let mut items = vec![
        TreeItem::new(ROOT_KEY, &project_name)
            .icon(ICON_MODULE)
            .detail("Kotlin Toolchain project")
            .expandable(expanded.contains(ROOT_KEY)),
    ];

    let (mut apps, mut libs) = (Vec::new(), Vec::new());
    for m in &p.modules {
        let is_lib = matches!(m.product, Some(ProductKind::Kmp | ProductKind::JvmLib));
        if is_lib {
            libs.push(m);
        } else {
            apps.push(m);
        }
    }

    let push_module =
        |items: &mut Vec<TreeItem>, parent: &str, m: &crate::model::ToolchainModule| {
            let rel = if m.path.is_empty() {
                "."
            } else {
                m.path.as_str()
            };
            let key = format!("{MODULE_PREFIX}{rel}");
            items.push(
                TreeItem::new(&key, &m.id)
                    .parent(parent)
                    .icon(ICON_MODULE)
                    .detail(&product_label(&m.product, &m.platforms))
                    .expandable(expanded.contains(&key)),
            );
            // 展开的模块把依赖引用列作子节点（收起态不输出，展开后经
            // refresh_view 重拉才出现）。
            if expanded.contains(&key) {
                if let Some(refs) = deps.get(rel) {
                    for r in refs {
                        items.push(
                            TreeItem::new(&r.key, &r.label)
                                .parent(&key)
                                .icon(ICON_LIBRARY)
                                .detail(&r.detail),
                        );
                    }
                }
            }
        };

    // 库模块分组先于 app 模块输出，顺序稳定（read_project 的发现顺序内部分别保序）。
    if !libs.is_empty() {
        items.push(
            TreeItem::new("libraries", "Libraries")
                .parent(ROOT_KEY)
                .icon(ICON_LIBRARY)
                .expandable(expanded.contains("libraries")),
        );
        for m in &libs {
            push_module(&mut items, "libraries", m);
        }
    }
    for m in &apps {
        push_module(&mut items, ROOT_KEY, m);
    }
    items
}

/// plugin.toml 中一条 `[[contributes.views]]` 声明的关键字段（测试用）。
#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ViewDecl {
    pub id: String,
    pub title: String,
    pub location: String,
    pub group: Option<String>,
}

/// 按行解析 plugin.toml 的 `[[contributes.views]]` 声明块（忽略注释行与
/// 其它表，避免把注释里提到的表名当成声明）。测试用。
#[cfg(test)]
pub(crate) fn view_declarations() -> Vec<ViewDecl> {
    let toml = include_str!("../plugin.toml");
    let mut out = Vec::new();
    let mut cur: Option<ViewDecl> = None;
    let field = |line: &str, name: &str| -> Option<String> {
        let rest = line.strip_prefix(name)?;
        if !rest.starts_with(char::is_whitespace) && !rest.starts_with('=') {
            return None;
        }
        let value = rest.trim_start().strip_prefix('=')?.trim();
        value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .map(str::to_string)
    };
    for raw in toml.lines() {
        let line = raw.trim();
        if line.starts_with('#') {
            continue;
        }
        if line == "[[contributes.views]]" {
            if let Some(decl) = cur.take() {
                out.push(decl);
            }
            cur = Some(ViewDecl {
                id: String::new(),
                title: String::new(),
                location: String::new(),
                group: None,
            });
            continue;
        }
        if line.starts_with('[') {
            if let Some(decl) = cur.take() {
                out.push(decl);
            }
            continue;
        }
        let Some(decl) = cur.as_mut() else {
            continue;
        };
        if let Some(v) = field(line, "id") {
            decl.id = v;
        } else if let Some(v) = field(line, "title") {
            decl.title = v;
        } else if let Some(v) = field(line, "location") {
            decl.location = v;
        } else if let Some(v) = field(line, "group") {
            decl.group = Some(v);
        }
    }
    if let Some(decl) = cur.take() {
        out.push(decl);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{parse_module_yaml, read_project};

    fn module_of(dir: &str, yaml: &str) -> crate::model::ToolchainModule {
        parse_module_yaml(yaml, &format!("{dir}/module.yaml")).expect("parse")
    }

    #[test]
    fn app_and_library_modules_are_grouped_with_product_labels() {
        let app = module_of(
            "androidApp",
            "product: {type: kmp/lib, platforms: [android, ios]}\n",
        );
        // 上面是库形态；再造一个真 app 与一个 jvm 库。
        let jvm_app = module_of("app", "product: jvm/app\n");
        let jvm_lib = module_of("core", "product: jvm/lib\n");
        let project = crate::model::ToolchainProject {
            root: "/p/demo".into(),
            modules: vec![app, jvm_app, jvm_lib],
            catalog_keys: vec![],
            errors: vec![],
        };
        let items = tree_items(&project);
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert!(
            labels.contains(&"Libraries"),
            "library group present: {labels:?}"
        );
        let libraries = items
            .iter()
            .find(|i| i.key == "libraries")
            .expect("libraries node");
        // 分组节点之下只挂库模块（kmp/lib 与 jvm/lib）。
        let lib_children: Vec<&str> = items
            .iter()
            .filter(|i| i.parent.as_deref() == Some("libraries"))
            .map(|i| i.label.as_str())
            .collect();
        assert_eq!(
            lib_children.len(),
            2,
            "two library modules: {lib_children:?}"
        );
        let _ = libraries;
        // app 直接挂根。
        let root_children: Vec<&str> = items
            .iter()
            .filter(|i| i.parent.as_deref() == Some(ROOT_KEY))
            .map(|i| i.label.as_str())
            .collect();
        assert!(
            root_children.contains(&"app"),
            "jvm/app under root: {root_children:?}"
        );
        assert!(
            !root_children.contains(&"androidApp"),
            "kmp/lib not under root"
        );
        // product 标注带平台。
        let kmp = items
            .iter()
            .find(|i| i.label == "androidApp")
            .expect("kmp node");
        assert_eq!(kmp.detail.as_deref(), Some("kmp/lib · android, ios"));
    }

    #[test]
    fn no_library_group_when_all_modules_are_apps() {
        let app = module_of("app", "product: jvm/app\n");
        let project = crate::model::ToolchainProject {
            root: "/p/only".into(),
            modules: vec![app],
            catalog_keys: vec![],
            errors: vec![],
        };
        let items = tree_items(&project);
        assert!(items.iter().all(|i| i.key != "libraries"));
        assert_eq!(
            items
                .iter()
                .find(|i| i.key == ROOT_KEY)
                .map(|i| i.label.as_str()),
            Some("only")
        );
    }

    #[test]
    fn root_single_module_uses_dot_key_and_opens_root_module_yaml() {
        // 单模块工程（根目录 module.yaml，path 为空）→ key 用 "."。
        let text = "product: jvm/app\n";
        let m = crate::model::ToolchainModule {
            id: "demo".into(),
            path: String::new(),
            product: Some(ProductKind::JvmApp),
            platforms: None,
            product_span: None,
        };
        let _ = parse_module_yaml(text, "module.yaml").expect("parse sanity");
        let project = crate::model::ToolchainProject {
            root: "/p/demo".into(),
            modules: vec![m],
            catalog_keys: vec![],
            errors: vec![],
        };
        let items = tree_items(&project);
        // 根节点与单模块 label 同名（都是目录名）：必须按 parent 区分。
        let node = items
            .iter()
            .find(|i| i.label == "demo" && i.parent.as_deref() == Some(ROOT_KEY))
            .expect("module node");
        assert_eq!(node.key, "module:.");
        assert_eq!(
            module_yaml_of(&node.key, "/p/demo").as_deref(),
            Some("/p/demo/module.yaml")
        );
    }

    #[test]
    fn module_yaml_of_resolves_nested_path_and_rejects_non_module_keys() {
        assert_eq!(
            module_yaml_of("module:shared", "/w").as_deref(),
            Some("/w/shared/module.yaml")
        );
        assert_eq!(module_yaml_of(ROOT_KEY, "/w"), None);
        assert_eq!(module_yaml_of("libraries", "/w"), None);
    }

    #[test]
    fn product_label_covers_kinds() {
        let none = None;
        assert_eq!(product_label(&none, &None), "no product");
        let kmp = Some(ProductKind::Kmp);
        let plats = Some(vec!["android".into(), "jvm".into()]);
        assert_eq!(product_label(&kmp, &plats), "kmp/lib · android, jvm");
        assert_eq!(product_label(&kmp, &None), "kmp/lib");
        let other = Some(ProductKind::Other("wasm/lib".into()));
        assert_eq!(product_label(&other, &None), "wasm/lib");
    }

    #[test]
    fn plugin_toml_declares_one_grouped_tool_window_with_two_tabs() {
        // 与 runconfigs 的 plugin.toml 同步测试同思路：声明段的 id 必须等于
        // render/handle 分派用的常量；三个视图共享同一个 group，宿主把它们
        // 合并成一个右侧工具窗（页签：Kotlin Modules / Kotlin Dependencies /
        // Kotlin Show），第一个成员（模块树）是默认页签、决定工具窗的
        // 标题/图标/位置。
        let views = view_declarations();
        assert_eq!(
            views.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(),
            vec![VIEW_ID, crate::depview::VIEW_ID, crate::showview::VIEW_ID],
            "declared views must match moduletree + depview + showview VIEW_IDs"
        );
        assert_eq!(views[0].title, "Kotlin Modules");
        assert_eq!(views[1].title, "Kotlin Dependencies");
        assert_eq!(views[2].title, "Kotlin Show");
        for v in &views {
            assert_eq!(v.location, "right", "{}", v.id);
        }
        let group = views[0]
            .group
            .as_deref()
            .expect("Kotlin Modules view must declare a group");
        assert!(!group.is_empty());
        assert_eq!(
            views[1].group.as_deref(),
            Some(group),
            "both views must share one group so the host shows one tool window"
        );
    }

    #[test]
    fn read_project_feeds_tree_end_to_end() {
        // 端到端：mock read 供 project.yaml + 两个 module.yaml → 树完整形态。
        let root = "/p/e2e";
        let files: Vec<(&str, String)> = vec![
            ("project.yaml", "modules: [//app, //shared]\n".into()),
            ("app/module.yaml", "product: jvm/app\n".into()),
            ("shared/module.yaml", "product: kmp/lib\n".into()),
        ];
        let read = |p: &str| {
            files
                .iter()
                .find(|(f, _)| p.ends_with(*f))
                .map(|(_, t)| t.clone())
        };
        let project = read_project(root, &read);
        let items = tree_items(&project);
        let libs = items
            .iter()
            .find(|i| i.key == "libraries")
            .expect("libraries");
        let lib_mod = items
            .iter()
            .find(|i| i.parent.as_deref() == Some("libraries"))
            .expect("lib module");
        assert_eq!(lib_mod.label, "shared");
        let _ = libs;
        let app = items.iter().find(|i| i.label == "app").expect("app node");
        assert_eq!(
            module_yaml_of(&app.key, root).as_deref(),
            Some("/p/e2e/app/module.yaml")
        );
    }

    // ---- 阶段二 ----

    use std::collections::HashMap as TestHashMap;
    use std::collections::HashSet as TestHashSet;

    fn module_node<'a>(
        items: &'a [openidea_plugin::views::TreeItem],
        rel: &str,
    ) -> &'a openidea_plugin::views::TreeItem {
        items
            .iter()
            .find(|i| i.key == format!("module:{rel}") && i.parent.is_some())
            .expect("module node")
    }

    #[test]
    fn collapsed_module_has_no_dep_children_and_expanded_shows_them() {
        let app = module_of("app", "product: jvm/app\ndependencies:\n  - $libs.ktor\n");
        let project = crate::model::ToolchainProject {
            root: "/p/demo".into(),
            modules: vec![app],
            catalog_keys: vec![],
            errors: vec![],
        };
        let gav = vec![("ktor".to_string(), "io.ktor:ktor-core:3.2.0".to_string())];
        let mut deps = TestHashMap::new();
        deps.insert(
            "app".to_string(),
            dep_refs("dependencies:\n  - $libs.ktor\n", "app", &gav),
        );

        // 收起：模块节点无子节点、不显示展开态。
        let collapsed = TestHashSet::new();
        let items = tree_items_expanded(&project, &collapsed, &deps);
        let node = module_node(&items, "app");
        assert!(!node.expanded, "collapsed module");
        assert!(
            !items
                .iter()
                .any(|i| i.parent.as_deref() == Some("module:app")),
            "no dep children when collapsed"
        );

        // 展开：输出一个依赖子节点，label 原样引用、detail 是解析出的 GAV。
        let mut expanded = TestHashSet::new();
        expanded.insert("module:app".to_string());
        expanded.insert(ROOT_KEY.to_string());
        let items = tree_items_expanded(&project, &expanded, &deps);
        let node = module_node(&items, "app");
        assert!(node.expanded, "expanded module");
        assert_eq!(node.icon.as_deref(), Some(ICON_MODULE));
        let dep = items
            .iter()
            .find(|i| i.parent.as_deref() == Some("module:app"))
            .expect("dep child");
        assert_eq!(dep.label, "$libs.ktor");
        assert_eq!(dep.detail.as_deref(), Some("io.ktor:ktor-core:3.2.0"));
        assert_eq!(dep.key, "dep:app:0");
        assert_eq!(dep.icon.as_deref(), Some(ICON_LIBRARY));
        let _ = &project;
    }

    #[test]
    fn dep_refs_fold_gradle_alias_segments_for_gav_lookup() {
        // catalog 声明键 kebab（ktor-server-core）↔ 引用点分（$libs.ktor.server.core）。
        let gav = vec![(
            "ktor-server-core".to_string(),
            "io.ktor:ktor-server-core:3.2.0".to_string(),
        )];
        let refs = dep_refs("dependencies:\n  - $libs.ktor.server.core\n", "app", &gav);
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].label, "$libs.ktor.server.core");
        assert_eq!(refs[0].detail, "io.ktor:ktor-server-core:3.2.0");
        // 查不到的键只标来源，不猜坐标。
        let miss = dep_refs("dependencies:\n  - $libs.unknown.lib\n", "app", &gav);
        assert_eq!(miss[0].detail, "catalog entry");
        // $catalog. 前缀保留原样。
        let cat = dep_refs("dependencies:\n  - $catalog.ktor\n", "app", &gav);
        assert_eq!(cat[0].label, "$catalog.ktor");
    }

    #[test]
    fn expanded_keys_roundtrip_through_storage() {
        // mock storage 在测试运行器内可用（lib.rs storage 测试先例）；直接
        // 驱动 set/读回，坏 JSON 由 expanded_keys 兜底为空集。
        let _mock = openidea_plugin::mock::MockHost::install();
        crate::host::storage::set(EXPANDED_KEY, r#"["module:app","libraries"]"#).unwrap();
        let keys = expanded_keys();
        assert!(keys.contains("module:app") && keys.contains("libraries"));
        crate::host::storage::set(EXPANDED_KEY, "not json").unwrap();
        assert!(expanded_keys().is_empty(), "bad JSON treated as empty");
        crate::host::storage::set(EXPANDED_KEY, "[]").unwrap();
        assert!(expanded_keys().is_empty());
    }

    #[test]
    fn root_and_library_group_expand_state_follows_input() {
        let app = module_of("app", "product: jvm/app\n");
        let lib = module_of("shared", "product: kmp/lib\n");
        let project = crate::model::ToolchainProject {
            root: "/p/g".into(),
            modules: vec![app, lib],
            catalog_keys: vec![],
            errors: vec![],
        };
        let mut expanded = TestHashSet::new();
        expanded.insert(ROOT_KEY.to_string());
        expanded.insert("libraries".to_string());
        let items = tree_items_expanded(&project, &expanded, &TestHashMap::new());
        let root = items.iter().find(|i| i.key == ROOT_KEY).expect("root");
        assert!(root.expanded && root.icon.as_deref() == Some(ICON_MODULE));
        let libs = items.iter().find(|i| i.key == "libraries").expect("libs");
        assert!(libs.expanded && libs.icon.as_deref() == Some(ICON_LIBRARY));

        let empty = TestHashSet::new();
        let items = tree_items_expanded(&project, &empty, &TestHashMap::new());
        let root = items.iter().find(|i| i.key == ROOT_KEY).expect("root");
        assert!(!root.expanded, "collapsed root when not in set");
    }
}
