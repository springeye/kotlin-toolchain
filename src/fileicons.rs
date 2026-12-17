//! Project-tree icons for Kotlin Toolchain modules (2026-12-17 用户需求).
//!
//! Two layers, both backed by `[[contributes.fileIcons]]` in plugin.toml:
//!
//! 1. Static (filename patterns): every Amper config file carries the
//!    upstream Kotlin Toolchain logo (`icons/module-yaml.svg`, taken verbatim
//!    from JetBrains/kotlin-toolchain `.dokka/logo-icon.svg`, Apache-2.0 —
//!    see NOTICE). The pattern set mirrors the upstream
//!    `FileUtilsKt.isAmperFile` / `AmperIconProvider` exactly: `module.yaml`,
//!    `project.yaml`, `plugin.yaml` and `*.module-template.yaml` (upstream
//!    matches case-insensitively; the host's pattern matcher is
//!    case-insensitive too). The host matches file names itself; no plugin
//!    code runs.
//!
//! 2. Dynamic (module directories): each directory holding a recognized
//!    `module.yaml` shows the icon of the module's platform — the very same
//!    mapping the Run tool window already uses
//!    ([`crate::runconfigs::config_type`], single source of truth). The
//!    entries are pushed through `host::set_file_icons` (API 1.8): one call
//!    replaces the whole set, so all open projects are aggregated into a
//!    single push (a per-project push would drop the others' entries — the
//!    host retains nothing else under the set id).
//!
//! Budget discipline: refresh runs only on activate and config-file change
//! events (never per keystroke); a last-pushed memo skips identical pushes,
//! so repeated event bursts cost one in-memory comparison.

use crate::model::{ToolchainModule, ToolchainProject, read_project};
use crate::runconfigs;
use openidea_plugin::host;
use std::sync::Mutex;

/// plugin.toml 的 `[[contributes.fileIcons]]` 声明须覆盖的全部图标 id
/// （静态 1 个 + 动态 9 个）。单测守护两侧一致。
pub const FILE_ICON_IDS: [&str; 10] = [
    "kt-module-yaml",
    "kt-android",
    "kt-ios",
    "kt-jvm",
    "kt-macos",
    "kt-linux",
    "kt-windows",
    "kt-wasm-js",
    "kt-js",
    "kt-kotlin",
];

/// 静态文件名模式（plugin.toml `kt-module-yaml` 的 patterns）。
/// 与官方 `FileUtilsKt.isAmperFile` 四类文件名一一对应（大小写不敏感匹配）。
pub const STATIC_PATTERNS: [&str; 4] = [
    "module.yaml",
    "project.yaml",
    "plugin.yaml",
    "*.module-template.yaml",
];

/// 模块目录的图标 id：与 run 配置类型同源（`runconfigs::config_type`）。
/// kmp/lib、jvm/lib、未知 product → 通用 `kt-kotlin`，不为库模块猜测平台。
pub fn icon_id_for(m: &ToolchainModule) -> &'static str {
    runconfigs::config_type(m)
}

/// 模块目录绝对路径（`cwd_for` 同语义：根模块 = 项目根本身；相对段统一 `/`）。
pub fn dir_of(root: &str, m: &ToolchainModule) -> String {
    let root = root.trim_end_matches(['/', '\\']);
    if m.path.is_empty() {
        root.to_string()
    } else {
        format!("{root}/{}", m.path.replace('\\', "/"))
    }
}

