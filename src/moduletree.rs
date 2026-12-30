//! Kotlin Modules 页签（`[[contributes.views]]` id = `kotlin-modules`；与
//! Kotlin Dependencies `kotlin-dependency-tree`、Kotlin Show `kotlin-show`
//! 共享 `group = "kotlin-toolchain"`，宿主合并为右侧同一个工具窗的三个页签，
//! 模块视图是第一个成员即默认页签）。
//!
//! 页面形态：`Body::Html`（宿主沙盒 iframe，CSP 仅内联脚本/样式与 data: 图片，
//! 注入 `data-theme` 与 `--openidea-*` 主题变量）。顶部标题栏含模块图标、
//! 模块数量 pill、刷新图标按钮与 Sync Project Structure 按钮；正文按
//! Libraries / Applications 分组列出模块卡片（按 product 类型着色图标块、
//! product badge、platforms 彩色 chip），行内 Open（点击主区域也可）打开
//! `module.yaml` 并停靠 product 行；右侧 kebab 菜单提供原 `viewItem.context`
//! 右键入口的等价操作（Show Dependency Tree / Sync Project Structure /
//! Show Modules (View) / Show Tasks (View)）。
//!
//! 依赖子项（`$libs.*`/`$catalog.*`）挂每个模块卡片下方：本地 JS 展开/收起
//! （不整页重绘、不跳滚动），并通过 `openidea.postMessage` fire-and-forget
//! 写入现有 `EXPANDED_KEY` storage；渲染时按 storage 展开态输出初始可见性，
//! 未展开模块的引用列表也预渲染在隐藏面板中（故 render 阶段读取各模块
//! `module.yaml`，仅在存在引用时再读 catalog，单趟、无逐引用放大）。
//!
//! 消息协议（`ViewEvent::Message` → `handle_message`，坏 JSON/未知类型忽略）：
//! `{"type":"open-module","path":"<模块相对路径>"}`、
//! `{"type":"show-deps","path":"<模块相对路径>"}`、
//! `{"type":"sync"}`、`{"type":"show-view","view":"modules"|"tasks"}`、
//! `{"type":"toggle","key":"module:<相对路径>","expanded":true|false}`、
//! `{"type":"refresh"}`。旧 `Activate`/`Expand`/`Collapse`/`Button` 事件保持
//! 兼容（lib.rs 继续处理）。

use crate::model::{self, ProductKind, ToolchainModule, ToolchainProject};
use crate::viewui::{self, html_escape, icon};
use openidea_plugin::views::{Body, View};
use openidea_plugin::{Error, Invocation, NotificationLevel, host};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

/// plugin.toml 里声明的 view id（render/handle 按此分派）。
pub const VIEW_ID: &str = "kotlin-modules";

/// 根节点 key（旧树语义，storage 兼容；仅旧测试引用）；模块节点 key 前缀
/// （后接模块相对路径，`.` = 项目根自身）。
#[cfg(test)]
const ROOT_KEY: &str = "root";
const MODULE_PREFIX: &str = "module:";
/// 依赖引用子节点 key 前缀（`dep:<模块相对路径>:<序号>`）。
pub const DEPS_PREFIX: &str = "dep:";

/// 展开态的 storage 键：按工程根分键的 JSON 数组（展开的节点 key 列表）。
/// Main 是 unit struct，视图状态走 `host::storage` 持久。
/// 历史注：最初是全局单键（两个工程互相污染展开态），2026-12-30 起按
/// root 分键；旧全局键由 [`expanded_keys_for`] 做一次性迁移种子。
const EXPANDED_KEY_PREFIX: &str = "kotlin-toolchain/modules-view-expanded/";
/// 旧版全局单键（迁移源）：首个按新键读取的 root 继承其内容后删除。
const LEGACY_EXPANDED_KEY: &str = "kotlin-toolchain/modules-view-expanded";

/// 最近一次进入渲染/消息处理的工程根：`lib.rs` 的旧 `Expand`/`Collapse`
/// 事件通道调 [`set_expanded`] 时不带 root，用它兜底定位分键。仅旧通道
/// 兼容用；新代码一律走带 root 的 [`expanded_keys_for`] / [`set_expanded_for`]。
static LAST_ROOT: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn note_last_root(root: &str) {
    if let Ok(mut slot) = LAST_ROOT.lock() {
        *slot = Some(String::from(root));
    }
}

fn last_root() -> String {
    LAST_ROOT
        .lock()
        .ok()
        .and_then(|slot| slot.clone())
        .unwrap_or_default()
}

/// storage 键按 root 归一（与 showview 同语义：反斜杠归一、去尾分隔符）。
fn root_key(root: &str) -> String {
    root.replace('\\', "/").trim_end_matches('/').to_owned()
}

fn expanded_storage_key(root: &str) -> String {
    format!("{EXPANDED_KEY_PREFIX}{}", root_key(root))
}

/// 展开的节点 key 集合（按 root 分键读 storage；坏 JSON 视为空集）。
/// 迁移语义：新键不存在而旧全局键存在时，把旧内容一次性种子给当前
/// root（写新键）并删除旧键——两个工程此后互不污染。
pub fn expanded_keys_for(root: &str) -> HashSet<String> {
    let storage_key = expanded_storage_key(root);
    if let Ok(Some(json)) = host::storage::get(&storage_key) {
        return serde_json::from_str::<Vec<String>>(&json)
            .map(|v| v.into_iter().collect())
            .unwrap_or_default();
    }
    if let Ok(Some(json)) = host::storage::get(LEGACY_EXPANDED_KEY) {
        let seeded: HashSet<String> = serde_json::from_str::<Vec<String>>(&json)
            .map(|v| v.into_iter().collect())
            .unwrap_or_default();
        let list: Vec<&String> = seeded.iter().collect();
        if let Ok(list_json) = serde_json::to_string(&list) {
            let _ = host::storage::set(&storage_key, &list_json);
        }
        let _ = host::storage::delete(LEGACY_EXPANDED_KEY);
        return seeded;
    }
    HashSet::new()
}

/// 更新指定 root 下一个节点的展开态并写回 storage（分键）。
pub fn set_expanded_for(root: &str, key: &str, expanded: bool) {
    let storage_key = expanded_storage_key(root);
    let mut keys = expanded_keys_for(root);
    if expanded {
        keys.insert(String::from(key));
    } else {
        keys.remove(key);
    }
    let list: Vec<&String> = keys.iter().collect();
    if let Ok(json) = serde_json::to_string(&list) {
        let _ = host::storage::set(&storage_key, &json);
    }
}

/// 兼容入口：`lib.rs` 旧 `Expand`/`Collapse` 通道不带 root，落到
/// [`last_root`] 记录的工程根（render/handle_message 入口都会刷新记录）。
pub fn set_expanded(key: &str, expanded: bool) {
    set_expanded_for(&last_root(), key, expanded);
}

/// 一个依赖引用子节点：`$libs.<key>`/`$catalog.<key>` 原样引用 + 解析出的
/// GAV（catalog 里查得到时）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepRef {
    pub key: String,
    pub label: String,
    pub detail: String,
}

/// 从 module.yaml 文本提取 catalog 引用子节点：全文本扫 `$libs.`/`$catalog.`
/// （parse_catalog_keys 复用，按 offset 回看前缀区分两种写法），GAV 用
/// catalog 表按 Gradle 段折叠匹配（completion::catalog_name_matches 复用，
/// 官方别名归一语义）。引用原样做 label；catalog 里查不到 GAV 时 detail
/// 只标来源，不猜坐标。
pub fn dep_refs(yaml_text: &str, module_rel: &str, gav: &[(String, String)]) -> Vec<DepRef> {
    dep_refs_with_lines(yaml_text, module_rel, gav)
        .into_iter()
        .map(|(dep, _)| dep)
        .collect()
}

/// [`dep_refs`] 的同源版本，附带每条引用在 `yaml_text` 中的 0-based 行号
/// （Search Everywhere 依赖条目跳 module.yaml 依赖行用）。
pub fn dep_refs_with_lines(
    yaml_text: &str,
    module_rel: &str,
    gav: &[(String, String)],
) -> Vec<(DepRef, u32)> {
    let mut out = Vec::new();
    for (idx, (key, offset)) in crate::model::parse_catalog_keys(yaml_text)
        .into_iter()
        .enumerate()
    {
        let bytes = yaml_text.as_bytes();
        let prefix = if bytes[offset..].starts_with(b"$libs.") {
            "$libs."
        } else {
            "$catalog."
        };
        let line = bytes[..offset.min(bytes.len())]
            .iter()
            .filter(|b| **b == b'\n')
            .count() as u32;
        // 折叠匹配：catalog 声明键与引用键段相等（ktor-server-core ↔ ktor.server.core）。
        let detail = gav
            .iter()
            .find(|(k, _)| crate::completion::catalog_name_matches(k, &key))
            .map(|(_, g)| g.clone())
            .unwrap_or_else(|| "catalog entry".to_string());
        out.push((
            DepRef {
                key: format!("{DEPS_PREFIX}{module_rel}:{idx}"),
                label: format!("{prefix}{key}"),
                detail,
            },
            line,
        ));
    }
    out
}

/// Product 类型标签（不含平台）：`jvm/app` / `jvm/lib` / `kmp/lib` / 原始类型
/// / `no product`。
pub fn product_kind_label(product: &Option<ProductKind>) -> String {
    match product {
        None => "no product".to_string(),
        Some(ProductKind::JvmApp) => "jvm/app".to_string(),
        Some(ProductKind::JvmLib) => "jvm/lib".to_string(),
        Some(ProductKind::Kmp) => "kmp/lib".to_string(),
        Some(ProductKind::Other(ty)) => ty.clone(),
    }
}

/// Product 一句话摘要：类型 + 平台列表（有则附）。
pub fn product_label(product: &Option<ProductKind>, platforms: &Option<Vec<String>>) -> String {
    let kind = product_kind_label(product);
    match platforms {
        Some(list) if !list.is_empty() => format!("{kind} · {}", list.join(", ")),
        _ => kind,
    }
}

