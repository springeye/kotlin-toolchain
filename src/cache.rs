//! storage 缓存 catalog keys（P0，Task 3）。
//!
//! 补全每次按键都要重读 project.yaml / module.yaml / catalog.yaml / libs.versions.toml
//! 并解析，providers 目标 ~50ms 下开销可观。这里把合并后的键表缓存进
//! 宿主 storage（键 `kotlin-toolchain/catalog-keys/{norm_root}`），配置
//! 文件变化时由 `handle_events` 调 `invalidate` 清缓存。
//!
//! **缓存条目带来源指纹**（Fix 轮，lead 裁定）：插件离线/未运行期间的
//! 编辑不会产生 invalidate 事件，纯事件失效会让旧键表跨会话命中。因此
//! 条目为 `{source_files, fingerprint, keys}`——`get` 命中后用 read 闭包
//! 逐个重读来源文件、重算指纹比对：一致才返回缓存键表（只 read 不解析，
//! 仍省 parse 开销）；不一致或来源文件消失则视为 miss，重新 compute 并
//! 写回。指纹算法（无新依赖）：对每个来源文件取
//! `路径:字节长度:FNV-1a-64(内容)十六进制`，用 `|` 拼串；FNV-1a 足以
//! 检出编辑引起的差异，不追求密码学强度。局限（已接受）：离线期间
//! **新建**了 compute 时不存在的来源文件（如新模块的 module.yaml）不会
//! 改变现有来源集合的指纹，要等下一次 invalidate 事件才会被发现。
//!
//! 缓存语义（实现者核实 mock/宿主后裁定，记录如下）：
//! - `host::storage::delete(key)` 在 mock（mock.rs:1757，`storage.remove`）
//!   与 wit 宿主中均为「移除键」，删除后 `get` 返回 `None` → 视为缓存
//!   未命中 → 回退直读。invalidate 只用 delete，不用「写空串」模拟
//!   （空串会在 get 命中后 JSON 解析失败，也回退直读，两者等价但 delete
//!   语义更干净、不留下空值键）。
//! - storage 能力未授权时 get/set 均返回 Denied，每次都直读，功能静默
//!   降级；序列化失败时跳过写回（不写 `"[]"` 毒化缓存）。

use openidea_plugin::host;

/// storage 键前缀；完整键 = 前缀 + 归一化后的项目根。
pub const CACHE_KEY_PREFIX: &str = "kotlin-toolchain/catalog-keys/";

/// storage 中的缓存条目。
#[derive(serde::Serialize, serde::Deserialize)]
struct CacheEntry {
    /// compute 时实际读到内容的来源文件（绝对路径）。
    source_files: Vec<String>,
    /// 来源文件内容指纹（FNV-1a 拼串，见模块注释）。
    fingerprint: String,
    /// 缓存的合并键表。
    keys: Vec<String>,
}

/// FNV-1a 64 位哈希（无新依赖的简单内容指纹）。
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// 来源文件清单的内容指纹：`路径:字节长度:FNV-1a十六进制` 用 `|` 拼串。
fn fingerprint(contents: &[(String, String)]) -> String {
    contents
        .iter()
        .map(|(p, c)| format!("{p}:{}:{:016x}", c.len(), fnv1a(c.as_bytes())))
        .collect::<Vec<_>>()
        .join("|")
}

/// storage 缓存键：root 归一化（`\`→`/`、去尾分隔符），与
/// `handle_events` 中 `Project::root()` 的 IPC 形式一致可比。
fn cache_key(root: &str) -> String {
    format!("{CACHE_KEY_PREFIX}{}", crate::norm_root(root))
}

