//! "Kotlin Toolchain" tool-window tree (Task 11).
//!
//! One declared `[[contributes.views]]` (`kotlin-structure`): the project as
//! the root, one node per parsed module (label = module id, detail = product
//! tag), a product/platform child under each module, and one error node per
//! module.yaml/project.yaml that `model::read_project` failed to parse. Only
//! fields the 0.14.1 manifest actually declares are shown — no invented
//! metadata.
//!
//! Decorations: the plugin's declared `[[contributes.fileIcons]]` ids are
//! applied by exact path (`host::set_file_icon`, set `kotlin-toolchain`) to
//! every `module.yaml` / the root `project.yaml`, and modules with a
//! `src/test` directory get a tree badge `T` (`host::set_file_decoration`).

use crate::model::{self, ProductKind, ToolchainProject};
use openidea_plugin::views::{Body, TreeItem, View, ViewEvent, Viewport, Views};
use openidea_plugin::{Error, FileDecoration, FileKind, Invocation};

/// The view id declared in `plugin.toml` (`[[contributes.views]] id`).
pub const TREE_VIEW_ID: &str = "kotlin-structure";
/// The `[[contributes.fileIcons]]`-backed tree icon set this plugin owns.
pub const ICON_SET: &str = "kotlin-toolchain";
/// Icon ids declared in `[[contributes.fileIcons]]`.
pub const ICON_PROJECT: &str = "kt-project";
pub const ICON_MODULE: &str = "kt-module";

/// Short tag shown as a module node's detail for its `product`.
pub fn product_label(kind: &ProductKind) -> String {
    match kind {
        ProductKind::JvmApp => "jvm/app".into(),
        ProductKind::JvmLib => "jvm/lib".into(),
        ProductKind::Kmp => "kmp".into(),
        ProductKind::Other(raw) => raw.clone(),
    }
}

/// The module directory of one `model::read_project` error, if it names a
/// module.yaml/project.yaml under `root` (`"parsing <root>/<rel>/module.yaml:
/// <yaml error>"` → `<rel>`; the root's own file → `""`).
pub fn error_module_rel(error: &str, root: &str) -> Option<String> {
    let rest = error.strip_prefix("parsing ")?;
    let path = rest.split_once(": ")?.0;
    let path = path.strip_prefix(root)?.trim_start_matches(['/', '\\']);
    let dir = path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    match path.rsplit('/').next() {
        Some("module.yaml") | Some("project.yaml") => Some(dir.to_string()),
        _ => None,
    }
}

/// Renders the whole tree (the host expands/collapses via [`ViewEvent`], so
/// every level ships expanded).
pub fn render_tree(project: &ToolchainProject) -> Body {
    let root_label = std::path::Path::new(&project.root)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "项目".into());
    let mut items = vec![
        TreeItem::new("project", &root_label).icon(ICON_PROJECT).expandable(true),
    ];
    for module in &project.modules {
        let key = format!("module:{}", module.id);
        let mut item = TreeItem::new(&key, &module.id).parent("project").expandable(true);
        if let Some(product) = &module.product {
            item = item.detail(&product_label(product));
        }
        items.push(item);
        if let Some(product) = &module.product {
            items.push(
                TreeItem::new(&format!("product:{}", module.id), &product_label(product))
                    .parent(&key),
            );
        }
    }
    for (index, error) in project.errors.iter().enumerate() {
        let rel = error_module_rel(error, &project.root).unwrap_or_default();
        let label = if rel.is_empty() {
            "项目描述（解析错误）".to_string()
        } else {
            format!("{rel}（解析错误）")
        };
        items.push(
            TreeItem::new(&format!("error:{index}"), &label)
                .parent("project")
                .detail("YAML 解析失败"),
        );
    }
    Body::Tree(items)
}

