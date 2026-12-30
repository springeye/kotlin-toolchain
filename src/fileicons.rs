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

use crate::model::{ProductKind, ToolchainModule, ToolchainProject, read_project};
use crate::runconfigs;
use openidea_plugin::host;
use std::sync::Mutex;

/// plugin.toml 的 `[[contributes.fileIcons]]` 声明须覆盖的全部图标 id
/// （静态 1 个 + 动态 9 个）。单测守护两侧一致。
#[cfg(test)]
pub const FILE_ICON_IDS: [&str; 15] = [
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
    "kt-res",
    "kt-source-root",
    "kt-test-root",
    "kt-module-group",
    "kt-folders",
];

/// 静态文件名模式（plugin.toml `kt-module-yaml` 的 patterns）。
/// 与官方 `FileUtilsKt.isAmperFile` 四类文件名一一对应（大小写不敏感匹配）。
#[cfg(test)]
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
/// Android 模块判定（官方 AmperAndroidProjectViewNodeDecorator 的触发条件：
/// 模块任一 fragment 声明了 ANDROID 平台）：标量 `android/*` product，或
/// `product: {type: ..., platforms: [...android...]}`。
fn is_android_module(m: &ToolchainModule) -> bool {
    match (&m.product, m.platforms.as_deref()) {
        (Some(ProductKind::Other(t)), _) if t.starts_with("android/") => true,
        (_, Some(platforms)) => platforms.iter().any(|p| p == "android"),
        _ => false,
    }
}

/// [`items_for_project`] 的核心：已解析的工程模型 (目录, 图标) 契约。
/// 官方 `AmperProjectViewNodeDecorator` / `AmperAndroidProjectViewNodeDecorator`
/// 的全部可用图标图层：模块目录 → 平台图标；Android 模块的 `res` 目录 →
/// 资源根图标（`kt-res`）；源集目录（`src`/`test` 及 `src@p`/`test@p`）→
/// 源根 / 测试根图标；含模块的父文件夹 → Folders 图标；工程根（非根模块）→
/// ModuleGroup 图标。官方的加粗/常规文本与清除 location 图层没有宿主 API
/// （`set-file`/`set-file-note` 只是 badge/尾注，不是加粗文本，不冒充实现）。
pub fn icon_items(root: &str, p: &ToolchainProject) -> Vec<(String, String)> {
    let root_norm = root.trim_end_matches(['/', '\\']).replace('\\', "/");
    let mut out: Vec<(String, String)> = p
        .modules
        .iter()
        .map(|m| {
            let id = icon_id_for(m);
            (dir_of(root, m), id.to_string())
        })
        .collect();
    for m in &p.modules {
        if is_android_module(m) {
            out.push((format!("{}/res", dir_of(root, m)), "kt-res".to_string()));
        }
    }
    // 源集目录：与 Project Structure 同步（src/projectstructure.rs）同一套
    // 生成布局根（src、test 及 platforms 的 src@p / test@p）。
    for m in &p.modules {
        let dir = dir_of(root, m);
        out.push((format!("{dir}/src"), "kt-source-root".to_string()));
        out.push((format!("{dir}/test"), "kt-test-root".to_string()));
        for platform in m.platforms.clone().unwrap_or_default() {
            out.push((
                format!("{dir}/src@{platform}"),
                "kt-source-root".to_string(),
            ));
            out.push((format!("{dir}/test@{platform}"), "kt-test-root".to_string()));
        }
    }
    // 含模块的父文件夹（如 libs/ 下有多个模块）：官方 Folders 图标。
    let module_dirs: std::collections::HashSet<String> = p
        .modules
        .iter()
        .filter(|m| !m.path.is_empty())
        .map(|m| format!("{root_norm}/{}", m.path.replace('\\', "/")))
        .collect();
    let mut ancestors = std::collections::BTreeSet::new();
    for m in &p.modules {
        let path = m.path.replace('\\', "/");
        let mut cur = path.as_str();
        while let Some((parent, _)) = cur.rsplit_once('/') {
            let abs = format!("{root_norm}/{parent}");
            if abs != root_norm && !module_dirs.contains(&abs) {
                ancestors.insert(abs);
            }
            cur = parent;
        }
    }
    for a in ancestors {
        out.push((a, "kt-folders".to_string()));
    }
    // 工程根（project.yaml 布局；根模块时根本身是模块目录，保留平台图标）。
    let has_root_module = p.modules.iter().any(|m| m.path.is_empty());
    if !has_root_module && !p.modules.is_empty() {
        out.push((root_norm, "kt-module-group".to_string()));
    }
    out
}