/// 产品类型对应的配色 tone（viewui 的 `.tone-*` 类名）。
fn product_tone(product: &Option<ProductKind>) -> &'static str {
    match product {
        None => "grey",
        Some(ProductKind::JvmApp) => "blue",
        Some(ProductKind::JvmLib) => "cyan",
        Some(ProductKind::Kmp) => "purple",
        Some(ProductKind::Other(ty)) => {
            let ty = ty.to_ascii_lowercase();
            if ty.contains("android") {
                "green"
            } else if ty.contains("ios") {
                // iOS/macOS 用 indigo：粉色在深色主题下偏红，容易被误读成错误色。
                "indigo"
            } else if ty.contains("wasm") || ty.contains("js") || ty.contains("web") {
                "amber"
            } else if ty.contains("lib") {
                "cyan"
            } else {
                "grey"
            }
        }
    }
}

/// 产品图标：按技术/平台语义选择单色线稿品牌图标（KMP 保持 kotlin 图标，
/// 平台信息由 chips 表达），其余回退 library / module。
fn product_icon(product: &Option<ProductKind>) -> &'static str {
    match product {
        Some(ProductKind::JvmApp | ProductKind::JvmLib) => "java",
        Some(ProductKind::Kmp) => "kotlin",
        Some(ProductKind::Other(ty)) => {
            let ty = ty.to_ascii_lowercase();
            if ty.contains("android") {
                "android"
            } else if ty.contains("ios") {
                "apple"
            } else if ty.contains("wasm") || ty.contains("js") || ty.contains("web") {
                "web"
            } else if ty.contains("lib") {
                "library"
            } else {
                "module"
            }
        }
        None => "module",
    }
}

/// 平台 chip 配色。
fn platform_tone(platform: &str) -> &'static str {
    let p = platform.to_ascii_lowercase();
    if p.contains("android") {
        "green"
    } else if p.contains("ios") || p.contains("mac") {
        // iOS/macOS 用 indigo：粉色在深色主题下偏红，容易被误读成错误色。
        "indigo"
    } else if p.contains("jvm") || p.contains("java") {
        "blue"
    } else if p.contains("wasm") || p.contains("js") || p.contains("web") {
        "amber"
    } else if p.contains("linux")
        || p.contains("windows")
        || p.contains("mingw")
        || p.contains("native")
    {
        "teal"
    } else {
        "grey"
    }
}

/// 模块相对路径（根模块用 `.`）。
fn module_rel(m: &ToolchainModule) -> &str {
    if m.path.is_empty() {
        "."
    } else {
        m.path.as_str()
    }
}

/// 模块卡片的 `data-key` / storage key。
fn module_key(m: &ToolchainModule) -> String {
    format!("{MODULE_PREFIX}{}", module_rel(m))
}

/// 模块 `module.yaml` 相对工程根的展示路径。
fn module_yaml_rel(m: &ToolchainModule) -> String {
    let rel = module_rel(m);
    if rel == "." {
        "module.yaml".to_string()
    } else {
        format!("{rel}/module.yaml")
    }
}

/// 从树节点 key 反推该模块 module.yaml 的绝对路径（`Activate` 打开用）。
/// `.` 表示项目根自身的单模块工程；无前缀的 key（根/分组节点）返回 None。
pub fn module_yaml_of(key: &str, root: &str) -> Option<String> {
    let rel = key.strip_prefix(MODULE_PREFIX)?;
    let root = root.trim_end_matches(['/', '\\']);
    let path = match rel {
        "." => "module.yaml".to_string(),
        _ => format!("{rel}/module.yaml"),
    };
    Some(format!("{root}/{path}"))
}

/// 规范化消息里的模块路径/节点 key：接受原始相对路径、`.`、`module:<rel>`
/// 或空串（根模块）；绝对路径、盘符与 `..` 段一律拒绝。
fn normalize_module_rel(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let raw = raw.strip_prefix(MODULE_PREFIX).unwrap_or(raw);
    if raw.is_empty() || raw == "." {
        return Some(".".to_string());
    }
    let rel = raw.trim_start_matches("./");
    if rel.is_empty() {
        return Some(".".to_string());
    }
    if rel.starts_with('/')
        || rel.starts_with('\\')
        || rel.contains(':')
        || rel
            .split(['/', '\\'])
            .any(|seg| seg.is_empty() || seg == "." || seg == "..")
    {
        return None;
    }
    Some(rel.to_string())
}

/// 取消息里的第一个字符串字段。
fn message_str<'a>(msg: &'a serde_json::Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|k| msg.get(*k).and_then(|v| v.as_str()))
}

// ---- 数据准备 ----