/// Refreshes the path-based file icons for one project's manifests. Failures
/// (e.g. the window closed mid-render) are returned as messages for the caller.
pub fn refresh_file_icons(root: &str, project: &ToolchainProject) -> Vec<String> {
    let mut errors = Vec::new();
    let project_yaml = format!("{root}/project.yaml");
    if let Err(e) = openidea_plugin::host::set_file_icon(&project_yaml, ICON_SET, ICON_PROJECT, Some("Kotlin Toolchain 项目")) {
        errors.push(e.to_string());
    }
    for module in &project.modules {
        let path = if module.path.is_empty() {
            format!("{root}/module.yaml")
        } else {
            format!("{root}/{}/module.yaml", module.path)
        };
        if let Err(e) = openidea_plugin::host::set_file_icon(&path, ICON_SET, ICON_MODULE, Some("Kotlin Toolchain 模块")) {
            errors.push(e.to_string());
        }
    }
    errors
}

/// Badges modules that hold a `src/test` directory with a tree badge `T`.
pub fn refresh_test_badges(project: &openidea_plugin::Project, root: &str, modules: &[model::ToolchainModule]) {
    for module in modules {
        let dir = if module.path.is_empty() {
            format!("{root}/src/test")
        } else {
            format!("{root}/{}/src/test", module.path)
        };
        if matches!(project.stat(&dir), Ok(stat) if stat.kind == FileKind::Directory) {
            let _ = openidea_plugin::host::set_file_decoration(
                &dir.trim_end_matches("/src/test").to_string(),
                ICON_SET,
                &FileDecoration { badge: Some("T".into()), style: "info".into(), tooltip: Some("含测试".into()) },
            );
        }
    }
}

impl Views for crate::Main {
    fn render(&mut self, view: &str, _viewport: Option<Viewport>, ctx: &Invocation) -> Result<View, Error> {
        // P2②（计划二 Task 3）：show 家族视图（kotlin show 输出树）。
        if view == crate::showcmd::SHOW_VIEW_ID {
            return crate::showcmd::render(ctx, self.show_tab.get());
        }
        if view != TREE_VIEW_ID {
            return Err(format!("unknown view {view}").into());
        }
        let project = ctx.project().ok_or("视图需要在打开的项目窗口中使用")?;
        let root = project.root().ok().unwrap_or_default();
        let read = |path: &str| -> Option<String> { project.read_file(path).ok() };
        if !crate::is_toolchain_project(&root, &read) {
            return Ok(View::message("当前项目不是 Kotlin Toolchain 项目"));
        }
        let parsed = model::read_project(&root, &read);
        for error in refresh_file_icons(&root, &parsed) {
            openidea_plugin::host::notify(openidea_plugin::NotificationLevel::Warning, "Kotlin Toolchain", &error);
        }
        refresh_test_badges(&project, &root, &parsed.modules);
        Ok(View::new(render_tree(&parsed)))
    }

