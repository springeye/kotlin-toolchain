//! search-provider（Task 6 / P3⑤）：`kotlin-toolchain` 自定义搜索类目
//! （Search Everywhere，API 1.11）。
//!
//! SDK trait 签名核实（sdk/rust/openidea-plugin/src/search.rs:28，rev 07f28f1）：
//! ```text
//! pub trait SearchProvider {
//!     fn search(&mut self, category: &str, query: &str, limit: u32, ctx: &Invocation)
//!         -> Result<SearchPage, Error>;
//! }
//! pub struct SearchItem { id, title, description: Option<String>, target: SearchTarget }
//! pub enum SearchTarget { Location(Location), Command { id, arg } }
//! // Location = types.rs:726 { path: String, range: Range }（0-based 行/UTF-16 列）
//! ```
//!
//! 裁定（本任务）：数据源不直连 schema_data / completion（并行模块），
//! 抽象为 [`SearchDataSource`] trait——模块名、catalog key、yaml 键名三类
//! 各出一个 [`SourceHit`] 列表；测试注入假源，Task 7 集成时把真源
//! （内存模块清单 / completion 词表 / schema_data top_keys）接上。
//!
//! 行为：
//! - 仅响应 category `kotlin-toolchain`，其他类目返回 `Error::Invalid`。
//! - query 为空 → 全部条目；否则按名称大小写不敏感子串匹配。
//! - 顺序：模块名 → catalog key → yaml 键名；截断到 limit 并给 has_more。
//! - 命中 target 一律 `SearchTarget::Location`（直达行）。

use openidea_plugin::host::Invocation;
use openidea_plugin::search::{SearchItem, SearchPage, SearchProvider, SearchTarget};
use openidea_plugin::{Error, Location, Position, Range};

/// 本 provider 响应的搜索类目（与 T7 将声明的 `[[contributes.searchCategories]]` 一致）。
pub const CATEGORY: &str = "kotlin-toolchain";

/// 单条候选：名称 + 定位（绝对路径 + 0-based 行）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceHit {
    pub name: String,
    pub path: String,
    pub line: u32,
}

/// 搜索数据源抽象（Task 7 注入真源）。
pub trait SearchDataSource {
    /// 模块名清单。
    fn modules(&self) -> Vec<SourceHit>;
    /// catalog 键（词表）。
    fn catalog_keys(&self) -> Vec<SourceHit>;
    /// yaml 键名（schema 顶层键）。
    fn yaml_keys(&self) -> Vec<SourceHit>;
}

/// catalog 键锚点解析（计划三 Task 3）：catalogrefs 反查到的真实引用位置
/// 中取第一条作为锚点——target 指向声明该键的子模块配置文件与实际行；
/// 无任何引用（仅声明未引用等）时回退 `{root}/module.yaml` line 0。
/// 列沿用既有 UTF-16 约定（item() 内 encode_utf16 计长）。
pub fn catalog_anchor(root: &str, key: &str, refs: &[Location]) -> SourceHit {
    let fallback = format!("{}/module.yaml", root.trim_end_matches('/'));
    refs.first()
        .map(|l| SourceHit { name: key.to_string(), path: l.path.clone(), line: l.range.start.line })
        .unwrap_or_else(|| SourceHit { name: key.to_string(), path: fallback, line: 0 })
}

/// 通用 search provider，泛化于任何 [`SearchDataSource`]。
pub struct CatalogSearch<S: SearchDataSource> {
    /// 数据源（Task 7 注入真源）。
    pub source: S,
}