/// 直接读盘计算：referenced keys（`read_project` 内部经
/// `model::parse_catalog_keys` 从 project.yaml / module.yaml / catalog.yaml
/// 提取 `$catalog.` / `$libs.` 引用）∪ 向上找到的 `catalog.yaml` 声明键 ∪
/// `libs.versions.toml` `[libraries]` 声明键，去重、保持首次出现顺序。同时记录
/// compute 过程中真正读到内容的来源文件及其内容（供指纹）。
fn compute_keys(
    root: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> (Vec<String>, Vec<(String, String)>) {
    let seen = std::cell::RefCell::new(Vec::new());
    let recording = |p: &str| -> Option<String> {
        let content = read(p);
        if let Some(c) = &content {
            seen.borrow_mut().push((p.to_string(), c.clone()));
        }
        content
    };
    let mut keys = crate::model::read_project(root, &recording).catalog_keys;
    for extra in crate::completion::declared_catalog_keys(
        &crate::find_upward(root, "catalog.yaml", &recording).unwrap_or_default(),
    )
    .into_iter()
    .chain(crate::completion::declared_toml_library_keys(
        &crate::find_upward(root, "libs.versions.toml", &recording).unwrap_or_default(),
    )) {
        if !keys.contains(&extra) {
            keys.push(extra);
        }
    }
    (keys, seen.into_inner())
}

/// 合并 catalog 键表：storage 缓存命中且来源指纹一致时直接返回缓存值
/// （只重读来源文件、不解析）；指纹不一致 / 来源消失 / 条目非法 /
/// storage 未授权时回退直读（compute + 写回；序列化失败跳过写回）。
pub fn catalog_keys(root: &str, read: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let key = cache_key(root);
    if let Ok(Some(value)) = host::storage::get(&key)
        && let Ok(entry) = serde_json::from_str::<CacheEntry>(&value)
    {
        let mut contents: Vec<(String, String)> = Vec::with_capacity(entry.source_files.len());
        let mut intact = true;
        for path in &entry.source_files {
            match read(path) {
                Some(c) => contents.push((path.clone(), c)),
                None => {
                    // 来源文件消失 → 条目已不可信。
                    intact = false;
                    break;
                }
            }
        }
        if intact && fingerprint(&contents) == entry.fingerprint {
            return entry.keys;
        }
    }
    let (keys, contents) = compute_keys(root, read);
    let entry = CacheEntry {
        source_files: contents.iter().map(|(p, _)| p.clone()).collect(),
        fingerprint: fingerprint(&contents),
        keys: keys.clone(),
    };
    // 序列化失败跳过写回：写 "[]" 之类的占位会毒化缓存。
    if let Ok(json) = serde_json::to_string(&entry) {
        let _ = host::storage::set(&key, &json);
    }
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

    /// 来源文件内容可变、可计读次数的 read 闭包。
    struct Fixture {
        module: Rc<std::cell::RefCell<String>>,
        catalog: Rc<std::cell::RefCell<String>>,
        toml: Rc<std::cell::RefCell<String>>,
        reads: Rc<Cell<usize>>,
    }

    impl Fixture {
        fn new() -> (Self, impl Fn(&str) -> Option<String>) {
            let f = Self {
                module: Rc::new(std::cell::RefCell::new(
                    "dependencies:\n  - $catalog.ktor\n".into(),
                )),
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

        /// 当前来源内容与 compute 时记录的来源集合一致的指纹。
        fn fingerprint_now(&self) -> (Vec<String>, String) {
            let files: Vec<(String, String)> = vec![
                ("/p/project.yaml".into(), "modules:\n  - //app\n".into()),
                ("/p/app/module.yaml".into(), self.module.borrow().clone()),
                ("/p/catalog.yaml".into(), self.catalog.borrow().clone()),
                ("/p/libs.versions.toml".into(), self.toml.borrow().clone()),
            ];
            let paths = files.iter().map(|(p, _)| p.clone()).collect();
            (paths, fingerprint(&files))
        }
    }

    fn stored_entry(root: &str) -> Option<CacheEntry> {
        let v = host::storage::get(&format!("{CACHE_KEY_PREFIX}{}", crate::norm_root(root)))
            .ok()
            .flatten()?;
        serde_json::from_str(&v).ok()
    }

    #[test]
    fn first_call_reads_through_and_caches() {
        let _mock = MockHost::install().with_capabilities(&["storage"]);
        let (_f, read) = Fixture::new();
        let keys = catalog_keys("/p", &read);
        assert!(keys.contains(&"ktor".to_string()), "{keys:?}");
        assert!(keys.contains(&"ktorx".to_string()), "{keys:?}");
        // 写回缓存：条目含来源文件清单 + 指纹 + 键表。
        let entry = stored_entry("/p").expect("cache entry written");
        assert!(
            entry.source_files.contains(&"/p/catalog.yaml".to_string()),
            "{:?}",
            entry.source_files
        );
        assert!(
            entry
                .source_files
                .contains(&"/p/app/module.yaml".to_string())
        );
        assert!(!entry.fingerprint.is_empty());
        assert_eq!(entry.keys, keys);
    }

    #[test]
    fn fingerprint_mismatch_recomputes() {
        let _mock = MockHost::install().with_capabilities(&["storage"]);
        let (f, read) = Fixture::new();
        let first = catalog_keys("/p", &read);
        assert!(first.contains(&"ktor".to_string()));
        // 离线编辑（无 invalidate 事件）：来源内容变了，指纹比对失败
        // → 视为 miss，重新计算并写回新值。
        f.swap();
        let second = catalog_keys("/p", &read);
        assert!(second.contains(&"other".to_string()), "{second:?}");
        assert!(second.contains(&"otherx".to_string()));
        assert!(!second.contains(&"ktor".to_string()));
        let entry = stored_entry("/p").unwrap();
        assert_eq!(entry.keys, second);
    }

    #[test]
    fn cache_hit_when_fingerprint_matches() {
        let _mock = MockHost::install().with_capabilities(&["storage"]);
        let (f, read) = Fixture::new();
        let _ = catalog_keys("/p", &read);
        // 指纹一致但键表是旧值（模拟 storage 里残留的合法条目）：命中后
        // 信任缓存返回旧键表，不重新解析。
        let (paths, fp) = f.fingerprint_now();
        let entry = CacheEntry {
            source_files: paths,
            fingerprint: fp,
            keys: vec!["poisoned".to_string()],
        };
        host::storage::set(
            &format!("{CACHE_KEY_PREFIX}/p"),
            &serde_json::to_string(&entry).unwrap(),
        )
        .unwrap();
        let keys = catalog_keys("/p", &read);
        assert_eq!(
            keys,
            vec!["poisoned".to_string()],
            "fingerprint match must serve cached keys"
        );
        // 来源文件被逐个重读校验（读次数增加）。
        assert!(
            f.reads.get() >= 4,
            "sources must be re-read for fingerprint: {}",
            f.reads.get()
        );
    }

    #[test]
    fn invalidate_then_returns_fresh_value() {
        let _mock = MockHost::install().with_capabilities(&["storage"]);
        let (f, read) = Fixture::new();
        let _ = catalog_keys("/p", &read);
        f.swap();
        invalidate("/p");
        // 缓存键已删除。
        assert!(
            host::storage::get(&format!("{CACHE_KEY_PREFIX}/p"))
                .unwrap()
                .is_none()
        );
        // 重新取数拿到新值。
        let fresh = catalog_keys("/p", &read);
        assert!(fresh.contains(&"other".to_string()), "{fresh:?}");
        assert!(fresh.contains(&"otherx".to_string()), "{fresh:?}");
        assert!(!fresh.contains(&"ktor".to_string()));
        // 指纹一致，再取一次命中缓存（返回同一键表）。
        assert_eq!(catalog_keys("/p", &read), fresh);
    }

    #[test]
    fn without_storage_capability_degrades_to_direct_read() {
        // 不声明 storage 能力：get/set 返回 Denied，必须不 panic 且返回
        // 直读的正确键表。
        let _mock = MockHost::install().with_capabilities(&["project.read"]);
        let (_f, read) = Fixture::new();
        let keys = catalog_keys("/p", &read);
        assert!(keys.contains(&"ktor".to_string()), "{keys:?}");
        assert!(keys.contains(&"ktorx".to_string()), "{keys:?}");
        assert!(
            stored_entry("/p").is_none(),
            "denied write must not store anything"
        );
    }
}
