//! search-provider（Batch 3）：`kotlin-toolchain` 自定义搜索类目
//! （Search Everywhere，API 1.13；SDK trait 见
//! `sdk/rust/openidea-plugin/src/search.rs`）。
//!
//! 五类实体与目标：
//! - 模块（`model::read_project().modules`）→ Location 跳 module.yaml 的
//!   `product:` 行，无 product 时跳第 0 行；
//! - catalog key（`cache::catalog_keys`，即 completion 的声明键 + 引用键
//!   清单）→ Location 跳 `catalogrefs::catalog_key_refs` 找到的第一处真实
//!   引用；无引用时回退旧版 [`catalog_anchor`] 的 `{root}/module.yaml` 第 0 行
//!   （文件缺失时退到同工程可读的 project.yaml / 首个 module.yaml，避免宿主
//!   整页校验因缺文件失败）；
//! - 依赖（`moduletree::dep_refs_with_lines`）→ Location 跳 module.yaml 的
//!   依赖引用行；
//! - 任务/运行配置（`runconfigs::configurations_for`）→ Command 目标，命令为
//!   已声明的 `run-kotlin` / `test-kotlin`，`arg` 为配置 id（选中后由宿主
//!   执行命令，查询阶段绝不启动任何进程）；
//! - mainClass 候选（`mainclass::cached_candidate_hits`）→ Location 跳源文件
//!   的 `fun main` / `public static void main` 行。
//!
//! 匹配：空 query 返回初始建议（模块优先；受 host limit 与
//! [`INITIAL_SUGGESTION_LIMIT`] 约束）；非空大小写不敏感子串；顺序
//! 模块 → catalog → 依赖 → 任务 → mainClass；按 limit 截断并给 has_more。
//!
//! 宿主校验（crates/ide-host/src/plugins/search.rs）：id 非空、≤256 字节且
//! 页内唯一；title 1..=1024 字节、description ≤4096 字节、二者无控制字符；
//! Location 必须落在项目内且 range 在文档 UTF-16 行范围内；Command 只能是本
//! 插件 `contributes.commands` 声明的命令、arg ≤16 KiB；整页元数据 ≤1 MiB、
//! 总查询预算 2 秒。本模块只做本地读（全部经 project.read）并在组装 item 时
//! 自检这些约束。

use crate::{cache, catalogrefs, mainclass, model, moduletree, quickfix, runconfigs};
use openidea_plugin::host::Invocation;
use openidea_plugin::search::{SearchItem, SearchPage, SearchProvider, SearchTarget};
use openidea_plugin::{Error, Location, Position, Range};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// 本 provider 响应的搜索类目（与 plugin.toml `[[contributes.searchCategories]]`
/// 的 id 一致）。
pub const CATEGORY: &str = "kotlin-toolchain";

/// 空 query 初始建议的模块数上限（宿主初始 limit 也是 50）。
pub const INITIAL_SUGGESTION_LIMIT: u32 = 50;

/// 已声明的运行命令：运行配置 / 测试配置选中后由宿主执行。
pub const RUN_COMMAND: &str = "run-kotlin";
pub const TEST_COMMAND: &str = "test-kotlin";

/// 宿主对单页元数据的上限（1 MiB）。
const MAX_PAGE_BYTES: usize = 1 << 20;

/// 单条候选的 Location 定位（绝对路径 + 0-based 行）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceHit {
    pub name: String,
    pub path: String,
    pub line: u32,
}

/// 一个运行/测试配置的 Command 候选。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandHit {
    /// 配置 id（也用于 item id 与 Command arg，稳定唯一）。
    pub config_id: String,
    /// 展示标题（配置名，如 `app (Toolchain test)`）。
    pub title: String,
    /// 展示描述（`kotlin run -m app`，隐藏 `--format=teamcity`）。
    pub description: String,
    /// 已声明的本插件命令 id（[`RUN_COMMAND`] 或 [`TEST_COMMAND`]）。
    pub command: String,
    /// Command 目标携带的参数（配置 id）。
    pub arg: String,
    /// 配置所属模块的 module.yaml 路径（item id 的 `@path` 段）。
    pub module_path: String,
}