impl<S: SearchDataSource> SearchProvider for CatalogSearch<S> {
    fn search(
        &mut self,
        category: &str,
        query: &str,
        limit: u32,
        _ctx: &Invocation,
    ) -> Result<SearchPage, Error> {
        if category != CATEGORY {
            return Err(Error::Invalid(format!(
                "类目 {category:?} 不由本 provider 处理（仅 {CATEGORY}）"
            )));
        }
        let q = query.to_lowercase();
        let mut items: Vec<SearchItem> = Vec::new();
        for (kind, hits) in [
            ("module", self.source.modules()),
            ("catalog", self.source.catalog_keys()),
            ("yaml-key", self.source.yaml_keys()),
        ] {
            for h in hits {
                if !q.is_empty() && !h.name.to_lowercase().contains(&q) {
                    continue;
                }
                items.push(item(kind, &h));
            }
        }
        let has_more = items.len() as u64 > limit as u64;
        items.truncate(limit as usize);
        Ok(SearchPage { items, has_more })
    }
}

/// 由 [`SourceHit`] 组装搜索条目：id = `<kind>:<name>@<path>`（T6 Minor③：
/// path 入 id 消同名冲突），target 一律 Location 直达行。range 终列为
/// 占位（T6 Minor④：SourceHit 只带行号，真实列需改动已审签名；本任务维持）。
fn item(kind: &str, h: &SourceHit) -> SearchItem {
    let len = h.name.chars().map(|c| c.len_utf16() as u32).sum::<u32>();
    SearchItem {
        id: format!("{kind}:{}@{}", h.name, h.path),
        title: h.name.clone(),
        description: Some(h.path.clone()),
        target: SearchTarget::Location(Location {
            path: h.path.clone(),
            range: Range::new(Position::new(h.line, 0), Position::new(h.line, len)),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    /// 假数据源：三类各若干条（Task 7 换真源）。
    struct FakeSource;
    impl SearchDataSource for FakeSource {
        fn modules(&self) -> Vec<SourceHit> {
            vec![
                SourceHit { name: "app".into(), path: "P:/proj/app".into(), line: 0 },
                SourceHit { name: "lib".into(), path: "P:/proj/lib".into(), line: 0 },
            ]
        }
        fn catalog_keys(&self) -> Vec<SourceHit> {
            vec![
                SourceHit { name: "compose".into(), path: "P:/proj/app/module.yaml".into(), line: 3 },
                SourceHit { name: "coroutines".into(), path: "P:/proj/app/module.yaml".into(), line: 7 },
            ]
        }
        fn yaml_keys(&self) -> Vec<SourceHit> {
            vec![
                SourceHit { name: "product".into(), path: "P:/proj/app/module.yaml".into(), line: 0 },
                SourceHit { name: "dependencies".into(), path: "P:/proj/app/module.yaml".into(), line: 1 },
            ]
        }
    }

    fn search(query: &str, limit: u32) -> Result<SearchPage, Error> {
        let host = MockHost::install();
        let ctx = host.invocation();
        CatalogSearch { source: FakeSource }.search(CATEGORY, query, limit, &ctx)
    }

    fn collect(page: &SearchPage) -> Vec<(String, String)> {
        page.items.iter().map(|it| (it.id.clone(), it.title.clone())).collect()
    }

    fn assert_location(item: &SearchItem, path: &str, line: u32) {
        match &item.target {
            SearchTarget::Location(loc) => {
                assert_eq!(loc.path, path);
                assert_eq!(loc.range.start, Position::new(line, 0));
                assert_eq!(loc.range.end.line, line);
            }
            other => panic!("应为 Location，实际 {other:?}"),
        }
    }

    #[test]
    fn empty_query_returns_all_three_sources_in_order() {
        let page = search("", 10).expect("search ok");
        let got = collect(&page);
        assert_eq!(
            got,
            vec![
                ("module:app@P:/proj/app".into(), "app".into()),
                ("module:lib@P:/proj/lib".into(), "lib".into()),
                ("catalog:compose@P:/proj/app/module.yaml".into(), "compose".into()),
                ("catalog:coroutines@P:/proj/app/module.yaml".into(), "coroutines".into()),
                ("yaml-key:product@P:/proj/app/module.yaml".into(), "product".into()),
                ("yaml-key:dependencies@P:/proj/app/module.yaml".into(), "dependencies".into()),
            ],
            "顺序：模块名 → catalog key → yaml 键名"
        );
        assert!(!page.has_more);
        assert_location(&page.items[2], "P:/proj/app/module.yaml", 3);
    }

    #[test]
    fn query_matches_case_insensitive_substring_across_sources() {
        // "co" 命中两个 catalog key；模块/yaml 键名无 "co" 子串。
        let page = search("CO", 10).expect("search ok");
        let got = collect(&page);
        assert_eq!(
            got,
            vec![
                ("catalog:compose@P:/proj/app/module.yaml".into(), "compose".into()),
                ("catalog:coroutines@P:/proj/app/module.yaml".into(), "coroutines".into()),
            ]
        );
        assert_location(&page.items[0], "P:/proj/app/module.yaml", 3);
        // 模块名与 yaml 键名也参与匹配（跨类目）。
        let page = search("app", 10).expect("search ok");
        assert_eq!(collect(&page), vec![("module:app@P:/proj/app".into(), "app".into())]);
    }

    #[test]
    fn limit_truncates_and_reports_has_more() {
        let page = search("", 4).expect("search ok");
        assert_eq!(page.items.len(), 4);
        assert!(page.has_more);
        let page = search("app", 1).expect("search ok");
        assert_eq!(page.items.len(), 1);
        assert!(!page.has_more);
    }

    #[test]
    fn non_matching_query_yields_empty_without_has_more() {
        let page = search("zzz", 10).expect("search ok");
        assert!(page.items.is_empty());
        assert!(!page.has_more);
    }

    #[test]
    fn unknown_category_is_rejected() {
        let host = MockHost::install();
        let ctx = host.invocation();
        let mut p = CatalogSearch { source: FakeSource };
        assert!(matches!(p.search("other", "", 10, &ctx), Err(Error::Invalid(_))));
    }

    fn submodule_refs() -> Vec<Location> {
        vec![Location {
            path: "/p/app/module.yaml".to_string(),
            range: Range::new(Position::new(7, 4), Position::new(7, 17)),
        }]
    }

    /// 钉测试（计划三 Task 3 RED→GREEN）：子模块声明的 catalog 键，
    /// 锚点必须指向该子模块文件，而非 `{root}/module.yaml` 假设。
    #[test]
    fn search_targets_point_at_declaring_file() {
        let hit = catalog_anchor("/p", "coroutines", &submodule_refs());
        assert_eq!(hit.path, "/p/app/module.yaml", "锚点指向子模块声明文件，非 root 假设");
        assert_eq!(hit.name, "coroutines");
        // 无引用时回退 {root}/module.yaml（保持旧行为兜底）。
        let hit = catalog_anchor("/p", "orphan", &[]);
        assert_eq!(hit.path, "/p/module.yaml");
    }

    /// 钉测试：锚点行号是真实声明行（非 0 占位），并透传为 Location 行。
    #[test]
    fn search_line_is_real_not_zero() {
        let hit = catalog_anchor("/p", "coroutines", &submodule_refs());
        assert_eq!(hit.line, 7, "行号为声明行，非 0 占位");
        // 锚点接入 CatalogSearch 后行号原样透出到 Location。
        struct AnchoredSource;
        impl SearchDataSource for AnchoredSource {
            fn modules(&self) -> Vec<SourceHit> { Vec::new() }
            fn catalog_keys(&self) -> Vec<SourceHit> {
                vec![catalog_anchor("/p", "coroutines", &submodule_refs())]
            }
            fn yaml_keys(&self) -> Vec<SourceHit> { Vec::new() }
        }
        let host = MockHost::install();
        let ctx = host.invocation();
        let page = CatalogSearch { source: AnchoredSource }
            .search(CATEGORY, "coroutines", 10, &ctx)
            .expect("search ok");
        assert_location(&page.items[0], "/p/app/module.yaml", 7);
    }
}
