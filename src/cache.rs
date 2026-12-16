//! storage 缓存 catalog keys（P0，Task 3）。
//!
//! 补全每次按键都要重读 project.yaml / module.yaml / catalog.yaml / libs.versions.toml
//! 并解析，providers 目标 ~50ms 下开销可观。这里把合并后的键表缓存进
//! 宿主 storage（键 `kotlin-toolchain/catalog-keys/{norm_root}`，值为
//! JSON 数组），配置文件变化时由 `handle_events` 调 `invalidate` 清缓存。
//!
//! 缓存语义（实现者核实 mock/宿主后裁定，记录如下）：
//! - `host::storage::delete(key)` 在 mock（mock.rs:1757，`storage.remove`）
//!   与 wit 宿主中均为「移除键」，删除后 `get` 返回 `None` → 视为缓存
//!   未命中 → 回退直读。invalidate 只用 delete，不用「写空串」模拟
//!   （空串会在 get 命中后 JSON 解析失败，也回退直读，两者等价但 delete
//!   语义更干净、不留下空值键）。
//! - brief 中「project.yaml mtime 不可用时回退直读」：SDK 未暴露文件
//!   mtime API，故缓存有效性完全由 invalidate 事件驱动（Storage 未声明
//!   `storage` 能力时 get/set 均返回 Denied，每次都直读，功能静默降级）。

use openidea_plugin::host;

/// storage 键前缀；完整键 = 前缀 + 归一化后的项目根。
pub const CACHE_KEY_PREFIX: &str = "kotlin-toolchain/catalog-keys/";

/// storage 缓存键：root 归一化（`\`→`/`、去尾分隔符），与
/// `handle_events` 中 `Project::root()` 的 IPC 形式一致可比。
fn cache_key(root: &str) -> String {
    format!("{CACHE_KEY_PREFIX}{}", crate::norm_root(root))
}

/// 直接读盘计算：referenced keys（`read_project` 内部经
/// `model::parse_catalog_keys` 从 project.yaml / module.yaml / catalog.yaml
/// 提取 `$catalog.` / `$libs.` 引用）∪ 向上找到的 `catalog.yaml` 声明键 ∪
/// `libs.versions.toml` `[libraries]` 声明键，去重、保持首次出现顺序。
fn compute_keys(root: &str, read: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let mut keys = crate::model::read_project(root, read).catalog_keys;
    for extra in crate::completion::declared_catalog_keys(
        &crate::find_upward(root, "catalog.yaml", read).unwrap_or_default(),
    )
    .into_iter()
    .chain(crate::completion::declared_toml_library_keys(
        &crate::find_upward(root, "libs.versions.toml", read).unwrap_or_default(),
    )) {
        if !keys.iter().any(|k| *k == extra) {
            keys.push(extra);
        }
    }
    keys
}

/// 合并 catalog 键表：优先命中 storage 缓存；未命中（或缓存值不是合法
/// JSON 数组、storage 未授权）时回退直读并写回缓存。
pub fn catalog_keys(root: &str, read: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let key = cache_key(root);
    if let Ok(Some(value)) = host::storage::get(&key) {
        if let Ok(keys) = serde_json::from_str::<Vec<String>>(&value) {
            return keys;
        }
    }
    let keys = compute_keys(root, read);
    let _ = host::storage::set(&key, &serde_json::to_string(&keys).unwrap_or_else(|_| "[]".into()));
    keys
}

/// 删除 `root` 的缓存键（Task 2 事件路径在配置文件变化时调用）。
pub fn invalidate(root: &str) {
    let _ = host::storage::delete(&cache_key(root));
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;
    use std::cell::Cell;
    use std::rc::Rc;

    /// catalog 内容可变、可计读次数的 read 闭包。
    struct Fixture {
        module: Rc<std::cell::RefCell<String>>,
        catalog: Rc<std::cell::RefCell<String>>,
        toml: Rc<std::cell::RefCell<String>>,
        reads: Rc<Cell<usize>>,
    }

    impl Fixture {
        fn new() -> (Self, impl Fn(&str) -> Option<String>) {
            let f = Self {
                module: Rc::new(std::cell::RefCell::new("dependencies:\n  - $catalog.ktor\n".into())),
                catalog: Rc::new(std::cell::RefCell::new(
                    "catalog:\n  ktor: io.ktor:ktor-core:1\n".into(),
                )),
                toml: Rc::new(std::cell::RefCell::new(
                    "[libraries]\nktorx = { module = \"x\" }\n".into(),
                )),
                reads: Rc::new(Cell::new(0)),
            };
            let m = f.module.clone();
            let c = f.catalog.clone();
            let t = f.toml.clone();
            let r = f.reads.clone();
            let read = move |p: &str| {
                r.set(r.get() + 1);
                match p {
                    "/p/project.yaml" => Some("modules:\n  - //app\n".into()),
                    "/p/app/module.yaml" => Some(m.borrow().clone()),
                    "/p/catalog.yaml" => Some(c.borrow().clone()),
                    "/p/libs.versions.toml" => Some(t.borrow().clone()),
                    _ => None,
                }
            };
            (f, read)
        }

        fn swap(&self) {
            *self.module.borrow_mut() = "dependencies:\n  - $catalog.other\n".into();
            *self.catalog.borrow_mut() = "catalog:\n  other: y\n".into();
            *self.toml.borrow_mut() = "[libraries]\notherx = { module = \"y\" }\n".into();
        }
    }

    #[test]
    fn first_call_reads_through_and_caches() {
        let mock = MockHost::install().with_capabilities(&["storage"]);
        let (_f, read) = Fixture::new();
        let keys = catalog_keys("/p", &read);
        assert!(keys.contains(&"ktor".to_string()), "{keys:?}");
        assert!(keys.contains(&"ktorx".to_string()), "{keys:?}");
        // 写回缓存：storage 键值为 JSON 数组。
        let stored = host::storage::get(&format!("{CACHE_KEY_PREFIX}/p")).unwrap().unwrap();
        let cached: Vec<String> = serde_json::from_str(&stored).unwrap();
        assert_eq!(cached, keys);
        assert_eq!(mock.storage().len(), 1);
    }

    #[test]
    fn second_call_serves_cached_value() {
        let _mock = MockHost::install().with_capabilities(&["storage"]);
        let (f, read) = Fixture::new();
        let first = catalog_keys("/p", &read);
        let reads_after_first = f.reads.get();
        // read 内容变了，但缓存未失效 → 仍返回旧值，且不再读盘。
        f.swap();
        let second = catalog_keys("/p", &read);
        assert_eq!(second, first);
        assert_eq!(f.reads.get(), reads_after_first, "second call must not re-read");
    }

    #[test]
    fn invalidate_then_returns_fresh_value() {
        let _mock = MockHost::install().with_capabilities(&["storage"]);
        let (f, read) = Fixture::new();
        let _ = catalog_keys("/p", &read);
        f.swap();
        invalidate("/p");
        // 缓存键已删除。
        assert!(host::storage::get(&format!("{CACHE_KEY_PREFIX}/p")).unwrap().is_none());
        // 重新取数拿到新值。
        let fresh = catalog_keys("/p", &read);
        assert!(fresh.contains(&"other".to_string()), "{fresh:?}");
        assert!(fresh.contains(&"otherx".to_string()), "{fresh:?}");
        assert!(!fresh.contains(&"ktor".to_string()));
        // 再取一次又走缓存（读次数不再增加）。
        let reads_before = f.reads.get();
        assert_eq!(catalog_keys("/p", &read), fresh);
        assert_eq!(f.reads.get(), reads_before);
    }
}
