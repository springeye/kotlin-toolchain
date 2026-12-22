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
//! `host::pick_directory`（目录选择对话框，初始 = 项目根）→
//! `Project::write_file`（project.write 授权已 required，自动建父目录）→
//! `host::open_location` 打开新文件。pick 系列的等待不占调用 wall-clock
//! 预算（SDK host.rs:2609 注释），命令交互无 500ms 风险。
//! 已存在 `module.yaml` 时明确报错不覆盖（防误写）。

use openidea_plugin::{Error, Invocation, PickItem, host};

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

/// `kt-new-module`：pick 模板形态 → pick 目标目录 → 写 `<dir>/module.yaml`
/// → 打开新文件。任一交互取消（`None`）静默结束。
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
    let Some(key) = host::pick("New module.yaml from official template", &items)? else {
        return Ok(None);
    };
    let root = project.root()?;
    let Some(dir) = host::pick_directory("Directory for the new module.yaml", Some(&root))? else {
        return Ok(None);
    };
    let target = write_new_module(&project, &dir, &key)?;
    host::open_location(&target, 0, 0)?;
    Ok(Some(format!("created {target} from the {key} template")))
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

    /// 全流程（pick → pick_directory → 写入）经 mock 预置答案驱动，走
    /// Main 的真实分派。
    #[test]
    fn full_flow_creates_file_and_reports() {
        use openidea_plugin::Plugin;
        let mock = project_mock();
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        // 第一个答案给 pick（模板 key），第二个给 pick_directory（目标目录）。
        mock.answer_next_prompt(Some(&["kotlin-desktop"]));
        mock.answer_next_prompt(Some(&["/proj/feature"]));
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
}