/// 过滤宿主文件系统里不存在的条目（`res/` 目录在部分模块中缺失）。
/// `exists` 返回 None（探测失败）时保守保留，避免闪失图标。
pub fn filter_existing(
    items: Vec<(String, String)>,
    exists: &dyn Fn(&str) -> Option<bool>,
) -> Vec<(String, String)> {
    items
        .into_iter()
        .filter(|(p, _)| exists(p).unwrap_or(true))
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
        let project_items = items_for_project(&root, &read);
        // Android `res/` 目录可能不存在：宿主探测，缺失条目不推送。
        let exists = |p: &str| project.exists(p).ok();
        items.extend(filter_existing(project_items, &exists));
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
                // 官方 AmperAndroidProjectViewNodeDecorator：Android 模块的
                // res/ 目录获得资源根图标（此处 kt-res）。
                ("/p/demo/androidApp/res".to_string(), "kt-res".to_string()),
                // 官方 AmperProjectViewNodeDecorator：源根 / 测试根图标。
                (
                    "/p/demo/androidApp/src".to_string(),
                    "kt-source-root".to_string()
                ),
                (
                    "/p/demo/androidApp/test".to_string(),
                    "kt-test-root".to_string()
                ),
                (
                    "/p/demo/shared/src".to_string(),
                    "kt-source-root".to_string()
                ),
                (
                    "/p/demo/shared/test".to_string(),
                    "kt-test-root".to_string()
                ),
                // 工程根（非根模块布局）ModuleGroup 图标。
                ("/p/demo".to_string(), "kt-module-group".to_string()),
            ]
        );
    }

    #[test]
    fn icon_items_marks_nested_parent_folders_and_platform_source_roots() {
        let mut lib = module("libs/core", Some(ProductKind::Kmp));
        lib.path = "libs/core".into();
        lib.id = "core".into();
        lib.platforms = Some(vec!["jvm".into(), "android".into()]);
        let project = ToolchainProject {
            root: "/p/demo".into(),
            modules: vec![lib],
            catalog_keys: vec![],
            errors: vec![],
        };
        let items = icon_items("/p/demo", &project);
        assert!(items.contains(&("/p/demo/libs".to_string(), "kt-folders".to_string())));
        assert!(items.contains(&("/p/demo/libs/core".to_string(), "kt-kotlin".to_string())));
        assert!(items.contains(&(
            "/p/demo/libs/core/src@jvm".to_string(),
            "kt-source-root".to_string()
        )));
        assert!(items.contains(&(
            "/p/demo/libs/core/test@android".to_string(),
            "kt-test-root".to_string()
        )));
        assert!(items.contains(&("/p/demo".to_string(), "kt-module-group".to_string())));
    }

    #[test]
    fn icon_items_keeps_root_module_icon_without_module_group_duplicate() {
        let project = ToolchainProject {
            root: "/p/single".into(),
            modules: vec![module("", Some(ProductKind::JvmApp))],
            catalog_keys: vec![],
            errors: vec![],
        };
        let items = icon_items("/p/single", &project);
        assert!(items.contains(&("/p/single".to_string(), "kt-jvm".to_string())));
        assert!(!items.iter().any(|(_, icon)| icon == "kt-module-group"));
    }

    #[test]
    fn android_detection_covers_scalar_and_kmp_platforms() {
        let scalar = module("app", Some(ProductKind::Other("android/app".into())));
        let mut kmp = module("shared", Some(ProductKind::Kmp));
        kmp.platforms = Some(vec!["jvm".into(), "android".into()]);
        let plain = module("lib", Some(ProductKind::JvmLib));
        assert!(is_android_module(&scalar));
        assert!(is_android_module(&kmp));
        assert!(!is_android_module(&plain));
    }

    #[test]
    fn filter_existing_drops_missing_and_keeps_unknown() {
        let items = vec![
            ("/a".to_string(), "kt-android".to_string()),
            ("/a/res".to_string(), "kt-res".to_string()),
            ("/b/res".to_string(), "kt-res".to_string()),
        ];
        let exists = |p: &str| match p {
            "/b/res" => Some(false), // res/ 目录缺失
            _ => None,               // 探测失败 → 保留
        };
        let kept = filter_existing(items, &exists);
        assert_eq!(kept.len(), 2);
        assert!(!kept.iter().any(|(p, _)| p == "/b/res"));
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
        assert!(items.contains(&("/p/e2e/app/res".to_string(), "kt-res".to_string())));
        assert!(items.contains(&("/p/e2e/app/src".to_string(), "kt-source-root".to_string())));
        assert!(items.contains(&("/p/e2e/shared/test".to_string(), "kt-test-root".to_string())));
        assert!(items.contains(&("/p/e2e".to_string(), "kt-module-group".to_string())));
        assert_eq!(items.len(), 8);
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