/// 读取所有模块的 `module.yaml` 解析 catalog 引用（供隐藏面板本地展开即用）；
/// 只有存在引用时才读两个 catalog 文件，每个模块一次读 + catalog 至多两次读。
fn resolve_module_deps(
    p: &ToolchainProject,
    root: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> HashMap<String, Vec<DepRef>> {
    let mut texts: Vec<(String, String)> = Vec::new();
    for m in &p.modules {
        let rel = module_rel(m);
        let path = if rel == "." {
            format!("{root}/module.yaml")
        } else {
            format!("{root}/{rel}/module.yaml")
        };
        if let Some(text) = read(&path) {
            texts.push((rel.to_string(), text));
        }
    }
    if !texts
        .iter()
        .any(|(_, text)| !model::parse_catalog_keys(text).is_empty())
    {
        return HashMap::new();
    }
    let mut gav: Vec<(String, String)> = Vec::new();
    for (name, is_toml) in [
        (crate::quickfix::CATALOG_TOML_NAME, true),
        (crate::quickfix::CATALOG_YAML_NAME, false),
    ] {
        let Some(text) = read(&format!("{root}/{name}")) else {
            continue;
        };
        let extract = if is_toml {
            crate::quickfix::catalog_gav_toml(&text)
        } else {
            crate::quickfix::catalog_gav_yaml(&text)
        };
        for (k, g) in extract {
            if !gav.iter().any(|(ek, _)| ek == &k) {
                gav.push((k, g));
            }
        }
    }
    let mut deps = HashMap::new();
    for (rel, text) in texts {
        let refs = dep_refs(&text, &rel, &gav);
        if !refs.is_empty() {
            deps.insert(rel, refs);
        }
    }
    deps
}

/// 视图渲染（宿主拉取式）：读 project 模型 + storage 展开态，输出 HTML 页面。
/// 没有打开工程时返回带快捷动作按钮的空态页（不再是纯文本 `View::message`）。
pub fn render_view(ctx: &Invocation) -> View {
    note_last_root(
        &ctx.project()
            .and_then(|p| p.root().ok())
            .unwrap_or_default(),
    );
    let Some(project) = ctx.project() else {
        return View::new(Body::Html(no_project_page(&host::locale())));
    };
    let root = project.root().ok().unwrap_or_default();
    note_last_root(&root);
    let read = |path: &str| project.read_file(&path.replace('\\', "/")).ok();
    let model = model::read_project(&root, &read);
    let expanded = expanded_keys_for(&root);
    let deps = resolve_module_deps(&model, &root, &read);
    View::new(Body::Html(build_page(
        &model,
        &expanded,
        &deps,
        &host::locale(),
    )))
}

/// 非 Toolchain 工程空态页：`View::message` 升级为带快捷动作按钮的空态
/// （New Project / Init From Template / Open Dashboard）。按钮经
/// `ViewEvent::Message` 回 `handle_message` 的 `empty-action` 分支兜底：
/// 此时宿主侧还没有打开的工程，插件无法直接代为创建/初始化，只能指引用户
/// 执行对应入口（措辞双语，见 handle_message）。
fn no_project_page(locale: &str) -> String {
    let title = viewui::text(
        locale,
        "No Kotlin Toolchain project is open",
        "当前没有打开的 Kotlin Toolchain 工程",
    );
    let detail = viewui::text(
        locale,
        "Open a project that uses project.yaml / module.yaml, or start from the actions below.",
        "请打开使用 project.yaml / module.yaml 的工程，或从下面的快捷动作开始。",
    );
    let btn = |action: &str, ic: &str, label: &str| {
        format!(
            "<button type=\"button\" class=\"btn\" data-action=\"{action}\">{} <span>{}</span></button>",
            icon(ic),
            html_escape(label)
        )
    };
    let actions = format!(
        "{}{}{}",
        btn(
            "new-project",
            "module",
            viewui::text(locale, "New Project", "新建工程")
        ),
        btn(
            "init-template",
            "tasks",
            viewui::text(locale, "Init From Template", "从模板初始化")
        ),
        btn(
            "open-dashboard",
            "open",
            viewui::text(locale, "Open Dashboard", "打开仪表盘")
        ),
    );
    let card = viewui::state_card("tone-warn", "empty", title, detail, &actions);
    format!(
        "<style>{}{}</style>{}
<div class=\"app\">
<main class=\"scroll\">{}</main>
</div>
<script>{}</script>",
        viewui::BASE_CSS,
        MODULES_CSS,
        viewui::sprite(),
        card,
        MODULES_JS
    )
}

// ---- 页面构造 ----

const MODULES_CSS: &str = r##"
.scroll.modules{padding:8px 10px 14px}
.group{margin:0 0 12px}
.group:last-child{margin-bottom:0}
.group-head{display:flex;align-items:center;gap:5px;margin:0;padding:0 2px 4px;border-bottom:1px solid var(--v-border);color:var(--v-muted)}
.group-head h2{margin:0;font-size:11px;font-weight:600;letter-spacing:.05em;text-transform:uppercase}
.group-ic{display:inline-flex;color:var(--v-muted)}
.group-ic .ic{width:12px;height:12px}
.group-list{display:flex;flex-direction:column;border:1px solid var(--v-border);border-radius:6px;background:var(--v-bg)}
.mod-card{position:relative}
.mod-card + .mod-card{border-top:1px solid var(--v-border)}
.mod-card:first-child .mod-row{border-radius:5px 5px 0 0}
.mod-row{display:flex;align-items:center;gap:2px;padding:4px 5px 4px 3px;min-height:38px}
.mod-row:hover{background:var(--v-hover)}
.twisty{margin-top:0}
.mod-open{flex:1;min-width:0;display:flex;align-items:center;gap:8px;padding:2px 3px;border:0;background:transparent;color:inherit;font:inherit;text-align:left;cursor:pointer;border-radius:4px}
.mod-open:hover .mod-name{color:var(--v-link);text-decoration:underline;text-underline-offset:2px}
.tile{width:22px;height:22px;display:inline-flex;align-items:center;justify-content:center;flex:none;color:var(--v-muted);background:transparent}
.tile .ic{width:15px;height:15px}
.mod-open:hover .tile{color:var(--v-strong)}
.mod-body{display:flex;flex-direction:column;gap:1px;min-width:0;flex:1}
.mod-title{display:flex;align-items:center;gap:4px;flex-wrap:wrap;min-width:0}
.mod-name{font-weight:600;font-size:12.5px;color:var(--v-strong);overflow-wrap:anywhere}
.chips{display:inline-flex;align-items:center;gap:3px;flex-wrap:wrap}
.mod-path{color:var(--v-muted);font-size:10.5px;overflow-wrap:anywhere}
.mod-actions{display:flex;align-items:center;gap:1px;flex:none;margin-left:2px}
.mod-actions .icon-btn{width:24px;height:24px}
.icon-btn[data-action="show-deps"]:hover{color:var(--v-accent)}
.deps-panel{margin:0 8px 6px 27px;padding:2px 3px;border-radius:4px;border:1px solid var(--v-border);background:var(--v-bg)}
.dep-item{display:flex;align-items:center;gap:6px;min-height:24px;padding:1px 4px;border-radius:3px;min-width:0;flex-wrap:wrap}
.dep-item:hover{background:var(--v-hover)}
.dep-ic{display:inline-flex;align-self:center;color:var(--v-muted)}
.dep-ic .ic{width:12px;height:12px}
.dep-label{font-size:11px;font-weight:550;color:var(--v-fg);overflow-wrap:anywhere}
.dep-gav{font-size:10.5px;color:var(--v-muted);overflow-wrap:anywhere}
.dep-empty{color:var(--v-muted);font-size:11px;padding:3px 4px}
.dep-empty code{font-family:var(--v-mono);font-size:10.5px}
.notice{display:flex;gap:7px;align-items:flex-start;border:1px solid var(--v-border);border-left:2px solid var(--v-warning);background:var(--v-bg);color:var(--v-fg);border-radius:6px;padding:8px 10px;margin-bottom:8px;font-size:11.5px}
.notice-ic{color:var(--v-warning);display:inline-flex;margin-top:1px}
.notice-ic .ic{width:13px;height:13px}
.notice-title{font-weight:600;color:var(--v-strong);margin-bottom:2px}
.notice ul{margin:3px 0 0;padding-left:16px;overflow-wrap:anywhere}
@media (max-width:380px){.deps-panel{margin-left:8px}}
"##;

const MODULES_JS: &str = r##"(function(){
const post=(m)=>{try{if(window.openidea&&typeof window.openidea.postMessage==='function')window.openidea.postMessage(JSON.stringify(m));}catch(e){}};
const closeMenus=(except)=>{document.querySelectorAll('.menu').forEach((m)=>{if(m!==except&&!m.hidden){m.hidden=true;const w=m.closest('.menu-wrap');const b=w&&w.querySelector('[data-menu-toggle]');if(b)b.setAttribute('aria-expanded','false');}});};
document.addEventListener('click',(e)=>{
  const t=e.target instanceof Element?e.target:null;
  if(!t)return;
  const menuBtn=t.closest('[data-menu-toggle]');
  if(menuBtn){
    e.preventDefault();e.stopPropagation();
    const wrap=menuBtn.closest('.menu-wrap');
    const menu=wrap&&wrap.querySelector('.menu');
    if(!menu)return;
    const open=menu.hidden;
    closeMenus(menu);
    menu.hidden=!open;
    menuBtn.setAttribute('aria-expanded',open?'true':'false');
    return;
  }
  const el=t.closest('[data-action]');
  if(el){
    const action=el.dataset.action||'';
    if(action==='toggle'){
      e.preventDefault();e.stopPropagation();
      const key=el.dataset.key||'';
      const on=el.getAttribute('aria-expanded')!=='true';
      el.setAttribute('aria-expanded',on?'true':'false');
      el.classList.toggle('expanded',on);
      const card=el.closest('.mod-card');
      const panel=card&&card.querySelector('.deps-panel');
      if(panel)panel.hidden=!on;
      post({type:'toggle',key:key,expanded:on});
      return;
    }
    closeMenus(null);
    if(action==='open-module'){post({type:'open-module',path:el.dataset.path||''});return;}
    if(action==='show-deps'){post({type:'show-deps',path:el.dataset.path||''});return;}
    if(action==='show-view'){post({type:'show-view',view:el.dataset.view||''});return;}
    if(action==='sync'){post({type:'sync'});return;}
    if(action==='open-dashboard'){post({type:'open-dashboard'});return;}
    if(action==='new-project'||action==='init-template'){post({type:'empty-action',action:action});return;}
    if(action==='refresh'){
      el.classList.add('spinning');
      post({type:'refresh'});
      setTimeout(()=>el.classList.remove('spinning'),700);
      return;
    }
  }
  if(!t.closest('.menu-wrap'))closeMenus(null);
});
document.addEventListener('keydown',(e)=>{
  if(e.key==='Escape'){closeMenus(null);return;}
  if(e.key==='Enter'||e.key===' '){
    const t=e.target instanceof Element?e.target:null;
    const el=t&&t.closest('[data-action]');
    if(el&&el.tagName!=='BUTTON'){e.preventDefault();el.click();}
  }
});
const scroller=document.querySelector('.scroll');
if(scroller)scroller.addEventListener('scroll',()=>closeMenus(null),{passive:true});
})();"##;

fn module_card_html(
    m: &ToolchainModule,
    expanded: &HashSet<String>,
    deps: &HashMap<String, Vec<DepRef>>,
    locale: &str,
) -> String {
    let zh = viewui::is_zh(locale);
    let rel = module_rel(m);
    let key = module_key(m);
    let key_attr = html_escape(&key);
    let rel_attr = html_escape(rel);
    let name = html_escape(&m.id);
    let yaml_rel = html_escape(&module_yaml_rel(m));
    let tone = product_tone(&m.product);
    let kind = html_escape(&product_kind_label(&m.product));
    let product_text = html_escape(&product_label(&m.product, &m.platforms));
    let tile_icon = icon(product_icon(&m.product));
    let is_open = expanded.contains(&key);
    let refs = deps.get(rel).map(Vec::as_slice).unwrap_or(&[]);
    let toggle_title = if zh {
        format!("显示依赖（{} 项）", refs.len())
    } else {
        format!("Show dependencies ({})", refs.len())
    };
    let toggle_title = html_escape(&toggle_title);
    let open_title = html_escape(viewui::text(locale, "Open module.yaml", "打开 module.yaml"));
    let actions_title = html_escape(viewui::text(locale, "Module actions", "模块操作"));
    let sync_label = viewui::text(locale, "Sync Project Structure", "同步 Project Structure");
    let show_deps_title = html_escape(viewui::text(locale, "Show Dependency Tree", "显示依赖树"));

    let mut chips = String::new();
    if let Some(platforms) = &m.platforms {
        for platform in platforms {
            let platform_icon = viewui::platform_icon(platform)
                .map(icon)
                .unwrap_or_default();
            let _ = write!(
                chips,
                "<span class=\"chip tone-{}\">{}{}</span>",
                platform_tone(platform),
                platform_icon,
                html_escape(platform)
            );
        }
    }

    let mut deps_html = String::new();
    if refs.is_empty() {
        let hint = viewui::text(
            locale,
            "No <code>$libs.*</code> or <code>$catalog.*</code> dependencies in module.yaml.",
            "module.yaml 中没有 <code>$libs.*</code> 或 <code>$catalog.*</code> 引用。",
        );
        let _ = write!(deps_html, "<div class=\"dep-empty\">{}</div>", hint);
    } else {
        for dep in refs {
            let _ = writeln!(
                deps_html,
                "<div class=\"dep-item\" data-key=\"{}\"><span class=\"dep-ic tone-cyan\">{}</span><span class=\"dep-label mono\">{}</span><span class=\"dep-gav mono\">{}</span></div>",
                html_escape(&dep.key),
                icon("link"),
                html_escape(&dep.label),
                html_escape(&dep.detail)
            );
        }
    }

    let hidden_attr = if is_open { "" } else { " hidden" };
    let expanded_class = if is_open { " expanded" } else { "" };
    let expanded_attr = if is_open { "true" } else { "false" };

    let mut out = String::new();
    let _ = writeln!(
        out,
        "<article class=\"mod-card tone-{tone}\" data-key=\"{key_attr}\" data-product=\"{product_text}\" data-filter-item>"
    );
    let _ = writeln!(
        out,
        "<div class=\"mod-row\"><button type=\"button\" class=\"twisty{expanded_class}\" data-action=\"toggle\" data-key=\"{key_attr}\" aria-expanded=\"{expanded_attr}\" aria-label=\"{toggle_title}\" title=\"{toggle_title}\">{chevron}</button><button type=\"button\" class=\"mod-open\" data-action=\"open-module\" data-path=\"{rel_attr}\" title=\"{open_title} · {yaml_rel}\"><span class=\"tile\">{tile_icon}</span><span class=\"mod-body\"><span class=\"mod-title\"><span class=\"mod-name mono\">{name}</span><span class=\"badge\"><span class=\"tdot\"></span>{kind}</span><span class=\"chips\">{chips}</span></span><span class=\"mod-path mono\">{yaml_rel}</span></span></button>",
        chevron = icon("chevron")
    );
    let _ = writeln!(
        out,
        "<div class=\"mod-actions\"><button type=\"button\" class=\"icon-btn\" data-action=\"show-deps\" data-path=\"{rel_attr}\" title=\"{show_deps_title}\" aria-label=\"{show_deps_title}\">{tree}</button><div class=\"menu-wrap\"><button type=\"button\" class=\"icon-btn\" data-menu-toggle aria-haspopup=\"menu\" aria-expanded=\"false\" title=\"{actions_title}\" aria-label=\"{actions_title}\">{dots}</button><div class=\"menu\" role=\"menu\" hidden><button type=\"button\" class=\"menu-item\" role=\"menuitem\" data-action=\"show-deps\" data-path=\"{rel_attr}\">{tree} {show_deps_title}</button><button type=\"button\" class=\"menu-item\" role=\"menuitem\" data-action=\"sync\">{sync} {sync_label}</button><div class=\"menu-sep\" role=\"separator\"></div><button type=\"button\" class=\"menu-item\" role=\"menuitem\" data-action=\"show-view\" data-view=\"modules\">{module} {modules_view_label}</button><button type=\"button\" class=\"menu-item\" role=\"menuitem\" data-action=\"show-view\" data-view=\"tasks\">{tasks} {tasks_view_label}</button></div></div></div></div>",
        tree = icon("tree"),
        dots = icon("dots"),
        show_deps_title = show_deps_title,
        sync_label = sync_label,
        modules_view_label = viewui::text(locale, "Show Modules (View)", "显示模块视图"),
        tasks_view_label = viewui::text(locale, "Show Tasks (View)", "显示任务视图"),
        sync = icon("sync"),
        module = icon("module"),
        tasks = icon("tasks")
    );
    let _ = writeln!(
        out,
        "<div class=\"deps-panel\" data-deps-for=\"{key_attr}\"{hidden_attr}>{deps_html}</div>"
    );
    let _ = writeln!(out, "</article>");
    out
}