/// 搜索数据源抽象（生产实现 [`ProjectSearchSources`]，测试注入假源）。
pub trait SearchDataSource {
    /// 模块清单。
    fn modules(&self) -> Vec<SourceHit>;
    /// catalog 键名清单（查询过滤后只为实际返回的键解析锚点）。
    fn catalog_keys(&self) -> Vec<String>;
    /// 单个 catalog 键的跳转锚点（真实引用或回退）。
    fn catalog_anchor(&self, key: &str) -> SourceHit;
    /// module.yaml 依赖引用清单。
    fn dependencies(&self) -> Vec<SourceHit>;
    /// 运行/测试配置清单。
    fn run_configs(&self) -> Vec<CommandHit>;
    /// mainClass 候选清单。
    fn main_classes(&self) -> Vec<SourceHit>;
}

/// catalog 键锚点解析（保留旧版纯函数）：catalogrefs 反查到的真实引用位置
/// 取第一条作为锚点；无任何引用时回退 `{root}/module.yaml` line 0。
pub fn catalog_anchor(root: &str, key: &str, refs: &[Location]) -> SourceHit {
    let fallback = format!("{}/module.yaml", root.trim_end_matches('/'));
    refs.first()
        .map(|l| SourceHit {
            name: key.to_string(),
            path: l.path.clone(),
            line: l.range.start.line,
        })
        .unwrap_or_else(|| SourceHit {
            name: key.to_string(),
            path: fallback,
            line: 0,
        })
}

/// 通用 search provider，泛化于任何 [`SearchDataSource`]。
pub struct CatalogSearch<S: SearchDataSource> {
    pub source: S,
}

enum Candidate {
    Module(SourceHit),
    Catalog(String),
    Dependency(SourceHit),
    Task(CommandHit),
    MainClass(SourceHit),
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
        let initial = query.is_empty();
        let mut candidates: Vec<Candidate> = Vec::new();
        if initial {
            for h in self.source.modules() {
                candidates.push(Candidate::Module(h));
            }
        } else {
            let needle = query.to_lowercase();
            let matched = |name: &str| name.to_lowercase().contains(&needle);
            for h in self.source.modules() {
                if matched(&h.name) {
                    candidates.push(Candidate::Module(h));
                }
            }
            for key in self.source.catalog_keys() {
                if matched(&key) {
                    candidates.push(Candidate::Catalog(key));
                }
            }
            for h in self.source.dependencies() {
                if matched(&h.name) {
                    candidates.push(Candidate::Dependency(h));
                }
            }
            for h in self.source.run_configs() {
                if matched(&h.title) {
                    candidates.push(Candidate::Task(h));
                }
            }
            for h in self.source.main_classes() {
                if matched(&h.name) {
                    candidates.push(Candidate::MainClass(h));
                }
            }
        }

        let effective_limit = if initial {
            limit.min(INITIAL_SUGGESTION_LIMIT)
        } else {
            limit
        };
        let mut items: Vec<SearchItem> = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut total_bytes = 0usize;
        let mut iter = candidates.into_iter();
        let mut budget_full = false;
        while (items.len() as u64) < effective_limit as u64 {
            let Some(cand) = iter.next() else { break };
            let built = match cand {
                Candidate::Module(h) => location_item("module", &h),
                Candidate::Catalog(key) => {
                    let h = self.source.catalog_anchor(&key);
                    location_item("catalog", &h)
                }
                Candidate::Dependency(h) => location_item("dependency", &h),
                Candidate::Task(h) => command_item(&h),
                Candidate::MainClass(h) => location_item("mainclass", &h),
            };
            let Some((item, bytes)) = built else { continue };
            if !seen_ids.insert(item.id.clone()) {
                continue;
            }
            if total_bytes + bytes > MAX_PAGE_BYTES {
                budget_full = true;
                break;
            }
            total_bytes += bytes;
            items.push(item);
        }
        let has_more = budget_full || iter.next().is_some();
        Ok(SearchPage { items, has_more })
    }
}