    fn handle(&mut self, _view: &str, event: ViewEvent, ctx: &Invocation) -> Result<(), Error> {
        if _view == crate::showcmd::SHOW_VIEW_ID {
            // 工具栏刷新按钮：重渲染（render 每次重新拉取 CLI）。
            if let ViewEvent::Button(id) = &event {
                if id == crate::showcmd::REFRESH_BUTTON {
                    openidea_plugin::host::refresh_view(crate::showcmd::SHOW_VIEW_ID);
                }
            }
            return Ok(());
        }
        if let ViewEvent::Activate(key) = &event {
            if let Some(id) = key.strip_prefix("module:") {
                if let Some(project) = ctx.project() {
                    let root = project.root().ok().unwrap_or_default();
                    let path = if root.is_empty() || id == std::path::Path::new(&root)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .as_deref()
                        .unwrap_or("")
                    {
                        format!("{}/module.yaml", root)
                    } else {
                        format!("{root}/{id}/module.yaml")
                    };
                    openidea_plugin::host::open_location(&path, 0, 0)?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn project(root: &str, modules: Vec<model::ToolchainModule>, errors: Vec<String>) -> ToolchainProject {
        ToolchainProject { root: root.into(), modules, catalog_keys: Vec::new(), errors }
    }

    fn module(id: &str, path: &str, product: Option<ProductKind>) -> model::ToolchainModule {
        model::ToolchainModule { id: id.into(), path: path.into(), product, platforms: None, product_span: None }
    }

    fn labels(body: &Body) -> Vec<String> {
        match body {
            Body::Tree(items) => items.iter().map(|i| i.label.clone()).collect(),
            _ => panic!("expected tree"),
        }
    }

    #[test]
    fn product_labels_match_manifest_values() {
        assert_eq!(product_label(&ProductKind::JvmApp), "jvm/app");
        assert_eq!(product_label(&ProductKind::JvmLib), "jvm/lib");
        assert_eq!(product_label(&ProductKind::Kmp), "kmp");
        assert_eq!(product_label(&ProductKind::Other("custom".into())), "custom");
    }

    #[test]
    fn error_module_rel_extracts_module_directory() {
        assert_eq!(
            error_module_rel("parsing /p/app/module.yaml: bad yaml", "/p"),
            Some("app".to_string())
        );
        assert_eq!(
            error_module_rel("parsing /p/project.yaml: bad yaml", "/p"),
            Some("".to_string())
        );
        assert_eq!(error_module_rel("something else", "/p"), None);
    }

    #[test]
    fn render_tree_lists_project_modules_products_and_errors() {
        let parsed = project(
            "/p",
            vec![module("app", "app", Some(ProductKind::JvmApp))],
            vec!["parsing /p/lib/module.yaml: bad".into()],
        );
        let body = render_tree(&parsed);
        assert_eq!(
            labels(&body),
            ["p", "app", "jvm/app", "lib（解析错误）"]
        );
        if let Body::Tree(items) = &body {
            assert_eq!(items[0].key, "project");
            assert!(items[0].expandable);
            assert_eq!(items[1].parent.as_deref(), Some("project"));
            assert_eq!(items[1].detail.as_deref(), Some("jvm/app"));
            assert_eq!(items[2].parent.as_deref(), Some("module:app"));
            assert_eq!(items[3].detail.as_deref(), Some("YAML 解析失败"));
        }
    }

    #[test]
    fn module_without_product_has_no_product_child() {
        let parsed = project("/p", vec![module("core", "core", None)], vec![]);
        assert_eq!(labels(&render_tree(&parsed)), ["p", "core"]);
    }

    #[test]
    fn mock_host_render_and_activate_open_module_yaml() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/project.yaml", "modules:\n  - app\n");
        mock.add_file("/proj/app/module.yaml", "product: jvm/app\n");
        mock.add_dir("/proj/app/src/test");

        let mut main = crate::Main::default();
        let view = main.render(TREE_VIEW_ID, None, &mock.invocation()).unwrap();
        assert_eq!(
            labels(&view.body),
            ["proj", "app", "jvm/app"]
        );
        // File icons landed on both manifests, test badge on the module dir's parent.
        let icons = mock.file_icons();
        assert_eq!(
            icons.get(&(ICON_SET.into(), "/proj/project.yaml".into())).map(|(icon, _)| icon.as_str()),
            Some(ICON_PROJECT)
        );
        assert_eq!(
            icons.get(&(ICON_SET.into(), "/proj/app/module.yaml".into())).map(|(icon, _)| icon.as_str()),
            Some(ICON_MODULE)
        );
        let badges = mock.file_decorations();
        assert_eq!(
            badges.get(&(ICON_SET.into(), "/proj/app".into())).map(|d| d.badge.clone()),
            Some(Some("T".into()))
        );

        main.handle(TREE_VIEW_ID, ViewEvent::Activate("module:app".into()), &mock.invocation()).unwrap();
        assert_eq!(mock.opened_locations(), [("/proj/app/module.yaml".to_string(), 0u32, 0u32)]);

        assert!(main.render("other", None, &mock.invocation()).is_err());
    }

    #[test]
    fn mock_host_message_for_non_toolchain_project() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/empty"));
        let mut main = crate::Main::default();
        let view = main.render(TREE_VIEW_ID, None, &mock.invocation()).unwrap();
        match view.body {
            Body::Message(text) => assert!(text.contains("不是 Kotlin Toolchain 项目")),
            _ => panic!("expected message"),
        }
        let _ = BTreeMap::<String, String>::new();
    }
}