/// 由项目模型、展开态与依赖引用表构造模块页 HTML（纯函数，便于测试）。
pub fn build_page(
    p: &ToolchainProject,
    expanded: &HashSet<String>,
    deps: &HashMap<String, Vec<DepRef>>,
    locale: &str,
) -> String {
    let zh = viewui::is_zh(locale);
    let project_name = std::path::Path::new(&p.root)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.root.clone());
    let module_count = p.modules.len();
    let count_label = if zh {
        format!("{module_count} 个模块")
    } else if module_count == 1 {
        "1 module".to_string()
    } else {
        format!("{module_count} modules")
    };
    let refresh_title = html_escape(viewui::text(locale, "Refresh", "刷新"));
    let sync_title = html_escape(viewui::text(
        locale,
        "Sync Project Structure",
        "同步 Project Structure",
    ));

    let (mut libs, mut apps) = (Vec::new(), Vec::new());
    for m in &p.modules {
        if matches!(m.product, Some(ProductKind::Kmp | ProductKind::JvmLib)) {
            libs.push(m);
        } else {
            apps.push(m);
        }
    }

    let render_group = |title_en: &str,
                        title_zh: &str,
                        tone: &str,
                        group_icon: &str,
                        modules: &[&ToolchainModule]|
     -> String {
        if modules.is_empty() {
            return String::new();
        }
        let mut out = String::new();
        let _ = writeln!(
            out,
            "<section class=\"group\" data-group=\"{}\">",
            html_escape(title_en.to_ascii_lowercase().as_str())
        );
        let _ = writeln!(
            out,
            "<div class=\"group-head\"><span class=\"group-ic tone-{tone}\">{}</span><h2>{}</h2><span class=\"count-pill\">{}</span></div><div class=\"group-list\">",
            icon(group_icon),
            html_escape(viewui::text(locale, title_en, title_zh)),
            modules.len()
        );
        for m in modules {
            out.push_str(&module_card_html(m, expanded, deps, locale));
        }
        out.push_str("</div></section>\n");
        out
    };

    let libs_html = render_group("Libraries", "库模块", "purple", "library", &libs);
    let apps_html = render_group("Applications", "应用程序", "blue", "module", &apps);

    let body = if module_count == 0 {
        let title = viewui::text(
            locale,
            "No Kotlin Toolchain modules found",
            "未找到 Kotlin Toolchain 模块",
        );
        let detail = viewui::text(
            locale,
            "Add modules to project.yaml or a root module.yaml, then refresh.",
            "请在 project.yaml 或根目录 module.yaml 中登记模块，然后刷新。",
        );
        let actions = format!(
            "<button type=\"button\" class=\"btn\" data-action=\"sync\">{} {}</button><button type=\"button\" class=\"btn\" data-action=\"open-dashboard\">{} <span>{}</span></button>",
            icon("sync"),
            sync_title,
            icon("open"),
            viewui::text(locale, "Open Dashboard", "打开仪表盘")
        );
        viewui::state_card("tone-muted", "empty", title, detail, &actions)
    } else {
        format!("{libs_html}{apps_html}")
    };

    let filter_html = viewui::filter_box_html(
        viewui::text(locale, "Filter modules", "过滤模块"),
        viewui::text(locale, "No matching modules", "没有匹配的模块"),
    );
    let scripts = format!("{MODULES_JS}{}", viewui::FILTER_JS);
    let errors_html = if p.errors.is_empty() {
        String::new()
    } else {
        let mut out = String::new();
        let title = viewui::text(locale, "Project issues", "工程问题");
        let _ = writeln!(
            out,
            "<div class=\"notice\"><span class=\"notice-ic\">{}</span><div><div class=\"notice-title\">{}</div><ul>",
            icon("warning"),
            html_escape(title)
        );
        for err in &p.errors {
            let _ = writeln!(out, "<li>{}</li>", html_escape(err));
        }
        out.push_str("</ul></div></div>\n");
        out
    };
    format!(
        "<style>{}{}{}</style>{}\n<div class=\"app\">\n<header class=\"app-header\"><div class=\"brand\"><span class=\"app-icon tone-blue\">{icon}</span><div class=\"title-block\"><div class=\"title-line\"><h1>Kotlin Modules</h1><span class=\"count-pill\">{count_label}</span></div><div class=\"subtitle mono\" title=\"{root}\">{project}</div></div></div><div class=\"header-actions\"><button type=\"button\" class=\"btn primary\" data-action=\"sync\" title=\"{sync_title}\">{sync_icon}<span>{sync_label}</span></button><button type=\"button\" class=\"icon-btn\" data-action=\"refresh\" title=\"{refresh_title}\" aria-label=\"{refresh_title}\">{refresh_icon}</button></div></header>\n<main class=\"scroll modules\">{errors_html}{filter_html}{body}</main>\n</div>\n<script>{script}</script>",
        viewui::BASE_CSS,
        MODULES_CSS,
        viewui::FILTER_CSS,
        viewui::sprite(),
        icon = icon("module"),
        root = html_escape(&p.root),
        project = html_escape(&project_name),
        sync_title = sync_title,
        sync_icon = icon("sync"),
        sync_label = sync_title,
        refresh_title = refresh_title,
        refresh_icon = icon("refresh"),
        script = scripts
    )
}

// ---- 消息处理 ----

fn open_module_from_message(ctx: &Invocation, raw: &str) -> Result<(), Error> {
    let Some(project) = ctx.project() else {
        return Ok(());
    };
    let Some(rel) = normalize_module_rel(raw) else {
        return Ok(());
    };
    let root = project.root().ok().unwrap_or_default();
    let Some(yaml) = module_yaml_of(&format!("{MODULE_PREFIX}{rel}"), &root) else {
        return Ok(());
    };
    let Some(text) = project.read_file(&yaml.replace('\\', "/")).ok() else {
        return Ok(());
    };
    let line = model::parse_module_yaml(&text, "module.yaml")
        .ok()
        .and_then(|m| m.product_span.map(|s| s.line));
    let _ = host::open_location(&yaml, line.unwrap_or(0), 0);
    Ok(())
}

/// 处理页面脚本发来的 JSON 消息（坏 JSON / 未知 type 静默忽略）。
pub fn handle_message(view: &str, text: &str, ctx: &Invocation) -> Result<(), Error> {
    let Ok(msg) = serde_json::from_str::<serde_json::Value>(text) else {
        return Ok(());
    };
    let Some(kind) = msg.get("type").and_then(|v| v.as_str()) else {
        return Ok(());
    };
    match kind {
        "open-module" => {
            if let Some(raw) = message_str(&msg, &["path", "key", "id", "name"]) {
                let _ = open_module_from_message(ctx, raw);
            }
        }
        "show-deps" => {
            if let Some(raw) = message_str(&msg, &["path", "key"])
                && let Some(rel) = normalize_module_rel(raw)
            {
                let key = format!("{MODULE_PREFIX}{rel}");
                if let Err(e) = crate::depview::command(ctx, Some(&key)) {
                    eprintln!("[kc-modules] show-deps action failed: {e}");
                }
            }
        }
        "sync" => {
            if let Err(e) = crate::projectstructure::sync_command(ctx) {
                eprintln!("[kc-modules] sync action failed: {e}");
            }
        }
        "show-view" => {
            let cmd = match msg.get("view").and_then(|v| v.as_str()) {
                Some("modules") => Some(crate::showview::ShowCommand::Modules),
                Some("tasks") => Some(crate::showview::ShowCommand::Tasks),
                _ => None,
            };
            if let Some(cmd) = cmd
                && let Err(e) = crate::showview::command(ctx, cmd)
            {
                eprintln!("[kc-modules] show-view action failed: {e}");
            }
        }
        "open-dashboard" => {
            if let Err(e) = crate::dashboard::command(ctx) {
                eprintln!("[kc-modules] open-dashboard action failed: {e}");
            }
        }
        "empty-action" => {
            let action = msg.get("action").and_then(|v| v.as_str()).unwrap_or("");
            let locale = host::locale();
            let hint = match action {
                "new-project" => viewui::text(
                    &locale,
                    "Create the project with the host New Project wizard (Kotlin Toolchain generator), then open it here.",
                    "请用宿主的 New Project 向导创建工程（选择 Kotlin Toolchain 生成器），然后在这里打开。",
                ),
                "init-template" => viewui::text(
                    &locale,
                    "In the target folder run: kotlin init --from-template <template>",
                    "请在目标目录运行：kotlin init --from-template <模板名>",
                ),
                "open-dashboard" => viewui::text(
                    &locale,
                    "Open a Kotlin Toolchain project first, then run the command palette entry Kotlin Toolchain: Open Dashboard (kt-open-dashboard).",
                    "请先打开一个 Kotlin Toolchain 工程，再在命令面板执行 Kotlin Toolchain: Open Dashboard（kt-open-dashboard）。",
                ),
                _ => "",
            };
            if !hint.is_empty() {
                host::notify(NotificationLevel::Info, "Kotlin Toolchain", hint);
            }
        }
        "toggle" => {
            if let Some(key) = msg
                .get("key")
                .and_then(|v| v.as_str())
                .filter(|k| !k.is_empty())
            {
                let root = ctx
                    .project()
                    .and_then(|p| p.root().ok())
                    .unwrap_or_default();
                note_last_root(&root);
                let expanded = match msg.get("expanded").and_then(|v| v.as_bool()) {
                    Some(value) => value,
                    None => !expanded_keys_for(&root).contains(key),
                };
                set_expanded_for(&root, key, expanded);
            }
        }
        "refresh" => host::refresh_view(view),
        _ => {}
    }
    Ok(())
}

