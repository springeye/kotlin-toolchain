//! `kt-new-module`：从官方模板形态新建 module.yaml 骨架（round3 审计 #5，
//! 近似官方 fileTemplates 的单文件形态——官方「从模板新建」生成完整脚手架，
//! SDK 边界内只写 module.yaml 一个文件，不做脚手架生成）。
//!
//! 骨架逐字节对照官方解包模板原文（`_ref_official-plugin/decompiled/
//! libraries-amper-res/templates/<name>/module.yaml`，该目录不入库）：
//! 6 份原文照搬；kotlin-multiplatform-app 工程模板全部模块含向导占位符
//! （`//{{CORE_MODULE_NAME}}`、`{{PROJECT_ID}}`、`$libs.*`），取其
//! `app/shared` 形态并剔除占位符依赖项与 compose resources 包名（单文件
//! 骨架无工程上下文，引用会悬空），对照测试按此差异断言。
//! 对照测试见本文件 tests：副本缺失时警告跳过（CI 无该目录）。
//!
//! 交互形态（SDK 能力核实结论）：`host::pick`（列表选择，7 形态）→
//! `host::pick_directory`（目录选择对话框，初始 = 项目根）→
//! `Project::write_file`（project.write 授权已 required，自动建父目录）→
//! `host::open_location` 打开新文件。pick 系列的等待不占调用 wall-clock
//! 预算（SDK host.rs:2609 注释），命令交互无 500ms 风险。
//! 已存在 `module.yaml` 时明确报错不覆盖（防误写）。

use openidea_plugin::{Error, Invocation, PickItem, host};

/// plugin.toml `[[contributes.commands]]` 的对应 id（声明一致性测试钉住）。
pub const COMMAND_ID: &str = "kt-new-module";

