//! 测试辅助（P6 Task 4）：标准 mock 工程构造 helper。
//!
//! 目的：消除各测试文件里重复硬编码的 root/module 路径与 yaml 内容字符串。
//! 盘点清单见 `.superpowers/sdd/2026-12-16-p6-polish/task-4-report.md`。

use openidea_plugin::mock::MockHost;

/// 多数测试 app 模块的标准 module.yaml 内容（与迁移前各测试硬编码字符串逐字一致）。
pub const APP_MODULE_YAML: &str = "product: jvm/app\n";
/// 多数测试 lib 模块的标准 module.yaml 内容（与迁移前各测试硬编码字符串逐字一致）。
pub const LIB_MODULE_YAML: &str = "product: jvm/library\n";

/// project.yaml 内容：`modules:` 列表，每条 `  - {entry}`。
/// entry 为模块声明原文（多模块形如 `//app`；个别用例为 `app`）。
pub fn project_yaml(entries: &[&str]) -> String {
    let mut out = String::from("modules:\n");
    for entry in entries {
        out.push_str("  - ");
        out.push_str(entry);
        out.push('\n');
    }
    out
}

/// 在 mock 宿主上构造标准多模块 mock 工程：`{root}/project.yaml` 以
/// `//{dir}` 形式列出模块，并为每个模块写 `{root}/{dir}/module.yaml`。
/// `modules` 为 (模块目录, module.yaml 内容) 序列。
/// 返回 `(root, 首个模块的 module.yaml 路径)`（即 brief 约定的
/// `mock_project(name) -> (root, module_yaml_path)` 等价签名）。
pub fn mock_project(mock: &MockHost, root: &str, modules: &[(&str, &str)]) -> (String, String) {
    let entries: Vec<String> = modules.iter().map(|(dir, _)| format!("//{dir}")).collect();
    let refs: Vec<&str> = entries.iter().map(String::as_str).collect();
    mock.add_file(&format!("{root}/project.yaml"), &project_yaml(&refs));
    for (dir, yaml) in modules {
        mock.add_file(&format!("{root}/{dir}/module.yaml"), yaml);
    }
    let first = modules
        .first()
        .map_or(String::new(), |(dir, _)| format!("{root}/{dir}/module.yaml"));
    (root.to_string(), first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_yaml_lists_entries_one_per_line() {
        assert_eq!(project_yaml(&["//app"]), "modules:\n  - //app\n");
        assert_eq!(project_yaml(&["//app", "//lib"]), "modules:\n  - //app\n  - //lib\n");
        assert_eq!(project_yaml(&["app"]), "modules:\n  - app\n");
    }

    #[test]
    fn mock_project_writes_root_yaml_and_module_yamls() {
        let mock = MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/proj"));
        let (root, app_yaml) = mock_project(
            &mock,
            "/proj",
            &[("app", APP_MODULE_YAML), ("lib", LIB_MODULE_YAML)],
        );
        // 返回值：root 与首个模块的 module.yaml 路径。
        assert_eq!(root, "/proj");
        assert_eq!(app_yaml, "/proj/app/module.yaml");
        // 构造产物断言：经 host 读回，路径与内容形状逐字一致。
        let pj = openidea_plugin::host::project_of("/proj/app/module.yaml")
            .expect("doc path 落在项目根内");
        assert_eq!(
            pj.read_file("/proj/project.yaml").ok().as_deref(),
            Some("modules:\n  - //app\n  - //lib\n")
        );
        assert_eq!(pj.read_file("/proj/app/module.yaml").ok().as_deref(), Some(APP_MODULE_YAML));
        assert_eq!(pj.read_file("/proj/lib/module.yaml").ok().as_deref(), Some(LIB_MODULE_YAML));
    }
}
