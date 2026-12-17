//! Kotlin Modules 工具窗（`[[contributes.views]]` id = `kotlin-modules`），
//! 阶段一：只读树——项目 → 模块（product 标注）→ 库模块独立分组（官方
//! JetBrains 插件的模块面板形态；竞品实证 OpenIDEA views 可行）。
//!
//! 数据协议（SDK 07f28f1 核实）：宿主拉取式调 `Views::render(view)`，
//! 返回 `View::new(Body::Tree(items))`；`TreeItem` 平铺、`parent` 挂接父
//! key；节点双击回 `ViewEvent::Activate(key)`——这里用 `host::open_location`
//! 打开对应 module.yaml；配置文件变化时宿主侧 `host::refresh_view` 重拉。
//! 求值时机即 render 调用（宿主拉取才执行），无后台轮询，天然守 500ms
//! 调用预算；单次 render ≈ 1 次 read_project（project.yaml + N 个
//! module.yaml + catalog 的 IPC 读，dsm_mobile 6 模块实测量级毫秒级）。

use crate::model::{ProductKind, ToolchainProject};

/// plugin.toml 里声明的 view id（render/handle 按此分派）。
pub const VIEW_ID: &str = "kotlin-modules";

/// 根节点 key；模块节点 key 前缀（后接模块相对路径，`.` = 项目根自身）。
const ROOT_KEY: &str = "root";
const MODULE_PREFIX: &str = "module:";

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
/// 挂 Libraries 分组（官方形态；分组仅在有库模块时出现）。全展开。
pub fn tree_items(p: &ToolchainProject) -> Vec<openidea_plugin::views::TreeItem> {
    use openidea_plugin::views::TreeItem;

    let project_name = std::path::Path::new(&p.root)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.root.clone());

    let mut items = vec![
        TreeItem::new(ROOT_KEY, &project_name)
            .detail("Kotlin Toolchain project")
            .expandable(true),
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
            items.push(
                TreeItem::new(&format!("{MODULE_PREFIX}{rel}"), &m.id)
                    .parent(parent)
                    .detail(&product_label(&m.product, &m.platforms)),
            );
        };

    // 库模块分组先于 app 模块输出，顺序稳定（read_project 的发现顺序内部分别保序）。
    if !libs.is_empty() {
        items.push(
            TreeItem::new("libraries", "Libraries")
                .parent(ROOT_KEY)
                .expandable(true),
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
    fn plugin_toml_declares_the_moduletree_view_id() {
        // 与 runconfigs 的 plugin.toml 同步测试同思路：声明段的 id 必须等于
        // render/handle 分派用的常量，否则树永远 message。
        let toml = include_str!("../plugin.toml");
        let mut in_views = false;
        let mut ids = Vec::new();
        for line in toml.lines() {
            if line.starts_with("[[contributes.views]]") {
                in_views = true;
                continue;
            }
            if in_views && line.starts_with("[[") {
                in_views = false;
            }
            if in_views {
                if let Some(v) = line.trim_start().strip_prefix("id = \"") {
                    ids.push(v.trim_end_matches('"').to_string());
                }
            }
        }
        assert_eq!(
            ids,
            vec![VIEW_ID],
            "declared views must match moduletree::VIEW_ID"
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
}