/// 7 个官方模板形态：(pick key, label, skeleton)。key = 官方模板目录名。
/// 骨架内容与官方原文逐字节一致（含无末尾换行这一细节，对照测试验证）。
pub const TEMPLATES: &[(&str, &str, &str)] = &[
    (
        "compose-android",
        "Compose Android app",
        r#"product: android/app

dependencies:
  - $compose.foundation
  - $compose.material3
  # Compose integration with Android activities
  - androidx.activity:activity-compose:1.13.0
  - androidx.appcompat:appcompat:1.7.1

settings:
  android:
    applicationId: "com.jetbrains.sample.app"
    namespace: "com.jetbrains.sample.app"
  compose: enabled
  junit: junit-4"#,
    ),
    (
        "compose-desktop",
        "Compose Desktop app",
        // 官方原文含末尾换行（compose-android 反而无——照搬各自原文）。
        r#"product: jvm/app

dependencies:
  - $compose.desktop.currentOs

settings:
  compose: enabled
"#,
    ),
    (
        "jvm-cli",
        "JVM CLI app",
        r#"product: jvm/app
"#,
    ),
    (
        "kotlin-multiplatform-app",
        "Kotlin Multiplatform Compose module (from app template)",
        // 官方 kotlin-multiplatform-app/app/shared 精简：剔除
        // `- //{{CORE_MODULE_NAME}}`、两条 `$libs.androidx…`（工程
        // catalog 依赖）与 compose resources 的 packageName 占位符段；
        // 其余（platforms 空格风格、无末尾换行含）逐字节保留。
        r#"product:
  type: kmp/lib
  platforms: [ jvm, android, iosArm64, iosSimulatorArm64, wasmJs ]

dependencies:
  - $compose.runtime
  - $compose.foundation
  - $compose.material3
  - $compose.ui
  - $compose.components.resources
  - $compose.preview
  - $compose.hotReload.runtimeApi

dependencies@android:
  - $compose.uiTooling

settings:
  compose:
    enabled: true"#,
    ),
    (
        "kotlin-multiplatform-library",
        "Kotlin Multiplatform library",
        r#"product:
  type: kmp/lib
  platforms: [jvm, android, iosArm64, iosSimulatorArm64]"#,
    ),
    (
        "ktor-server",
        "Ktor server",
        r#"product: jvm/app

settings:
  ktor: enabled
  jvm:
    mainClass: org.jetbrains.amper.ktor.ApplicationKt

dependencies:
  - $ktor.server.core
  - $ktor.server.netty
  - $ktor.server.config.yaml
  - ch.qos.logback:logback-classic:1.5.38

test-dependencies:
  - $ktor.server.testHost
"#,
    ),
    (
        "spring-boot-kotlin",
        "Spring Boot (Kotlin)",
        r#"product: jvm/app

settings:
  springBoot: enabled
  jvm:
    mainClass: org.jetbrains.amper.spring.MainKt

dependencies:
  - $kotlin.reflect
  - $spring.boot.starter

test-dependencies:
  - $spring.boot.starter.test
"#,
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
        .map(|(key, label, _)| {
            PickItem::new(key, label).description("official Kotlin Toolchain template")
        })
        .collect();
    let Some(key) = host::pick("New module.yaml from template", &items)? else {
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
        .find(|(k, _, _)| *k == key)
        .map(|(_, _, t)| *t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    /// 官方解包模板根目录（不入库；本机 dogfood 环境存在，CI 跳过对照）。
    fn official_templates_dir() -> Option<std::path::PathBuf> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("_ref_official-plugin/decompiled/libraries-amper-res/templates");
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
            "round3 #5: seven official template shapes"
        );
        for (key, label, skeleton) in TEMPLATES {
            assert!(!key.is_empty() && !label.is_empty());
            assert!(!skeleton.is_empty(), "template {key} skeleton is empty");
            assert!(
                skeleton.starts_with("product:"),
                "template {key} must start with the product key"
            );
        }
    }

    #[test]
    fn template_for_resolves_every_key() {
        for (key, _, _) in TEMPLATES {
            assert!(
                template_for(key).is_some(),
                "template_for({key}) must resolve"
            );
        }
        assert!(template_for("no-such-template").is_none());
    }

    /// 官方原文逐字节对照（6 份原文照搬 + 1 份精简）。副本缺失（CI /
    /// 新 checkout）时警告跳过，不算失败。
    #[test]
    fn templates_match_official_sources() {
        let Some(dir) = official_templates_dir() else {
            eprintln!(
                "SKIP templates_match_official_sources: _ref_official-plugin unpacked copy not present"
            );
            return;
        };
        let read = |rel: &str| std::fs::read_to_string(dir.join(rel)).expect(rel);
        // 原文照搬的 6 份：与官方文件逐字节一致。
        for (key, rel) in [
            ("compose-android", "compose-android/module.yaml"),
            ("compose-desktop", "compose-desktop/module.yaml"),
            ("jvm-cli", "jvm-cli/module.yaml"),
            (
                "kotlin-multiplatform-library",
                "kotlin-multiplatform-library/module.yaml",
            ),
            ("ktor-server", "ktor-server/module.yaml"),
            ("spring-boot-kotlin", "spring-boot-kotlin/module.yaml"),
        ] {
            let official = read(rel);
            let ours = template_for(key).expect(key);
            assert_eq!(
                ours, official,
                "skeleton {key} must match {rel} byte for byte"
            );
        }
        // kotlin-multiplatform-app：官方 shared 精简版。platforms 行保留
        // 原文逐字节（含空格风格），占位符依赖项全部剔除。
        let shared = read("kotlin-multiplatform-app/app/shared/module.yaml");
        let ours = template_for("kotlin-multiplatform-app").expect("kmp-app");
        assert!(ours.contains("platforms: [ jvm, android, iosArm64, iosSimulatorArm64, wasmJs ]"));
        assert!(
            shared.contains("platforms: [ jvm, android, iosArm64, iosSimulatorArm64, wasmJs ]")
        );
        for banned in ["{{", "$libs.", "//{{"] {
            assert!(
                !ours.contains(banned),
                "kmp-app skeleton must not keep wizard placeholder {banned}"
            );
        }
        // exposedAccessors 属 compose resources 包名段，已随占位符剔除。
        assert!(
            !ours.contains("exposedAccessors"),
            "kmp-app skeleton must drop the compose resources block"
        );
        for kept in [
            "$compose.runtime",
            "$compose.uiTooling",
            "$compose.hotReload.runtimeApi",
        ] {
            assert!(ours.contains(kept), "kmp-app skeleton must keep {kept}");
        }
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
        let written = write_new_module(&project_of(&mock), "/proj/app", "jvm-cli").unwrap();
        assert_eq!(written, "/proj/app/module.yaml");
        assert_eq!(
            project_of(&mock)
                .read_file("/proj/app/module.yaml")
                .unwrap(),
            template_for("jvm-cli").unwrap()
        );
    }

    #[test]
    fn write_new_module_refuses_to_overwrite() {
        let mock = project_mock();
        mock.add_file("/proj/app/module.yaml", "product: jvm/app\n");
        let err = write_new_module(&project_of(&mock), "/proj/app", "jvm-cli").unwrap_err();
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
    /// Main::run_command 的真实分派。
    #[test]
    fn full_flow_creates_file_and_reports() {
        let mock = project_mock();
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        // 第一个答案给 pick（模板 key），第二个给 pick_directory（目标目录）。
        mock.answer_next_prompt(Some(&["compose-desktop"]));
        mock.answer_next_prompt(Some(&["/proj/feature"]));
        let mut main = crate::Main;
        let out =
            openidea_plugin::Plugin::run_command(&mut main, COMMAND_ID, &mock.invocation(), None)
                .unwrap()
                .expect("command echo");
        assert!(out.contains("created /proj/feature/module.yaml"), "{out}");
        assert!(out.contains("compose-desktop"), "{out}");
        assert_eq!(
            project_of(&mock)
                .read_file("/proj/feature/module.yaml")
                .unwrap(),
            template_for("compose-desktop").unwrap()
        );
    }

    /// 用户在模板选择处取消（None）→ 命令静默成功，不写文件。
    #[test]
    fn dismissed_pick_leaves_no_file() {
        let mock = project_mock();
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.answer_next_prompt(None);
        let mut main = crate::Main;
        let out =
            openidea_plugin::Plugin::run_command(&mut main, COMMAND_ID, &mock.invocation(), None)
                .unwrap();
        assert!(out.is_none());
        assert!(
            project_of(&mock)
                .read_file("/proj/feature/module.yaml")
                .is_err()
        );
    }
}