/// 由 [`SourceHit`] 组装 Location 搜索条目：id = `<kind>:<name>@<path>`，
/// title = name，description = path。range 用行首零宽区间：宿主会校验
/// end 列不超过该行 UTF-16 长度，而 SourceHit 只带行号（旧实现的
/// name 长度占位在短行上会越界导致整页被拒）。
fn location_item(kind: &str, h: &SourceHit) -> Option<(SearchItem, usize)> {
    let id = item_id(kind, &h.name, &h.path)?;
    let title = clean_text(&h.name, 1024);
    if title.is_empty() {
        return None;
    }
    let description = clean_text(&h.path, 4096);
    let description = (!description.is_empty()).then_some(description);
    let item = SearchItem {
        id,
        title,
        description,
        target: SearchTarget::Location(Location {
            path: h.path.clone(),
            range: Range::new(Position::new(h.line, 0), Position::new(h.line, 0)),
        }),
    };
    let bytes = item_bytes(&item);
    Some((item, bytes))
}

/// 由 [`CommandHit`] 组装 Command 搜索条目：只允许已声明命令，arg 为配置 id。
fn command_item(h: &CommandHit) -> Option<(SearchItem, usize)> {
    if !is_supported_command(&h.command) {
        return None;
    }
    let id = item_id("task", &h.config_id, &h.module_path)?;
    let title = clean_text(&h.title, 1024);
    if title.is_empty() {
        return None;
    }
    let description = clean_text(&h.description, 4096);
    let description = (!description.is_empty()).then_some(description);
    let item = SearchItem {
        id,
        title,
        description,
        target: SearchTarget::Command {
            id: h.command.clone(),
            arg: Some(h.arg.clone()),
        },
    };
    let bytes = item_bytes(&item);
    Some((item, bytes))
}

/// 本 provider 可用的已声明命令集合（plugin.toml `[[contributes.commands]]`）。
fn is_supported_command(id: &str) -> bool {
    matches!(id, RUN_COMMAND | TEST_COMMAND)
}

fn item_id(kind: &str, name: &str, path: &str) -> Option<String> {
    let raw = format!("{kind}:{name}@{path}");
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_control() { '_' } else { c })
        .collect();
    if cleaned.is_empty() || cleaned.len() > 256 {
        None
    } else {
        Some(cleaned)
    }
}

fn clean_text(s: &str, max_bytes: usize) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    truncate_utf8(cleaned.trim(), max_bytes)
}

fn truncate_utf8(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = 0;
    for (idx, ch) in s.char_indices() {
        if idx + ch.len_utf8() > max_bytes {
            break;
        }
        end = idx + ch.len_utf8();
    }
    s[..end].trim_end().to_string()
}

fn item_bytes(item: &SearchItem) -> usize {
    let target = match &item.target {
        SearchTarget::Location(loc) => loc.path.len(),
        SearchTarget::Command { id, arg } => id.len() + arg.as_ref().map_or(0, String::len),
    };
    item.id.len() + item.title.len() + item.description.as_ref().map_or(0, String::len) + target
}

/// Injected project reader/finder closure shapes used by [`ProjectSearchSources`].
pub type ReadFn = Rc<dyn Fn(&str) -> Option<String>>;
pub type FindFn = Rc<dyn Fn(&str, u32) -> Vec<String>>;

/// 生产数据源：项目根 + 注入的 project.read / project.find_files 闭包。
/// 内部对 read 做单次查询内 memoize（2s 预算），不触碰任何窗口/进程 API。
pub struct ProjectSearchSources {
    pub root: String,
    read: ReadFn,
    find: FindFn,
    read_cache: RefCell<HashMap<String, Option<String>>>,
}

impl ProjectSearchSources {
    pub fn new(root: String, read: ReadFn, find: FindFn) -> Self {
        let mut root = root.replace('\\', "/");
        while root.len() > 1 && root.ends_with('/') {
            root.pop();
        }
        Self {
            root,
            read,
            find,
            read_cache: RefCell::new(HashMap::new()),
        }
    }

    fn read_cached(&self, path: &str) -> Option<String> {
        let mut cache = self.read_cache.borrow_mut();
        if let Some(hit) = cache.get(path) {
            return hit.clone();
        }
        let value = (self.read)(path);
        cache.insert(path.to_string(), value.clone());
        value
    }

    fn join_root(&self, name: &str) -> String {
        if self.root.is_empty() {
            name.to_string()
        } else {
            format!("{}/{}", self.root, name)
        }
    }