/// plugin.toml 中一条 `[[contributes.views]]` 声明的关键字段（测试用）。
#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ViewDecl {
    pub id: String,
    pub title: String,
    pub location: String,
    pub group: Option<String>,
}

/// 按行解析 plugin.toml 的 `[[contributes.views]]` 声明块（忽略注释行与
/// 其它表，避免把注释里提到的表名当成声明）。测试用。
#[cfg(test)]
pub(crate) fn view_declarations() -> Vec<ViewDecl> {
    let toml = include_str!("../plugin.toml");
    let mut out = Vec::new();
    let mut cur: Option<ViewDecl> = None;
    let field = |line: &str, name: &str| -> Option<String> {
        let rest = line.strip_prefix(name)?;
        if !rest.starts_with(char::is_whitespace) && !rest.starts_with('=') {
            return None;
        }
        let value = rest.trim_start().strip_prefix('=')?.trim();
        value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .map(str::to_string)
    };
    for raw in toml.lines() {
        let line = raw.trim();
        if line.starts_with('#') {
            continue;
        }
        if line == "[[contributes.views]]" {
            if let Some(decl) = cur.take() {
                out.push(decl);
            }
            cur = Some(ViewDecl {
                id: String::new(),
                title: String::new(),
                location: String::new(),
                group: None,
            });
            continue;
        }
        if line.starts_with('[') {
            if let Some(decl) = cur.take() {
                out.push(decl);
            }
            continue;
        }
        let Some(decl) = cur.as_mut() else {
            continue;
        };
        if let Some(v) = field(line, "id") {
            decl.id = v;
        } else if let Some(v) = field(line, "title") {
            decl.title = v;
        } else if let Some(v) = field(line, "location") {
            decl.location = v;
        } else if let Some(v) = field(line, "group") {
            decl.group = Some(v);
        }
    }
    if let Some(decl) = cur.take() {
        out.push(decl);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{parse_module_yaml, read_project};
    use openidea_plugin::views::Views;

    fn module_of(dir: &str, yaml: &str) -> crate::model::ToolchainModule {
        parse_module_yaml(yaml, &format!("{dir}/module.yaml")).expect("parse")
    }

    fn card_of<'a>(html: &'a str, key: &str) -> &'a str {
        let marker = format!("data-key=\"{key}\"");
        let hit = html.find(&marker).unwrap_or_else(|| panic!("no {key}"));
        let start = html[..hit].rfind("<article").unwrap_or(hit);
        let end = html[start..]
            .find("</article>")
            .map(|i| start + i + "</article>".len())
            .unwrap_or(html.len());
        &html[start..end]
    }

    #[test]
    fn app_and_library_modules_are_grouped_with_product_labels() {
        let app = module_of(
            "androidApp",
            "product: {type: kmp/lib, platforms: [android, ios]}\n",
        );
        // 上面是库形态；再造一个真 app 与一个 jvm 库。
        let jvm_app = module_of("app", "product: jvm/app\n");
        let jvm_lib = module_of("core", "product: jvm/lib\n");
        let project = crate::model::ToolchainProject {
            root: "/p/demo".into(),
            modules: vec![app, jvm_app, jvm_lib],
            catalog_keys: vec![],
            errors: vec![],
        };
        let html = build_page(&project, &HashSet::new(), &HashMap::new(), "en");
        assert!(
            html.contains("data-group=\"libraries\""),
            "library group present"
        );
        let lib_start = html.find("data-group=\"libraries\"").unwrap();
        let apps_start = html.find("data-group=\"applications\"").unwrap();
        assert!(
            lib_start < apps_start,
            "libraries render before applications"
        );
        let lib_part = &html[lib_start..apps_start];
        assert!(lib_part.contains("androidApp"), "kmp lib group");
        assert!(lib_part.contains("core"), "jvm lib group");
        assert!(
            !lib_part.contains("data-path=\"app\""),
            "app not in libraries"
        );
        let app_part = &html[apps_start..];
        assert!(
            app_part.contains("data-path=\"app\""),
            "jvm/app in applications"
        );
        // product 标注与平台 chip（单色品牌小图标 + 中性标签）。
        let kmp_card = card_of(&html, "module:androidApp");
        assert!(kmp_card.contains("kmp/lib"), "{kmp_card}");
        assert!(
            kmp_card.contains("tone-purple"),
            "kmp purple tone: {kmp_card}"
        );
        assert!(
            kmp_card.contains(&format!(
                "<span class=\"chip tone-green\">{}android</span>",
                icon("android")
            )),
            "{kmp_card}"
        );
        assert!(
            kmp_card.contains(&format!(
                "<span class=\"chip tone-indigo\">{}ios</span>",
                icon("apple")
            )),
            "{kmp_card}"
        );
        assert!(kmp_card.contains("#i-kotlin"), "{kmp_card}");
        let app_card = card_of(&html, "module:app");
        assert!(app_card.contains("jvm/app") && app_card.contains("tone-blue"));
        assert!(app_card.contains("#i-java"), "{app_card}");
        assert!(app_card.contains("<span class=\"tdot\"></span>"));
        let lib_card = card_of(&html, "module:core");
        assert!(lib_card.contains("jvm/lib") && lib_card.contains("tone-cyan"));
        assert!(lib_card.contains("#i-java"), "{lib_card}");
    }

    #[test]
    fn no_library_group_when_all_modules_are_apps() {
        let app = module_of("app", "product: jvm/app\n");
        let project = crate::model::ToolchainProject {
            root: "/p/only".into(),
            modules: vec![app],
            catalog_keys: vec![],
            errors: vec![],
        };
        let html = build_page(&project, &HashSet::new(), &HashMap::new(), "en");
        assert!(!html.contains("data-group=\"libraries\""));
        assert!(html.contains("data-group=\"applications\""));
        assert!(html.contains("only"), "project name in header");
        assert!(html.contains("1 module"));
    }

    #[test]
    fn root_single_module_uses_dot_key_and_opens_root_module_yaml() {
        let text = "product: jvm/app\n";
        let m = crate::model::ToolchainModule {
            id: "demo".into(),
            path: String::new(),
            product: Some(ProductKind::JvmApp),
            platforms: None,
            product_span: None,
        };
        let _ = parse_module_yaml(text, "module.yaml").expect("parse sanity");
        let project = crate::model::ToolchainProject {
            root: "/p/demo".into(),
            modules: vec![m],
            catalog_keys: vec![],
            errors: vec![],
        };
        let html = build_page(&project, &HashSet::new(), &HashMap::new(), "en");
        assert!(html.contains("data-path=\".\""), "root module path attr");
        assert!(html.contains("module.yaml"));
        assert_eq!(
            module_yaml_of("module:.", "/p/demo").as_deref(),
            Some("/p/demo/module.yaml")
        );
    }

    #[test]
    fn module_yaml_of_resolves_nested_path_and_rejects_non_module_keys() {
        assert_eq!(
            module_yaml_of("module:shared", "/w").as_deref(),
            Some("/w/shared/module.yaml")
        );
        assert_eq!(module_yaml_of(ROOT_KEY, "/w"), None);
        assert_eq!(module_yaml_of("libraries", "/w"), None);
    }

    #[test]
    fn product_label_covers_kinds() {
        let none = None;
        assert_eq!(product_label(&none, &None), "no product");
        let kmp = Some(ProductKind::Kmp);
        let plats = Some(vec!["android".into(), "jvm".into()]);
        assert_eq!(product_label(&kmp, &plats), "kmp/lib · android, jvm");
        assert_eq!(product_label(&kmp, &None), "kmp/lib");
        let other = Some(ProductKind::Other("wasm/lib".into()));
        assert_eq!(product_label(&other, &None), "wasm/lib");
    }

    #[test]
    fn product_and_platform_tones_cover_the_requested_palette() {
        assert_eq!(product_tone(&Some(ProductKind::JvmApp)), "blue");
        assert_eq!(product_tone(&Some(ProductKind::JvmLib)), "cyan");
        assert_eq!(product_tone(&Some(ProductKind::Kmp)), "purple");
        assert_eq!(
            product_tone(&Some(ProductKind::Other("android/app".into()))),
            "green"
        );
        assert_eq!(
            product_tone(&Some(ProductKind::Other("ios/app".into()))),
            "indigo"
        );
        assert_eq!(
            product_tone(&Some(ProductKind::Other("wasm-js/app".into()))),
            "amber"
        );
        assert_eq!(product_tone(&None), "grey");
        assert_eq!(platform_tone("android"), "green");
        assert_eq!(platform_tone("ios"), "indigo");
        assert_eq!(platform_tone("macosX64"), "indigo");
        assert_eq!(platform_tone("jvm"), "blue");
        assert_eq!(platform_tone("wasm"), "amber");
        assert_eq!(platform_tone("linuxX64"), "teal");
        assert_eq!(platform_tone("unknown"), "grey");
    }

    #[test]
    fn plugin_toml_declares_one_grouped_tool_window_with_two_tabs() {
        let views = view_declarations();
        assert_eq!(
            views.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(),
            vec![VIEW_ID, crate::depview::VIEW_ID, crate::showview::VIEW_ID],
            "declared views must match moduletree + depview + showview VIEW_IDs"
        );
        assert_eq!(views[0].title, "Kotlin Modules");
        assert_eq!(views[1].title, "Kotlin Dependencies");
        assert_eq!(views[2].title, "Kotlin Show");
        for v in &views {
            assert_eq!(v.location, "right", "{}", v.id);
        }
        let group = views[0]
            .group
            .as_deref()
            .expect("Kotlin Modules view must declare a group");
        assert!(!group.is_empty());
        assert_eq!(
            views[1].group.as_deref(),
            Some(group),
            "both views must share one group so the host shows one tool window"
        );
    }

    #[test]
    fn read_project_feeds_tree_end_to_end() {
        // 端到端：mock read 供 project.yaml + 两个 module.yaml → 页面完整形态。
        let root = "/p/e2e";
        let files: Vec<(&str, String)> = vec![
            ("project.yaml", "modules: [//app, //shared]\n".into()),
            ("app/module.yaml", "product: jvm/app\n".into()),
            ("shared/module.yaml", "product: kmp/lib\n".into()),
        ];
        let read = |p: &str| {
            files
                .iter()
                .find(|(f, _)| p.ends_with(*f))
                .map(|(_, t)| t.clone())
        };
        let project = read_project(root, &read);
        let html = build_page(&project, &HashSet::new(), &HashMap::new(), "en");
        let lib_start = html.find("data-group=\"libraries\"").unwrap();
        let apps_start = html.find("data-group=\"applications\"").unwrap();
        let lib_part = &html[lib_start..apps_start];
        assert!(
            lib_part.contains("data-key=\"module:shared\""),
            "{lib_part}"
        );
        assert!(lib_part.contains("shared"));
        let app_card = card_of(&html, "module:app");
        assert!(app_card.contains("app/module.yaml"));
        assert_eq!(
            module_yaml_of("module:app", root).as_deref(),
            Some("/p/e2e/app/module.yaml")
        );
    }

    // ---- 阶段二 ----

    use std::collections::HashMap as TestHashMap;
    use std::collections::HashSet as TestHashSet;

    #[test]
    fn collapsed_module_hides_dep_panel_and_expanded_shows_it() {
        let app = module_of("app", "product: jvm/app\ndependencies:\n  - $libs.ktor\n");
        let project = crate::model::ToolchainProject {
            root: "/p/demo".into(),
            modules: vec![app],
            catalog_keys: vec![],
            errors: vec![],
        };
        let gav = vec![("ktor".to_string(), "io.ktor:ktor-core:3.2.0".to_string())];
        let mut deps = TestHashMap::new();
        deps.insert(
            "app".to_string(),
            dep_refs("dependencies:\n  - $libs.ktor\n", "app", &gav),
        );

        // 收起：面板 hidden 属性存在，但子项已预渲染供本地展开。
        let collapsed = TestHashSet::new();
        let html = build_page(&project, &collapsed, &deps, "en");
        let card = card_of(&html, "module:app");
        assert!(
            card.contains("class=\"deps-panel\" data-deps-for=\"module:app\" hidden"),
            "{card}"
        );
        assert!(
            card.contains("data-action=\"toggle\" data-key=\"module:app\" aria-expanded=\"false\"")
        );
        assert!(card.contains("$libs.ktor"), "dep item pre-rendered: {card}");
        assert!(card.contains("io.ktor:ktor-core:3.2.0"), "{card}");
        assert!(card.contains("data-key=\"dep:app:0\""), "{card}");

        // 展开：去掉 hidden，twisty aria-expanded=true。
        let mut expanded = TestHashSet::new();
        expanded.insert("module:app".to_string());
        let html = build_page(&project, &expanded, &deps, "en");
        let card = card_of(&html, "module:app");
        assert!(
            card.contains("class=\"deps-panel\" data-deps-for=\"module:app\">"),
            "{card}"
        );
        assert!(card.contains("twisty expanded"));
        assert!(card.contains("aria-expanded=\"true\""));
    }

    #[test]
    fn dep_refs_fold_gradle_alias_segments_for_gav_lookup() {
        // catalog 声明键 kebab（ktor-server-core）↔ 引用点分（$libs.ktor.server.core）。
        let gav = vec![(
            "ktor-server-core".to_string(),
            "io.ktor:ktor-server-core:3.2.0".to_string(),
        )];
        let refs = dep_refs("dependencies:\n  - $libs.ktor.server.core\n", "app", &gav);
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].label, "$libs.ktor.server.core");
        assert_eq!(refs[0].detail, "io.ktor:ktor-server-core:3.2.0");
        // 查不到的键只标来源，不猜坐标。
        let miss = dep_refs("dependencies:\n  - $libs.unknown.lib\n", "app", &gav);
        assert_eq!(miss[0].detail, "catalog entry");
        // $catalog. 前缀保留原样。
        let cat = dep_refs("dependencies:\n  - $catalog.ktor\n", "app", &gav);
        assert_eq!(cat[0].label, "$catalog.ktor");
    }

    #[test]
    fn expanded_keys_roundtrip_through_storage() {
        // mock storage 在测试运行器内可用（lib.rs storage 测试先例）；直接
        // 驱动 set/读回，坏 JSON 由 expanded_keys_for 兜底为空集。
        let _mock = openidea_plugin::mock::MockHost::install();
        let root = "/p/t";
        let key = expanded_storage_key(root);
        crate::host::storage::set(&key, r#"["module:app","libraries"]"#).unwrap();
        let keys = expanded_keys_for(root);
        assert!(keys.contains("module:app") && keys.contains("libraries"));
        crate::host::storage::set(&key, "not json").unwrap();
        assert!(
            expanded_keys_for(root).is_empty(),
            "bad JSON treated as empty"
        );
        crate::host::storage::set(&key, "[]").unwrap();
        assert!(expanded_keys_for(root).is_empty());
        set_expanded_for(root, "module:app", true);
        assert!(expanded_keys_for(root).contains("module:app"));
        set_expanded_for(root, "module:app", false);
        assert!(!expanded_keys_for(root).contains("module:app"));
        crate::host::storage::delete(&key).unwrap();
    }

    /// 分键修复回归：展开态按 root 隔离；旧全局键对首个访问的 root 做
    /// 一次性种子（读后写新键、删旧键），两个工程此后互不污染。
    #[test]
    fn expanded_keys_are_partitioned_per_root_with_legacy_seeding() {
        let _mock = openidea_plugin::mock::MockHost::install();
        crate::host::storage::delete(&expanded_storage_key("/p/a")).unwrap();
        crate::host::storage::delete(&expanded_storage_key("/p/b")).unwrap();
        crate::host::storage::set(LEGACY_EXPANDED_KEY, r#"["module:app"]"#).unwrap();
        assert!(expanded_keys_for("/p/a").contains("module:app"));
        assert!(
            crate::host::storage::get(LEGACY_EXPANDED_KEY)
                .unwrap()
                .is_none(),
            "legacy key must be removed after seeding"
        );
        assert!(!expanded_keys_for("/p/b").contains("module:app"));
        set_expanded_for("/p/a", "module:shared", true);
        set_expanded_for("/p/b", "module:other", true);
        assert!(expanded_keys_for("/p/a").contains("module:shared"));
        assert!(!expanded_keys_for("/p/a").contains("module:other"));
        assert!(expanded_keys_for("/p/b").contains("module:other"));
        assert!(!expanded_keys_for("/p/b").contains("module:shared"));
        crate::host::storage::delete(&expanded_storage_key("/p/a")).unwrap();
        crate::host::storage::delete(&expanded_storage_key("/p/b")).unwrap();
        crate::host::storage::delete(LEGACY_EXPANDED_KEY).unwrap();
    }

    #[test]
    fn page_has_header_sync_refresh_empty_deps_and_actions() {
        let app = module_of("app", "product: jvm/app\n");
        let empty = crate::model::ToolchainProject {
            root: "/p/empty".into(),
            modules: vec![],
            catalog_keys: vec![],
            errors: vec![],
        };
        let html = build_page(&empty, &HashSet::new(), &HashMap::new(), "en");
        assert!(html.contains("Kotlin Modules"));
        assert!(html.contains("0 modules"));
        assert!(html.contains("No Kotlin Toolchain modules found"));
        assert!(html.contains("data-action=\"refresh\""));
        assert!(html.contains("data-action=\"sync\""));

        let project = crate::model::ToolchainProject {
            root: "/p/demo".into(),
            modules: vec![app],
            catalog_keys: vec![],
            errors: vec![],
        };
        let html = build_page(&project, &HashSet::new(), &HashMap::new(), "en");
        assert!(html.contains("Kotlin Modules"));
        assert!(html.contains("Sync Project Structure"));
        assert!(html.contains("data-action=\"show-deps\""));
        assert!(html.contains("data-action=\"show-view\" data-view=\"modules\""));
        assert!(html.contains("data-action=\"show-view\" data-view=\"tasks\""));
        assert!(html.contains("Show Dependency Tree"));
        assert!(html.contains("Show Modules (View)"));
        assert!(html.contains("Show Tasks (View)"));
        let card = card_of(&html, "module:app");
        assert!(card.contains("No <code>$libs.*</code> or <code>$catalog.*</code> dependencies"));
        assert!(card.contains("data-action=\"open-module\" data-path=\"app\""));
    }

    #[test]
    fn module_and_platform_icons_follow_tech_semantics() {
        assert_eq!(
            product_icon(&Some(ProductKind::Other("android/app".into()))),
            "android"
        );
        assert_eq!(
            product_icon(&Some(ProductKind::Other("ios/app".into()))),
            "apple"
        );
        assert_eq!(product_icon(&Some(ProductKind::Kmp)), "kotlin");
        assert_eq!(product_icon(&Some(ProductKind::JvmApp)), "java");
        assert_eq!(product_icon(&Some(ProductKind::JvmLib)), "java");
        assert_eq!(
            product_icon(&Some(ProductKind::Other("wasm-js/app".into()))),
            "web"
        );
        assert_eq!(
            product_icon(&Some(ProductKind::Other("web/lib".into()))),
            "web"
        );
        assert_eq!(
            product_icon(&Some(ProductKind::Other("native/lib".into()))),
            "library"
        );
        assert_eq!(
            product_icon(&Some(ProductKind::Other("odd/app".into()))),
            "module"
        );
        assert_eq!(product_icon(&None), "module");

        assert_eq!(viewui::platform_icon("android"), Some("android"));
        assert_eq!(viewui::platform_icon("iosArm64"), Some("apple"));
        assert_eq!(viewui::platform_icon("macosX64"), Some("apple"));
        assert_eq!(viewui::platform_icon("jvm"), Some("java"));
        assert_eq!(viewui::platform_icon("java"), Some("java"));
        assert_eq!(viewui::platform_icon("wasmJs"), Some("web"));
        assert_eq!(viewui::platform_icon("js"), Some("web"));
        assert_eq!(viewui::platform_icon("linuxX64"), None);
        assert_eq!(viewui::platform_icon("mingwX64"), None);

        let modules = vec![
            module_of("androidApp", "product: android/app\n"),
            module_of("iosApp", "product: ios/app\n"),
            module_of(
                "shared",
                "product: {type: kmp/lib, platforms: [android, ios, jvm]}\n",
            ),
            module_of("jvmApp", "product: jvm/app\n"),
            module_of("jvmLib", "product: jvm/lib\n"),
            module_of("webApp", "product: wasm-js/app\n"),
            module_of("nativeLib", "product: native/lib\n"),
            module_of("odd", "product: odd/app\n"),
            module_of("bare", "dependencies: []\n"),
        ];
        let project = crate::model::ToolchainProject {
            root: "/p/icons".into(),
            modules,
            catalog_keys: vec![],
            errors: vec![],
        };
        let html = build_page(&project, &HashSet::new(), &HashMap::new(), "en");
        let tile_icon = |key: &str, name: &str, html: &str| {
            let card = card_of(html, key);
            let expected = format!(
                "<span class=\"tile\"><svg class=\"ic\" aria-hidden=\"true\"><use href=\"#i-{name}\"></use></svg></span>"
            );
            assert!(card.contains(&expected), "{key} should use {name}: {card}");
        };
        tile_icon("module:androidApp", "android", &html);
        tile_icon("module:iosApp", "apple", &html);
        let ios_card = card_of(&html, "module:iosApp");
        assert!(ios_card.contains("tone-indigo"));
        assert!(!ios_card.contains("tone-pink"));
        tile_icon("module:shared", "kotlin", &html);
        let shared = card_of(&html, "module:shared");
        for (tone, symbol, text) in [
            ("tone-green", "android", "android"),
            ("tone-indigo", "apple", "ios"),
            ("tone-blue", "java", "jvm"),
        ] {
            let exact = format!("<span class=\"chip {tone}\">{}{text}</span>", icon(symbol));
            assert!(shared.contains(&exact), "{shared}");
        }
        tile_icon("module:jvmApp", "java", &html);
        tile_icon("module:jvmLib", "java", &html);
        tile_icon("module:webApp", "web", &html);
        tile_icon("module:nativeLib", "library", &html);
        tile_icon("module:odd", "module", &html);
        tile_icon("module:bare", "module", &html);
        assert!(!html.contains("tone-pink"));
        for symbol in [
            "i-android",
            "i-apple",
            "i-kotlin",
            "i-java",
            "i-web",
            "i-library",
            "i-module",
        ] {
            assert!(
                html.contains(&format!("<symbol id=\"{symbol}\"")),
                "sprite is missing {symbol}"
            );
        }
    }

    #[test]
    fn flat_style_has_no_pills_gradients_pink_or_oversized_radii() {
        let app = module_of("app", "product: jvm/app\n");
        let project = crate::model::ToolchainProject {
            root: "/p/flat".into(),
            modules: vec![app],
            catalog_keys: vec![],
            errors: vec![],
        };
        let html = build_page(&project, &HashSet::new(), &HashMap::new(), "en");
        assert!(!html.contains("linear-gradient"), "gradients are banned");
        assert!(!html.contains("999px"), "pill radii are banned");
        assert!(
            !html.contains("border-radius:50%"),
            "percent radii are banned"
        );
        assert!(
            !html.contains("tone-pink"),
            "pink is banned in modules view"
        );
        assert!(!html.contains("var(--tone-soft"), "no tinted soft blocks");
        assert!(!html.contains("var(--tone-ink"), "no tinted soft ink");
        assert!(!html.contains("inset"), "no inset highlight shadows");
        assert!(
            !html.contains("box-shadow:") || html.contains("box-shadow:0 1px 2px rgba(0,0,0,.10)")
        );
        for (i, _) in html.match_indices("border-radius:") {
            let rest = &html[i + "border-radius:".len()..];
            let value = rest.split([';', '}', ' ']).next().unwrap_or("");
            let px = value
                .strip_suffix("px")
                .unwrap_or_else(|| panic!("non-px radius {value}"));
            let n: u32 = px.parse().unwrap_or_else(|_| panic!("bad radius {value}"));
            assert!(n <= 6, "radius {value} is too round");
        }
        assert!(
            html.contains("class=\"btn primary\" data-action=\"sync\""),
            "sync is the single primary accent button"
        );
    }

    #[test]
    fn page_localizes_empty_state_and_deps_hint_in_chinese() {
        let app = module_of("app", "product: jvm/app\n");
        let project = crate::model::ToolchainProject {
            root: "/p/demo".into(),
            modules: vec![app],
            catalog_keys: vec![],
            errors: vec![],
        };
        let html = build_page(&project, &HashSet::new(), &HashMap::new(), "zh-CN");
        assert!(html.contains("1 个模块"));
        assert!(!html.contains("库模块"));
        assert!(html.contains("应用程序"));
        assert!(
            html.contains(
                "module.yaml 中没有 <code>$libs.*</code> 或 <code>$catalog.*</code> 引用。"
            )
        );
    }

    #[test]
    fn page_escapes_html_in_module_and_dependency_fields() {
        let evil = crate::model::ToolchainModule {
            id: "<script>alert(\"id\")</script>&".into(),
            path: "evil\" onmouseover=\"x".into(),
            product: Some(ProductKind::Other("<img src=x onerror=1>".into())),
            platforms: Some(vec!["jvm\"<&>".into()]),
            product_span: None,
        };
        let project = crate::model::ToolchainProject {
            root: "/p/<root>&\"".into(),
            modules: vec![evil],
            catalog_keys: vec![],
            errors: vec!["bad <yaml> & \"quote\"".into()],
        };
        let mut deps = TestHashMap::new();
        deps.insert(
            "evil\" onmouseover=\"x".to_string(),
            vec![DepRef {
                key: "dep:evil:0".into(),
                label: "$libs.<script>alert('x')</script>&".into(),
                detail: "\" onload=\"boom\" <b>".into(),
            }],
        );
        let html = build_page(&project, &HashSet::new(), &deps, "en");
        assert!(
            !html.contains("<script>alert"),
            "raw script tag leaked: {html}"
        );
        assert!(!html.contains("<img src=x"), "raw img tag leaked");
        assert!(!html.contains("onmouseover=\"x\""), "unquoted attr leaked");
        assert!(!html.contains("<b>"), "raw dep detail tag leaked");
        assert!(html.contains("&lt;script&gt;alert(&quot;id&quot;)&lt;/script&gt;&amp;"));
        assert!(html.contains("data-path=\"evil&quot; onmouseover=&quot;x\""));
        assert!(html.contains("$libs.&lt;script&gt;alert(&#39;x&#39;)&lt;/script&gt;&amp;"));
        assert!(html.contains("&quot; onload=&quot;boom&quot; &lt;b&gt;"));
        assert!(html.contains("bad &lt;yaml&gt; &amp; &quot;quote&quot;"));
    }

    // ---- host integration (mock) ----

    fn modules_mock(root: &str) -> openidea_plugin::mock::MockHost {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "project.structure",
            "storage",
            "process:kotlin",
            "events",
        ]);
        mock.set_project_root(Some(root));
        mock.add_file(
            &format!("{root}/project.yaml"),
            "modules:\n  - //app\n  - //shared\n",
        );
        mock.add_file(
            &format!("{root}/app/module.yaml"),
            "product: jvm/app\ndependencies:\n  - $libs.ktor\n",
        );
        mock.add_file(&format!("{root}/shared/module.yaml"), "product: kmp/lib\n");
        mock.add_file(
            &format!("{root}/libs.versions.toml"),
            "[libraries]\nktor = { module = \"io.ktor:ktor-core\", version = \"3.2.0\" }\n",
        );
        mock
    }

    #[test]
    fn render_view_renders_html_and_reads_expanded_deps_from_storage() {
        use openidea_plugin::views::Views;
        let _guard = crate::projectstructure::sync_state_test_lock()
            .lock()
            .unwrap();
        let mock = modules_mock("/p/mod");
        crate::host::storage::delete(&expanded_storage_key("/p/mod")).unwrap();
        crate::host::storage::delete(LEGACY_EXPANDED_KEY).unwrap();
        let mut m = crate::Main::default();
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        let html = match view.body {
            openidea_plugin::views::Body::Html(html) => html,
            other => panic!("expected html, got {other:?}"),
        };
        assert!(html.contains("Kotlin Modules"));
        assert!(html.contains("data-key=\"module:app\""));
        assert!(html.contains("data-key=\"module:shared\""));
        let app_card = card_of(&html, "module:app");
        assert!(app_card.contains("$libs.ktor"), "deps pre-rendered");
        assert!(app_card.contains("io.ktor:ktor-core:3.2.0"), "{app_card}");
        assert!(app_card.contains("data-deps-for=\"module:app\" hidden"));
        assert!(html.contains("tone-blue") && html.contains("tone-purple"));

        crate::host::storage::set(&expanded_storage_key("/p/mod"), "[\"module:app\"]").unwrap();
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        let html = match view.body {
            openidea_plugin::views::Body::Html(html) => html,
            other => panic!("expected html, got {other:?}"),
        };
        assert!(card_of(&html, "module:app").contains("data-deps-for=\"module:app\">"));
    }

    #[test]
    fn render_view_empty_project_shows_empty_state() {
        use openidea_plugin::views::Views;
        let _guard = crate::projectstructure::sync_state_test_lock()
            .lock()
            .unwrap();
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "project.structure",
            "storage",
            "events",
        ]);
        mock.set_project_root(Some("/p/none"));
        mock.add_file("/p/none/project.yaml", "modules: []\n");
        let mut m = crate::Main::default();
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        match view.body {
            openidea_plugin::views::Body::Html(html) => {
                assert!(html.contains("No Kotlin Toolchain modules found"));
                assert!(html.contains("0 modules"));
            }
            other => panic!("expected html, got {other:?}"),
        }
    }

    #[test]
    fn message_open_module_opens_yaml_at_product_line() {
        let _guard = crate::projectstructure::sync_state_test_lock()
            .lock()
            .unwrap();
        let mock = modules_mock("/p/open");
        mock.add_file("/p/open/app/module.yaml", "# c\nproduct: jvm/app\n");
        let mut m = crate::Main::default();
        m.handle(
            VIEW_ID,
            openidea_plugin::views::ViewEvent::Message(
                r#"{"type":"open-module","path":"app"}"#.to_string(),
            ),
            &mock.invocation(),
        )
        .unwrap();
        let locs = mock.opened_locations();
        assert_eq!(locs.len(), 1, "{locs:?}");
        assert_eq!(locs[0].0, "/p/open/app/module.yaml");
        assert_eq!(locs[0].1, 1, "product key is on line 2 (0-based 1)");

        // Root module path "." resolves to the root module.yaml.
        mock.add_file("/p/open/module.yaml", "product: jvm/app\n");
        m.handle(
            VIEW_ID,
            openidea_plugin::views::ViewEvent::Message(
                r#"{"type":"open-module","path":"."}"#.to_string(),
            ),
            &mock.invocation(),
        )
        .unwrap();
        let locs = mock.opened_locations();
        assert_eq!(locs.last().unwrap().0, "/p/open/module.yaml");

        // Path traversal / unknown files are ignored.
        let before = mock.opened_locations().len();
        m.handle(
            VIEW_ID,
            openidea_plugin::views::ViewEvent::Message(
                r#"{"type":"open-module","path":"../secret"}"#.to_string(),
            ),
            &mock.invocation(),
        )
        .unwrap();
        assert_eq!(mock.opened_locations().len(), before);
    }

    #[test]
    fn message_show_deps_runs_dependency_command_for_module() {
        let _guard = crate::projectstructure::sync_state_test_lock()
            .lock()
            .unwrap();
        let mock = modules_mock("/p/deps");
        let mut m = crate::Main::default();
        m.handle(
            VIEW_ID,
            openidea_plugin::views::ViewEvent::Message(
                r#"{"type":"show-deps","path":"app"}"#.to_string(),
            ),
            &mock.invocation(),
        )
        .unwrap();
        assert_eq!(
            crate::depview::load_query("/p/deps"),
            crate::depview::DepQuery::Module { id: "app".into() }
        );
        assert_eq!(
            mock.revealed_views(),
            vec![crate::depview::VIEW_ID.to_string()]
        );
        assert!(
            mock.refreshed_views()
                .contains(&crate::depview::VIEW_ID.to_string())
        );
    }

    #[test]
    fn message_sync_runs_project_structure_sync() {
        let _guard = crate::projectstructure::sync_state_test_lock()
            .lock()
            .unwrap();
        let mock = modules_mock("/p/sync");
        let mut m = crate::Main::default();
        m.handle(
            VIEW_ID,
            openidea_plugin::views::ViewEvent::Message(r#"{"type":"sync"}"#.to_string()),
            &mock.invocation(),
        )
        .unwrap();
        assert!(
            mock.project_structure().is_some(),
            "structure contribution applied"
        );
        let notes = mock.project_notifications();
        assert_eq!(notes.len(), 1);
        assert!(notes[0].1.notification.body.contains("synced"));
        crate::projectstructure::reset_sync_state_for_tests();
    }

    #[test]
    fn message_show_view_opens_modules_and_tasks_views() {
        let _guard = crate::projectstructure::sync_state_test_lock()
            .lock()
            .unwrap();
        let mock = modules_mock("/p/view");
        let mut m = crate::Main::default();
        m.handle(
            VIEW_ID,
            openidea_plugin::views::ViewEvent::Message(
                r#"{"type":"show-view","view":"tasks"}"#.to_string(),
            ),
            &mock.invocation(),
        )
        .unwrap();
        assert_eq!(
            crate::showview::load_tab("/p/view"),
            crate::showview::ShowCommand::Tasks
        );
        assert!(
            mock.refreshed_views()
                .contains(&crate::showview::VIEW_ID.to_string())
        );
        m.handle(
            VIEW_ID,
            openidea_plugin::views::ViewEvent::Message(
                r#"{"type":"show-view","view":"modules"}"#.to_string(),
            ),
            &mock.invocation(),
        )
        .unwrap();
        assert_eq!(
            crate::showview::load_tab("/p/view"),
            crate::showview::ShowCommand::Modules
        );
        // Unknown view is ignored.
        m.handle(
            VIEW_ID,
            openidea_plugin::views::ViewEvent::Message(
                r#"{"type":"show-view","view":"bogus"}"#.to_string(),
            ),
            &mock.invocation(),
        )
        .unwrap();
        assert_eq!(
            crate::showview::load_tab("/p/view"),
            crate::showview::ShowCommand::Modules
        );
    }

    #[test]
    fn message_toggle_updates_storage_without_refresh_and_bad_json_is_ignored() {
        let _guard = crate::projectstructure::sync_state_test_lock()
            .lock()
            .unwrap();
        let mock = modules_mock("/p/toggle");
        crate::host::storage::delete(&expanded_storage_key("/p/toggle")).unwrap();
        let mut m = crate::Main::default();
        m.handle(
            VIEW_ID,
            openidea_plugin::views::ViewEvent::Message(
                r#"{"type":"toggle","key":"module:app","expanded":true}"#.to_string(),
            ),
            &mock.invocation(),
        )
        .unwrap();
        assert!(expanded_keys_for("/p/toggle").contains("module:app"));
        assert!(
            !mock.refreshed_views().contains(&VIEW_ID.to_string()),
            "local toggle must not trigger a full page refresh"
        );
        // Missing expanded flag flips the current state.
        m.handle(
            VIEW_ID,
            openidea_plugin::views::ViewEvent::Message(
                r#"{"type":"toggle","key":"module:app"}"#.to_string(),
            ),
            &mock.invocation(),
        )
        .unwrap();
        assert!(!expanded_keys_for("/p/toggle").contains("module:app"));

        // Bad JSON / unknown type / non-string type are ignored.
        for bad in [
            "not json",
            "{}",
            r#"{"type":"nope"}"#,
            r#"{"type":"toggle","key":123}"#,
        ] {
            m.handle(
                VIEW_ID,
                openidea_plugin::views::ViewEvent::Message(bad.to_string()),
                &mock.invocation(),
            )
            .unwrap();
        }
    }

    #[test]
    fn message_refresh_requests_host_rerender() {
        let _guard = crate::projectstructure::sync_state_test_lock()
            .lock()
            .unwrap();
        let mock = modules_mock("/p/refresh");
        let mut m = crate::Main::default();
        m.handle(
            VIEW_ID,
            openidea_plugin::views::ViewEvent::Message(r#"{"type":"refresh"}"#.to_string()),
            &mock.invocation(),
        )
        .unwrap();
        assert!(mock.refreshed_views().contains(&VIEW_ID.to_string()));
    }

    // ---- 本批 UI 细节：无工程空态页 / 空态动作 / 过滤框 ----

    #[test]
    fn no_project_renders_actionable_empty_page() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["storage"]);
        mock.set_project_root(None);
        let mut m = crate::Main::default();
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        let html = match view.body {
            openidea_plugin::views::Body::Html(html) => html,
            other => panic!("expected html, got {other:?}"),
        };
        assert!(html.contains("No Kotlin Toolchain project is open"));
        assert!(html.contains("data-action=\"new-project\""));
        assert!(html.contains("data-action=\"init-template\""));
        assert!(html.contains("data-action=\"open-dashboard\""));
    }

    #[test]
    fn message_empty_action_notifies_bilingual_hint() {
        use openidea_plugin::views::{ViewEvent, Views};
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["storage"]);
        let mut m = crate::Main::default();
        m.handle(
            VIEW_ID,
            ViewEvent::Message(r#"{"type":"empty-action","action":"new-project"}"#.to_string()),
            &mock.invocation(),
        )
        .unwrap();
        let notes = mock.notifications();
        assert_eq!(notes.len(), 1);
        assert!(notes[0].body.contains("New Project wizard"));
        // 未知动作静默忽略。
        m.handle(
            VIEW_ID,
            ViewEvent::Message(r#"{"type":"empty-action","action":"nope"}"#.to_string()),
            &mock.invocation(),
        )
        .unwrap();
        assert_eq!(mock.notifications().len(), 1);
    }

    #[test]
    fn build_page_has_front_end_filter_and_dashboard_action_on_empty() {
        let empty = crate::model::ToolchainProject {
            root: "/p/empty".into(),
            modules: vec![],
            catalog_keys: vec![],
            errors: vec![],
        };
        let html = build_page(&empty, &HashSet::new(), &HashMap::new(), "en");
        assert!(html.contains("data-filter-input"));
        assert!(html.contains("data-filter-item"));
        assert!(html.contains("data-filter-empty"));
        assert!(html.contains("No matching modules"));
        // 空模块态带 Open Dashboard 快捷动作。
        assert!(html.contains("data-action=\"open-dashboard\""));
    }
}