/// 一个项目的 (目录, 图标) 清单：纯函数，read 注入供测试。
pub fn items_for_project(
    root: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<(String, String)> {
    let project = read_project(root, read);
    icon_items(root, &project)
}

/// [`items_for_project`] 的核心：从已解析的工程构建 (目录, 图标) 清单。
pub fn icon_items(root: &str, p: &ToolchainProject) -> Vec<(String, String)> {
    p.modules
        .iter()
        .map(|m| {
            let id = icon_id_for(m);
            (dir_of(root, m), id.to_string())
        })
        .collect()
}

/// 上次推送内容（聚合所有打开工程），跳过相同内容的重复推送。
static LAST: Mutex<Option<Vec<(String, String)>>> = Mutex::new(None);

/// 两次推送是否不同（目录-图标序对视为集合，顺序无关）。
fn differs(prev: &[(String, String)], next: &[(String, String)]) -> bool {
    if prev.len() != next.len() {
        return true;
    }
    let a: std::collections::BTreeMap<&str, &str> =
        prev.iter().map(|(p, i)| (p.as_str(), i.as_str())).collect();
    let b: std::collections::BTreeMap<&str, &str> =
        next.iter().map(|(p, i)| (p.as_str(), i.as_str())).collect();
    a != b
}

/// 聚合所有打开工程的模块目录图标并整集推送（API 1.8）。best-effort：
/// 任何宿主错误只落 eprintln 诊断，不打断调用方（activate/事件处理）。
pub fn refresh_all() {
    let projects = match host::projects() {
        Ok(list) => list,
        Err(e) => {
            eprintln!("fileicons: host::projects failed: {e:?}");
            return;
        }
    };
    let mut items = Vec::new();
    for project in &projects {
        let root = project.root().unwrap_or_default();
        let read = |p: &str| project.read_file(p).ok();
        items.extend(items_for_project(&root, &read));
    }
    let unchanged = {
        let guard = LAST.lock().expect("fileicons memo poisoned");
        guard
            .as_ref()
            .map(|prev| !differs(prev, &items))
            .unwrap_or(false)
    };
    if unchanged {
        return;
    }
    match host::set_file_icons("toolchain-modules", &items) {
        Ok(()) => {
            let mut guard = LAST.lock().expect("fileicons memo poisoned");
            *guard = Some(items);
        }
        Err(e) => {
            // 宿主 <1.8 会拒绝整次调用：不更新 memo，留待下次重试。
            eprintln!("fileicons: set_file_icons failed: {e:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ProductKind;

    fn module(dir: &str, product: Option<ProductKind>) -> ToolchainModule {
        ToolchainModule {
            id: dir.rsplit('/').next().unwrap_or(dir).to_string(),
            path: dir.to_string(),
            product,
            platforms: None,
            product_span: None,
        }
    }

    #[test]
    fn icon_ids_follow_the_runconfig_platform_mapping() {
        let android = module("androidApp", Some(ProductKind::Other("android/app".into())));
        let kmp = module("shared", Some(ProductKind::Kmp));
        let jvm_app = module("app", Some(ProductKind::JvmApp));
        let unknown = module("weird", Some(ProductKind::Other("wasm/lib".into())));
        assert_eq!(icon_id_for(&android), "kt-android");
        assert_eq!(
            icon_id_for(&kmp),
            "kt-kotlin",
            "library products keep the generic icon"
        );
        assert_eq!(icon_id_for(&jvm_app), "kt-jvm");
        assert_eq!(icon_id_for(&unknown), "kt-kotlin");
    }

    #[test]
    fn dir_of_joins_root_and_normalizes_separators() {
        let m = module("app", Some(ProductKind::JvmApp));
        assert_eq!(dir_of("/w/demo", &m), "/w/demo/app");
        let nested = ToolchainModule {
            path: "app\\sub".into(),
            id: "sub".into(),
            product: None,
            platforms: None,
            product_span: None,
        };
        assert_eq!(dir_of("/w/demo", &nested), "/w/demo/app/sub");
        let root_mod = ToolchainModule {
            path: String::new(),
            id: "demo".into(),
            product: None,
            platforms: None,
            product_span: None,
        };
        assert_eq!(dir_of("/w/demo/", &root_mod), "/w/demo");
    }

    #[test]
    fn icon_items_maps_every_module_once() {
        let project = ToolchainProject {
            root: "/p/demo".into(),
            modules: vec![
                module("androidApp", Some(ProductKind::Other("android/app".into()))),
                module("shared", Some(ProductKind::Kmp)),
            ],
            catalog_keys: vec![],
            errors: vec![],
        };
        let items = icon_items("/p/demo", &project);
        assert_eq!(
            items,
            vec![
                ("/p/demo/androidApp".to_string(), "kt-android".to_string()),
                ("/p/demo/shared".to_string(), "kt-kotlin".to_string()),
            ]
        );
    }

    #[test]
    fn items_for_project_reads_yaml_end_to_end() {
        let files: Vec<(&str, String)> = vec![
            ("project.yaml", "modules: [//app, //shared]\n".into()),
            ("app/module.yaml", "product: android/app\n".into()),
            ("shared/module.yaml", "product: kmp/lib\n".into()),
        ];
        let read = |p: &str| {
            files
                .iter()
                .find(|(f, _)| p.ends_with(*f))
                .map(|(_, t)| t.clone())
        };
        let items = items_for_project("/p/e2e", &read);
        assert!(items.contains(&("/p/e2e/app".to_string(), "kt-android".to_string())));
        assert!(items.contains(&("/p/e2e/shared".to_string(), "kt-kotlin".to_string())));
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn differs_ignores_order_and_detects_changes() {
        let a = vec![("/a".to_string(), "kt-android".to_string())];
        let a2 = vec![("/a".to_string(), "kt-android".to_string())];
        let b = vec![("/a".to_string(), "kt-jvm".to_string())];
        let c = vec![
            ("/a".to_string(), "kt-android".to_string()),
            ("/b".to_string(), "kt-kotlin".to_string()),
        ];
        let reordered = vec![c[1].clone(), c[0].clone()];
        assert!(!differs(&a, &a2));
        assert!(!differs(&c, &reordered));
        assert!(differs(&a, &b));
        assert!(differs(&a, &c));
        assert!(differs(&[], &a));
        assert!(!differs(&[], &[]));
    }

    #[test]
    fn plugin_toml_fileicons_cover_the_icon_id_table() {
        // plugin.toml 声明与代码表双向一致：缺声明 → 动态指派的图标解析不到
        // asset（前端 ext:fileIcon/<plugin>/<id> 落空）；缺代码 id → 死声明。
        let toml = include_str!("../plugin.toml");
        let mut declared: Vec<String> = Vec::new();
        let mut patterns_by_id: Vec<(String, Vec<String>)> = Vec::new();
        let mut in_file_icons = false;
        let mut current: Option<String> = None;
        for line in toml.lines() {
            if line.starts_with("[[contributes.fileIcons]]") {
                in_file_icons = true;
                current = None;
                continue;
            }
            if in_file_icons && line.starts_with("[[") {
                in_file_icons = false;
            }
            if in_file_icons {
                let t = line.trim_start();
                if let Some(v) = t.strip_prefix("id = \"") {
                    current = Some(v.trim_end_matches('"').to_string());
                    declared.push(current.clone().expect("just set"));
                }
                if let (Some(id), Some(v)) = (current.as_ref(), t.strip_prefix("patterns = [")) {
                    let list = v
                        .trim_end_matches(']')
                        .split(',')
                        .map(|s| s.trim().trim_matches('"').to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    patterns_by_id.push((id.clone(), list));
                }
            }
        }
        assert_eq!(
            declared, FILE_ICON_IDS,
            "plugin.toml fileIcons must match FILE_ICON_IDS"
        );
        // 静态声明恰为 kt-module-yaml 且 patterns 与 STATIC_PATTERNS 一致；
        // 其余九个必须无 patterns 行（动态指派，patterns_by_id 只会有静态项）。
        let patterns_for: Vec<_> = patterns_by_id
            .iter()
            .filter(|(id, _)| id == "kt-module-yaml")
            .collect();
        assert_eq!(patterns_for.len(), 1);
        assert_eq!(
            patterns_for[0].1,
            STATIC_PATTERNS.map(|s| s.to_string()),
            "kt-module-yaml patterns must match STATIC_PATTERNS"
        );
        assert_eq!(
            patterns_by_id.len(),
            1,
            "no dynamic fileIcons entry may declare patterns: {patterns_by_id:?}"
        );
        // 动态 id 与 run 配置类型前缀同源（单一事实来源）。
        for ty in runconfigs::RUN_CONFIG_TYPES {
            assert!(
                declared.iter().any(|d| d == ty),
                "runConfigType {ty} has no fileIcons entry"
            );
        }
    }

    #[test]
    fn plugin_toml_fileicons_reference_existing_svgs() {
        // 声明的 icon 路径必须真实存在（cargo test 的 cwd = crate 根）。
        let toml = include_str!("../plugin.toml");
        let mut in_file_icons = false;
        for line in toml.lines() {
            if line.starts_with("[[contributes.fileIcons]]") {
                in_file_icons = true;
                continue;
            }
            if in_file_icons && line.starts_with("[[") {
                in_file_icons = false;
            }
            if in_file_icons {
                if let Some(v) = line.trim_start().strip_prefix("icon = \"") {
                    let path = v.trim_end_matches('"');
                    assert!(
                        std::path::Path::new(path).exists(),
                        "fileIcons icon missing on disk: {path}"
                    );
                }
            }
        }
    }

    #[test]
    fn brand_svgs_are_packed_and_referenced() {
        // 官方品牌三角渐变 SVG（2026-12-17 用户裁定换图案）：brand-file.svg
        // 由 fileIcons 存在性测试覆盖，brand-cutout.svg（views 工具窗）无其他
        // 守护——这里统一钉住「被声明引用 + 磁盘存在」两件事。
        let toml = include_str!("../plugin.toml");
        for path in ["icons/brand-file.svg", "icons/brand-cutout.svg"] {
            assert!(
                toml.contains(path),
                "brand SVG not referenced in plugin.toml: {path}"
            );
            assert!(
                std::path::Path::new(path).exists(),
                "brand SVG missing on disk: {path}"
            );
        }
        // run-config 九件套原 icon 声明不得被本批波及：kt-kotlin 的 run 配置
        // 类型仍指向自绘 kotlin.svg。
        assert!(toml.contains("icons/run-config/kotlin.svg"));
    }
}