    fn module_yaml_path(&self, m: &model::ToolchainModule) -> String {
        let rel = m.path.trim_matches('/');
        if rel.is_empty() {
            self.join_root("module.yaml")
        } else {
            format!("{}/{rel}/module.yaml", self.root)
        }
    }

    fn gav_table(&self) -> Vec<(String, String)> {
        let mut gav: Vec<(String, String)> = Vec::new();
        for (name, is_toml) in [
            (quickfix::CATALOG_TOML_NAME, true),
            (quickfix::CATALOG_YAML_NAME, false),
        ] {
            let Some(text) = self.read_cached(&self.join_root(name)) else {
                continue;
            };
            let entries = if is_toml {
                quickfix::catalog_gav_toml(&text)
            } else {
                quickfix::catalog_gav_yaml(&text)
            };
            for (k, g) in entries {
                if !gav.iter().any(|(ek, _)| ek == &k) {
                    gav.push((k, g));
                }
            }
        }
        gav
    }
}

impl SearchDataSource for ProjectSearchSources {
    fn modules(&self) -> Vec<SourceHit> {
        let read = |p: &str| self.read_cached(p);
        let project = model::read_project(&self.root, &read);
        project
            .modules
            .iter()
            .map(|m| SourceHit {
                name: m.id.clone(),
                path: self.module_yaml_path(m),
                line: m.product_span.map(|s| s.line).unwrap_or(0),
            })
            .collect()
    }

    fn catalog_keys(&self) -> Vec<String> {
        let read = |p: &str| self.read_cached(p);
        cache::catalog_keys(&self.root, &read)
    }

    fn catalog_anchor(&self, key: &str) -> SourceHit {
        let refs = catalogrefs::catalog_key_refs(&self.root, key);
        if !refs.is_empty() {
            return catalog_anchor(&self.root, key, &refs);
        }
        let fallback = catalog_anchor(&self.root, key, &[]);
        if self.read_cached(&fallback.path).is_some() {
            return fallback;
        }
        // 多模块工程通常没有根 module.yaml：回退到可读的 project.yaml 或首个
        // module.yaml，避免宿主的 Location 校验因缺文件拒绝整页。
        let project_yaml = self.join_root("project.yaml");
        if self.read_cached(&project_yaml).is_some() {
            return SourceHit {
                name: key.to_string(),
                path: project_yaml,
                line: 0,
            };
        }
        let read = |p: &str| self.read_cached(p);
        let project = model::read_project(&self.root, &read);
        if let Some(m) = project.modules.first() {
            let path = self.module_yaml_path(m);
            if self.read_cached(&path).is_some() {
                return SourceHit {
                    name: key.to_string(),
                    path,
                    line: m.product_span.map(|s| s.line).unwrap_or(0),
                };
            }
        }
        fallback
    }

    fn dependencies(&self) -> Vec<SourceHit> {
        let read = |p: &str| self.read_cached(p);
        let project = model::read_project(&self.root, &read);
        let gav = self.gav_table();
        let mut out = Vec::new();
        for m in &project.modules {
            let yaml_path = self.module_yaml_path(m);
            let Some(text) = self.read_cached(&yaml_path) else {
                continue;
            };
            let rel = if m.path.is_empty() {
                "."
            } else {
                m.path.as_str()
            };
            for (dep, line) in moduletree::dep_refs_with_lines(&text, rel, &gav) {
                out.push(SourceHit {
                    name: dep.label,
                    path: yaml_path.clone(),
                    line,
                });
            }
        }
        out
    }

    fn run_configs(&self) -> Vec<CommandHit> {
        let read = |p: &str| self.read_cached(p);
        let mut out = Vec::new();
        for c in runconfigs::configurations_for(&self.root, &read) {
            let cfg = c.launch.config;
            let command = if cfg.test { TEST_COMMAND } else { RUN_COMMAND };
            let args: Vec<&str> = cfg
                .args
                .iter()
                .map(String::as_str)
                .filter(|a| *a != "--format=teamcity")
                .collect();
            let module_path = cfg
                .cwd
                .as_deref()
                .map(|cwd| format!("{}/module.yaml", cwd.trim_end_matches(['/', '\\'])))
                .unwrap_or_else(|| self.join_root("module.yaml"));
            let arg = cfg.id.clone();
            out.push(CommandHit {
                config_id: cfg.id,
                title: cfg.name,
                description: format!("kotlin {}", args.join(" ")),
                command: command.to_string(),
                arg,
                module_path,
            });
        }
        out
    }

    fn main_classes(&self) -> Vec<SourceHit> {
        let read = |p: &str| self.read_cached(p);
        let find = |glob: &str, limit: u32| (self.find)(glob, limit);
        let project = model::read_project(&self.root, &read);
        let mut out = Vec::new();
        for m in &project.modules {
            let yaml_path = self.module_yaml_path(m);
            for hit in mainclass::cached_candidate_hits(&self.root, &yaml_path, &find, &read) {
                out.push(SourceHit {
                    name: hit.class,
                    path: hit.path,
                    line: hit.line,
                });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    struct FakeSource;
    impl SearchDataSource for FakeSource {
        fn modules(&self) -> Vec<SourceHit> {
            vec![
                SourceHit {
                    name: "app".into(),
                    path: "P:/proj/app/module.yaml".into(),
                    line: 1,
                },
                SourceHit {
                    name: "lib".into(),
                    path: "P:/proj/lib/module.yaml".into(),
                    line: 0,
                },
            ]
        }
        fn catalog_keys(&self) -> Vec<String> {
            vec!["compose".into(), "coroutines".into()]
        }
        fn catalog_anchor(&self, key: &str) -> SourceHit {
            let line = if key == "compose" { 3 } else { 7 };
            SourceHit {
                name: key.into(),
                path: "P:/proj/app/module.yaml".into(),
                line,
            }
        }
        fn dependencies(&self) -> Vec<SourceHit> {
            vec![SourceHit {
                name: "$catalog.compose".into(),
                path: "P:/proj/app/module.yaml".into(),
                line: 2,
            }]
        }
        fn run_configs(&self) -> Vec<CommandHit> {
            vec![CommandHit {
                config_id: "kt-jvm.app.run".into(),
                title: "app (Toolchain run)".into(),
                description: "kotlin run -m app".into(),
                command: RUN_COMMAND.into(),
                arg: "kt-jvm.app.run".into(),
                module_path: "P:/proj/app/module.yaml".into(),
            }]
        }
        fn main_classes(&self) -> Vec<SourceHit> {
            vec![SourceHit {
                name: "com.example.MainKt".into(),
                path: "P:/proj/app/src/main.kt".into(),
                line: 1,
            }]
        }
    }

    fn search(query: &str, limit: u32) -> Result<SearchPage, Error> {
        let host = MockHost::install();
        let ctx = host.invocation();
        CatalogSearch { source: FakeSource }.search(CATEGORY, query, limit, &ctx)
    }

    fn collect(page: &SearchPage) -> Vec<(String, String)> {
        page.items
            .iter()
            .map(|it| (it.id.clone(), it.title.clone()))
            .collect()
    }

    fn assert_location(item: &SearchItem, path: &str, line: u32) {
        match &item.target {
            SearchTarget::Location(loc) => {
                assert_eq!(loc.path, path);
                assert_eq!(loc.range.start, Position::new(line, 0));
                assert_eq!(loc.range.end, Position::new(line, 0));
            }
            other => panic!("应为 Location，实际 {other:?}"),
        }
    }

    #[test]
    fn empty_query_returns_module_initial_suggestions_only() {
        let page = search("", 10).expect("search ok");
        let got = collect(&page);
        assert_eq!(
            got,
            vec![
                ("module:app@P:/proj/app/module.yaml".into(), "app".into()),
                ("module:lib@P:/proj/lib/module.yaml".into(), "lib".into()),
            ],
            "空 query 初始建议模块优先"
        );
        assert!(!page.has_more);
        assert_location(&page.items[0], "P:/proj/app/module.yaml", 1);
    }

    #[test]
    fn empty_query_suggestions_are_capped_and_report_more() {
        struct ManyModules;
        impl SearchDataSource for ManyModules {
            fn modules(&self) -> Vec<SourceHit> {
                (0..60)
                    .map(|i| SourceHit {
                        name: format!("m{i}"),
                        path: format!("P:/proj/m{i}/module.yaml"),
                        line: 0,
                    })
                    .collect()
            }
            fn catalog_keys(&self) -> Vec<String> {
                vec!["never-shown".into()]
            }
            fn catalog_anchor(&self, key: &str) -> SourceHit {
                SourceHit {
                    name: key.into(),
                    path: "P:/proj/module.yaml".into(),
                    line: 0,
                }
            }
            fn dependencies(&self) -> Vec<SourceHit> {
                Vec::new()
            }
            fn run_configs(&self) -> Vec<CommandHit> {
                Vec::new()
            }
            fn main_classes(&self) -> Vec<SourceHit> {
                Vec::new()
            }
        }
        let host = MockHost::install();
        let ctx = host.invocation();
        let page = CatalogSearch {
            source: ManyModules,
        }
        .search(CATEGORY, "", 200, &ctx)
        .expect("search ok");
        assert_eq!(page.items.len(), INITIAL_SUGGESTION_LIMIT as usize);
        assert!(page.has_more);
        assert!(page.items.iter().all(|i| i.id.starts_with("module:")));
    }

    #[test]
    fn query_matches_case_insensitive_substring_across_sources() {
        let page = search("APP", 10).expect("search ok");
        assert_eq!(
            collect(&page),
            vec![
                ("module:app@P:/proj/app/module.yaml".into(), "app".into()),
                (
                    "task:kt-jvm.app.run@P:/proj/app/module.yaml".into(),
                    "app (Toolchain run)".into()
                ),
            ],
            "模块与任务标题都大小写不敏感命中，顺序模块在前"
        );
        // catalog 与依赖（同一引用文本）都命中 "ComP"。
        let page = search("ComP", 10).expect("search ok");
        assert_eq!(
            collect(&page),
            vec![
                (
                    "catalog:compose@P:/proj/app/module.yaml".into(),
                    "compose".into()
                ),
                (
                    "dependency:$catalog.compose@P:/proj/app/module.yaml".into(),
                    "$catalog.compose".into()
                ),
            ]
        );
        assert_location(&page.items[0], "P:/proj/app/module.yaml", 3);
    }

    #[test]
    fn five_entity_kinds_follow_contract_order() {
        struct SharedSource;
        impl SearchDataSource for SharedSource {
            fn modules(&self) -> Vec<SourceHit> {
                vec![SourceHit {
                    name: "shared".into(),
                    path: "P:/proj/shared/module.yaml".into(),
                    line: 0,
                }]
            }
            fn catalog_keys(&self) -> Vec<String> {
                vec!["shared".into()]
            }
            fn catalog_anchor(&self, key: &str) -> SourceHit {
                SourceHit {
                    name: key.into(),
                    path: "P:/proj/app/module.yaml".into(),
                    line: 5,
                }
            }
            fn dependencies(&self) -> Vec<SourceHit> {
                vec![SourceHit {
                    name: "shared-dep".into(),
                    path: "P:/proj/app/module.yaml".into(),
                    line: 6,
                }]
            }
            fn run_configs(&self) -> Vec<CommandHit> {
                vec![CommandHit {
                    config_id: "kt-jvm.shared.run".into(),
                    title: "shared (Toolchain run)".into(),
                    description: "kotlin run -m shared".into(),
                    command: RUN_COMMAND.into(),
                    arg: "kt-jvm.shared.run".into(),
                    module_path: "P:/proj/shared/module.yaml".into(),
                }]
            }
            fn main_classes(&self) -> Vec<SourceHit> {
                vec![SourceHit {
                    name: "shared.MainKt".into(),
                    path: "P:/proj/shared/src/main.kt".into(),
                    line: 2,
                }]
            }
        }
        let host = MockHost::install();
        let ctx = host.invocation();
        let page = CatalogSearch {
            source: SharedSource,
        }
        .search(CATEGORY, "shared", 10, &ctx)
        .expect("search ok");
        let got: Vec<&str> = page
            .items
            .iter()
            .map(|i| i.id.split(':').next().unwrap())
            .collect();
        assert_eq!(
            got,
            vec!["module", "catalog", "dependency", "task", "mainclass"],
            "顺序：模块 → catalog → 依赖 → 任务 → mainClass"
        );
    }

    #[test]
    fn limit_truncates_and_reports_has_more() {
        let page = search("", 1).expect("search ok");
        assert_eq!(page.items.len(), 1);
        assert!(page.has_more);
        let page = search("ComP", 1).expect("search ok");
        assert_eq!(page.items.len(), 1);
        assert!(page.has_more);
        let page = search("ComP", 10).expect("search ok");
        assert_eq!(page.items.len(), 2);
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
        assert!(matches!(
            p.search("other", "", 10, &ctx),
            Err(Error::Invalid(_))
        ));
    }

    fn submodule_refs() -> Vec<Location> {
        vec![Location {
            path: "/p/app/module.yaml".to_string(),
            range: Range::new(Position::new(7, 4), Position::new(7, 17)),
        }]
    }

    /// 钉测试（旧版保留）：子模块声明的 catalog 键锚点指向该子模块文件。
    #[test]
    fn search_targets_point_at_declaring_file() {
        let hit = catalog_anchor("/p", "coroutines", &submodule_refs());
        assert_eq!(hit.path, "/p/app/module.yaml");
        assert_eq!(hit.name, "coroutines");
        let hit = catalog_anchor("/p", "orphan", &[]);
        assert_eq!(hit.path, "/p/module.yaml");
    }

    /// 钉测试（旧版保留）：锚点行号是真实声明行并透传为 Location 行。
    #[test]
    fn search_line_is_real_not_zero() {
        let hit = catalog_anchor("/p", "coroutines", &submodule_refs());
        assert_eq!(hit.line, 7);
        struct AnchoredSource;
        impl SearchDataSource for AnchoredSource {
            fn modules(&self) -> Vec<SourceHit> {
                Vec::new()
            }
            fn catalog_keys(&self) -> Vec<String> {
                vec!["coroutines".into()]
            }
            fn catalog_anchor(&self, key: &str) -> SourceHit {
                catalog_anchor("/p", key, &submodule_refs())
            }
            fn dependencies(&self) -> Vec<SourceHit> {
                Vec::new()
            }
            fn run_configs(&self) -> Vec<CommandHit> {
                Vec::new()
            }
            fn main_classes(&self) -> Vec<SourceHit> {
                Vec::new()
            }
        }
        let host = MockHost::install();
        let ctx = host.invocation();
        let page = CatalogSearch {
            source: AnchoredSource,
        }
        .search(CATEGORY, "coroutines", 10, &ctx)
        .expect("search ok");
        assert_location(&page.items[0], "/p/app/module.yaml", 7);
    }

    /// Command 目标：复用已声明命令，arg 携带配置 id，描述是 kotlin 命令行。
    #[test]
    fn command_target_carries_declared_command_and_config_arg() {
        let page = search("Toolchain run", 10).expect("search ok");
        assert_eq!(page.items.len(), 1);
        let item = &page.items[0];
        assert_eq!(item.id, "task:kt-jvm.app.run@P:/proj/app/module.yaml");
        assert_eq!(item.title, "app (Toolchain run)");
        assert_eq!(item.description.as_deref(), Some("kotlin run -m app"));
        match &item.target {
            SearchTarget::Command { id, arg } => {
                assert_eq!(id, RUN_COMMAND);
                assert_eq!(arg.as_deref(), Some("kt-jvm.app.run"));
            }
            other => panic!("应为 Command，实际 {other:?}"),
        }
    }

    /// 未声明命令的 Command 候选被丢弃（宿主只允许本插件声明命令）。
    #[test]
    fn undeclared_command_targets_are_dropped() {
        struct BadCommand;
        impl SearchDataSource for BadCommand {
            fn modules(&self) -> Vec<SourceHit> {
                Vec::new()
            }
            fn catalog_keys(&self) -> Vec<String> {
                Vec::new()
            }
            fn catalog_anchor(&self, key: &str) -> SourceHit {
                SourceHit {
                    name: key.into(),
                    path: "/p/module.yaml".into(),
                    line: 0,
                }
            }
            fn dependencies(&self) -> Vec<SourceHit> {
                Vec::new()
            }
            fn run_configs(&self) -> Vec<CommandHit> {
                vec![CommandHit {
                    config_id: "bad".into(),
                    title: "bad task".into(),
                    description: "x".into(),
                    command: "not-declared".into(),
                    arg: "x".into(),
                    module_path: "/p/module.yaml".into(),
                }]
            }
            fn main_classes(&self) -> Vec<SourceHit> {
                Vec::new()
            }
        }
        let host = MockHost::install();
        let ctx = host.invocation();
        let page = CatalogSearch { source: BadCommand }
            .search(CATEGORY, "bad", 10, &ctx)
            .expect("search ok");
        assert!(page.items.is_empty());
    }

    /// 自检：控制字符被清理、超长 field 截断、重复 id 只出一条。
    #[test]
    fn items_are_sanitized_deduped_and_bounded() {
        struct DirtySource;
        impl SearchDataSource for DirtySource {
            fn modules(&self) -> Vec<SourceHit> {
                let long = "x".repeat(2000);
                vec![
                    SourceHit {
                        name: "bad\nname".into(),
                        path: "/p/app/module.yaml".into(),
                        line: 0,
                    },
                    SourceHit {
                        name: "bad\nname".into(),
                        path: "/p/app/module.yaml".into(),
                        line: 0,
                    },
                    SourceHit {
                        name: long,
                        path: "/p/app/module.yaml".into(),
                        line: 0,
                    },
                ]
            }
            fn catalog_keys(&self) -> Vec<String> {
                Vec::new()
            }
            fn catalog_anchor(&self, key: &str) -> SourceHit {
                SourceHit {
                    name: key.into(),
                    path: "/p/module.yaml".into(),
                    line: 0,
                }
            }
            fn dependencies(&self) -> Vec<SourceHit> {
                Vec::new()
            }
            fn run_configs(&self) -> Vec<CommandHit> {
                Vec::new()
            }
            fn main_classes(&self) -> Vec<SourceHit> {
                Vec::new()
            }
        }
        let host = MockHost::install();
        let ctx = host.invocation();
        let page = CatalogSearch {
            source: DirtySource,
        }
        .search(CATEGORY, "bad", 10, &ctx)
        .expect("search ok");
        assert_eq!(page.items.len(), 1, "重复 id 去重");
        let item = &page.items[0];
        assert!(!item.title.chars().any(char::is_control));
        assert!(item.title.len() <= 1024);
        assert!(
            item.description
                .as_deref()
                .is_none_or(|d| d.len() <= 4096 && !d.chars().any(char::is_control))
        );
    }

    /// plugin.toml 必须声明 searchCategories 类目与两个运行命令。
    #[test]
    fn plugin_toml_declares_search_category_and_run_commands() {
        let toml = include_str!("../plugin.toml");
        let mut categories: Vec<(String, String)> = Vec::new();
        let mut commands: Vec<String> = Vec::new();
        let mut block = "";
        let mut id = String::new();
        let mut title = String::new();
        for line in toml.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("[[") {
                match block {
                    "search" => {
                        categories.push((std::mem::take(&mut id), std::mem::take(&mut title)))
                    }
                    "command" => commands.push(std::mem::take(&mut id)),
                    _ => {}
                }
                block = if trimmed == "[[contributes.searchCategories]]" {
                    "search"
                } else if trimmed == "[[contributes.commands]]" {
                    "command"
                } else {
                    ""
                };
                continue;
            }
            if let Some(v) = trimmed.strip_prefix("id = \"") {
                if block == "search" || block == "command" {
                    id = v.trim_end_matches('"').to_string();
                }
            } else if let Some(v) = trimmed.strip_prefix("title = \"")
                && block == "search"
            {
                title = v.trim_end_matches('"').to_string();
            }
        }
        match block {
            "search" => categories.push((id, title)),
            "command" => commands.push(id),
            _ => {}
        }
        assert!(
            categories
                .iter()
                .any(|(i, t)| i == CATEGORY && t == "Kotlin Toolchain"),
            "missing searchCategories kotlin-toolchain: {categories:?}"
        );
        for cmd in [RUN_COMMAND, TEST_COMMAND] {
            assert!(commands.iter().any(|c| c == cmd), "missing command {cmd}");
        }
    }
}
