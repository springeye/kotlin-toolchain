//! Shared rendering helpers for the HTML tool-window pages (`Body::Html`):
//! escaping, the inline SVG icon sprite, and the theme-aware base stylesheet.
//! The host wraps a view's HTML fragment in a sandboxed frame with the IDE
//! theme tokens (`--openidea-*`) and `data-theme="light|dark"` on `<html>`;
//! the fragments here only carry their own `<style>`, markup and `<script>`.

use std::fmt::Write as _;

/// Escape text for HTML text nodes and double-quoted attribute values.
pub fn html_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// True when the IDE UI language is Chinese (`zh`, `zh-CN`, ...).
pub fn is_zh(locale: &str) -> bool {
    locale.trim().to_ascii_lowercase().starts_with("zh")
}

/// Pick the localized string: `en` for non-Chinese locales, `zh` otherwise.
pub fn text<'a>(locale: &str, en: &'a str, zh: &'a str) -> &'a str {
    if is_zh(locale) { zh } else { en }
}

/// Inline SVG icon referencing the sprite below.
pub fn icon(name: &str) -> String {
    format!(
        "<svg class=\"ic\" aria-hidden=\"true\"><use href=\"#i-{}\"></use></svg>",
        name
    )
}

/// Hidden inline sprite shared by every HTML view page (one definition per
/// page, then tiny `<use>` references per row).
pub fn sprite() -> &'static str {
    r##"<svg width="0" height="0" style="position:absolute;overflow:hidden" aria-hidden="true" focusable="false">
<symbol id="i-module" viewBox="0 0 16 16"><path d="M8 1.6 14 5v6l-6 3.4L2 11V5l6-3.4Z" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linejoin="round"/><path d="M2 5l6 3.4L14 5M8 8.4v6" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linejoin="round"/></symbol>
<symbol id="i-library" viewBox="0 0 16 16"><path d="M3 2.5h7.2a2.3 2.3 0 0 1 2.3 2.3v8.7H4.8A1.8 1.8 0 0 1 3 11.7V2.5Z" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linejoin="round"/><path d="M5.4 5.3h4.6M5.4 7.7h4.6M5.4 10.1h2.8" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round"/></symbol>
<symbol id="i-link" viewBox="0 0 16 16"><path d="M6.6 9.4a2.7 2.7 0 0 0 3.8 0l1.9-1.9a2.7 2.7 0 0 0-3.8-3.8l-1 1M9.4 6.6a2.7 2.7 0 0 0-3.8 0L3.7 8.5a2.7 2.7 0 0 0 3.8 3.8l1-1" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/></symbol>
<symbol id="i-refresh" viewBox="0 0 16 16"><path d="M13 8a5 5 0 1 1-1.5-3.5M13 2.8v2.9h-2.9" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round"/></symbol>
<symbol id="i-sync" viewBox="0 0 16 16"><path d="M12.8 5.6A5.2 5.2 0 0 0 3.6 4M3.2 10.4A5.2 5.2 0 0 0 12.4 12M13 2.6v3.2h-3.2M3 13.4v-3.2h3.2" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></symbol>
<symbol id="i-tree" viewBox="0 0 16 16"><rect x="2" y="1.8" width="5" height="3.2" rx="0.9" fill="none" stroke="currentColor" stroke-width="1.3"/><rect x="9" y="6.4" width="5" height="3.2" rx="0.9" fill="none" stroke="currentColor" stroke-width="1.3"/><rect x="9" y="11" width="5" height="3.2" rx="0.9" fill="none" stroke="currentColor" stroke-width="1.3"/><path d="M4.5 5v6.6c0 1 .8 1.8 1.8 1.8h2.7M4.5 8h4.5" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/></symbol>
<symbol id="i-tasks" viewBox="0 0 16 16"><path d="M3 4.2l1 1 2-2M7.6 4.4h5.2M3 8.2l1 1 2-2M7.6 8.4h5.2M3 12.2l1 1 2-2M7.6 12.4h5.2" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></symbol>
<symbol id="i-chevron" viewBox="0 0 16 16"><path d="M6 3.6 10.4 8 6 12.4" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/></symbol>
<symbol id="i-dots" viewBox="0 0 16 16"><circle cx="3.5" cy="8" r="1.25" fill="currentColor"/><circle cx="8" cy="8" r="1.25" fill="currentColor"/><circle cx="12.5" cy="8" r="1.25" fill="currentColor"/></symbol>
<symbol id="i-open" viewBox="0 0 16 16"><path d="M9.2 2.8h4v4M13 3 7.6 8.4M11.6 9.2v3.2a1 1 0 0 1-1 1H3.6a1 1 0 0 1-1-1V5.4a1 1 0 0 1 1-1h3.2" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></symbol>
<symbol id="i-error" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" stroke-width="1.4"/><path d="M8 4.7v4.1" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/><circle cx="8" cy="11.2" r="0.85" fill="currentColor"/></symbol>
<symbol id="i-warning" viewBox="0 0 16 16"><path d="M8 2.1 14.2 13H1.8L8 2.1Z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/><path d="M8 6.2v3.3" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/><circle cx="8" cy="11.4" r="0.8" fill="currentColor"/></symbol>
<symbol id="i-cancel" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" stroke-width="1.4"/><path d="M5.9 5.9l4.2 4.2M10.1 5.9l-4.2 4.2" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/></symbol>
<symbol id="i-empty" viewBox="0 0 16 16"><path d="M2.2 8.6 4 3.2h8l1.8 5.4v3.5a1 1 0 0 1-1 1H3.2a1 1 0 0 1-1-1V8.6Z" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linejoin="round"/><path d="M2.2 8.8H5l1 1.7h4l1-1.7h2.8" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linejoin="round"/></symbol>
<symbol id="i-info" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" stroke-width="1.4"/><path d="M8 7.2v4" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/><circle cx="8" cy="4.9" r="0.85" fill="currentColor"/></symbol>
<symbol id="i-check" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" stroke-width="1.4"/><path d="M5.2 8.2 7.1 10l3.7-3.9" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"/></symbol>
<symbol id="i-folder" viewBox="0 0 16 16"><path d="M2 4.3a1 1 0 0 1 1-1h3l1.2 1.4H13a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V4.3Z" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linejoin="round"/></symbol>
</svg>"##
}

/// Shared base stylesheet for both HTML tool-window pages. Uses the host's
/// `--openidea-*` tokens with light fallbacks and dark-theme tone overrides.
pub const BASE_CSS: &str = r##"
*{box-sizing:border-box}
[hidden]{display:none !important}
html,body{height:100%;margin:0;padding:0}
body{overflow:hidden;background:var(--v-bg);color:var(--v-fg);font-family:var(--openidea-font-ui,system-ui,-apple-system,"Segoe UI",sans-serif);font-size:var(--openidea-font-size,13px);line-height:1.45;-webkit-font-smoothing:antialiased}
:root{
  --v-bg:var(--openidea-bg,#ffffff);
  --v-elev:var(--openidea-bg-elevated,#f6f8fa);
  --v-hover:var(--openidea-bg-hover,rgba(15,23,42,.06));
  --v-fg:var(--openidea-fg,#1f2328);
  --v-strong:var(--openidea-fg-strong,#111827);
  --v-muted:var(--openidea-fg-muted,#6b7280);
  --v-border:var(--openidea-border,#d0d7de);
  --v-accent:var(--openidea-accent,#2563eb);
  --v-danger:var(--openidea-danger,#cf222e);
  --v-danger-soft:rgba(207,34,46,.12);
  --v-warning:var(--openidea-warning,#9a6700);
  --v-warning-soft:rgba(154,103,0,.14);
  --v-success:var(--openidea-success,#1a7f37);
  --v-success-soft:rgba(26,127,55,.13);
  --v-info:var(--openidea-info,#0969da);
  --v-info-soft:rgba(9,105,218,.12);
  --v-link:var(--openidea-link,#0969da);
  --v-focus:var(--openidea-focus-ring,#0969da);
  --v-mono:var(--openidea-font-mono,ui-monospace,SFMono-Regular,Consolas,"Liberation Mono",monospace);
  --tone-blue:#2563eb;--tone-blue-soft:rgba(37,99,235,.13);--tone-blue-ink:#1d4ed8;
  --tone-cyan:#0891b2;--tone-cyan-soft:rgba(8,145,178,.13);--tone-cyan-ink:#0e7490;
  --tone-purple:#9333ea;--tone-purple-soft:rgba(147,51,234,.13);--tone-purple-ink:#7e22ce;
  --tone-green:#16a34a;--tone-green-soft:rgba(22,163,74,.13);--tone-green-ink:#15803d;
  --tone-pink:#db2777;--tone-pink-soft:rgba(219,39,119,.13);--tone-pink-ink:#be185d;
  --tone-amber:#d97706;--tone-amber-soft:rgba(217,119,6,.15);--tone-amber-ink:#b45309;
  --tone-grey:#64748b;--tone-grey-soft:rgba(100,116,139,.14);--tone-grey-ink:#475569;
  --tone-teal:#0d9488;--tone-teal-soft:rgba(13,148,136,.13);--tone-teal-ink:#0f766e;
  --tone-indigo:#4f46e5;--tone-indigo-soft:rgba(79,70,229,.13);--tone-indigo-ink:#4338ca;
}
html[data-theme="dark"]{
  --v-danger-soft:rgba(248,81,73,.16);
  --v-warning-soft:rgba(210,153,34,.16);
  --v-success-soft:rgba(63,185,80,.16);
  --v-info-soft:rgba(88,166,255,.16);
  --tone-blue:#3b82f6;--tone-blue-soft:rgba(96,165,250,.17);--tone-blue-ink:#93c5fd;
  --tone-cyan:#06b6d4;--tone-cyan-soft:rgba(34,211,238,.16);--tone-cyan-ink:#67e8f9;
  --tone-purple:#a855f7;--tone-purple-soft:rgba(192,132,252,.17);--tone-purple-ink:#d8b4fe;
  --tone-green:#22c55e;--tone-green-soft:rgba(74,222,128,.16);--tone-green-ink:#86efac;
  --tone-pink:#ec4899;--tone-pink-soft:rgba(244,114,182,.17);--tone-pink-ink:#f9a8d4;
  --tone-amber:#f59e0b;--tone-amber-soft:rgba(251,191,36,.17);--tone-amber-ink:#fcd34d;
  --tone-grey:#64748b;--tone-grey-soft:rgba(148,163,184,.18);--tone-grey-ink:#cbd5e1;
  --tone-teal:#14b8a6;--tone-teal-soft:rgba(45,212,191,.16);--tone-teal-ink:#5eead4;
  --tone-indigo:#6366f1;--tone-indigo-soft:rgba(129,140,248,.17);--tone-indigo-ink:#a5b4fc;
}
.tone-blue{--tone-color:var(--tone-blue);--tone-soft:var(--tone-blue-soft);--tone-ink:var(--tone-blue-ink)}
.tone-cyan{--tone-color:var(--tone-cyan);--tone-soft:var(--tone-cyan-soft);--tone-ink:var(--tone-cyan-ink)}
.tone-purple{--tone-color:var(--tone-purple);--tone-soft:var(--tone-purple-soft);--tone-ink:var(--tone-purple-ink)}
.tone-green{--tone-color:var(--tone-green);--tone-soft:var(--tone-green-soft);--tone-ink:var(--tone-green-ink)}
.tone-pink{--tone-color:var(--tone-pink);--tone-soft:var(--tone-pink-soft);--tone-ink:var(--tone-pink-ink)}
.tone-amber{--tone-color:var(--tone-amber);--tone-soft:var(--tone-amber-soft);--tone-ink:var(--tone-amber-ink)}
.tone-grey{--tone-color:var(--tone-grey);--tone-soft:var(--tone-grey-soft);--tone-ink:var(--tone-grey-ink)}
.tone-teal{--tone-color:var(--tone-teal);--tone-soft:var(--tone-teal-soft);--tone-ink:var(--tone-teal-ink)}
.tone-indigo{--tone-color:var(--tone-indigo);--tone-soft:var(--tone-indigo-soft);--tone-ink:var(--tone-indigo-ink)}
.app{display:flex;flex-direction:column;height:100%;min-height:0;background:var(--v-bg)}
.app-header{flex:none;display:flex;align-items:center;gap:8px;flex-wrap:wrap;padding:9px 12px;border-bottom:1px solid var(--v-border);background:var(--v-elev)}
.brand{display:flex;align-items:center;gap:9px;min-width:0;flex:1 1 170px}
.app-icon{width:30px;height:30px;border-radius:8px;display:inline-flex;align-items:center;justify-content:center;flex:none;color:#fff;box-shadow:0 1px 2px rgba(0,0,0,.2),inset 0 1px 0 rgba(255,255,255,.25);background:linear-gradient(140deg,rgba(255,255,255,.26),rgba(255,255,255,0) 62%),var(--tone-color,var(--tone-indigo))}
.app-icon .ic{width:18px;height:18px}
.title-block{min-width:0;flex:1}
.title-line{display:flex;align-items:center;gap:7px;flex-wrap:wrap;min-width:0}
.title-line h1{margin:0;font-size:14px;font-weight:660;letter-spacing:.1px;color:var(--v-strong);line-height:1.25;white-space:nowrap}
.subtitle{color:var(--v-muted);font-size:11.5px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;margin-top:1px}
.header-actions{display:flex;align-items:center;gap:5px;flex-wrap:wrap;margin-left:auto}
.mono{font-family:var(--v-mono)}
.muted{color:var(--v-muted)}
.strong{font-weight:650}
.ic{width:14px;height:14px;flex:none;display:inline-block;vertical-align:middle}
.badge{display:inline-flex;align-items:center;gap:4px;padding:1px 7px;border-radius:999px;font-size:11px;font-weight:620;line-height:1.55;white-space:nowrap;color:var(--tone-ink,var(--tone-grey-ink));background:var(--tone-soft,var(--tone-grey-soft))}
.chip{display:inline-flex;align-items:center;gap:3px;padding:0 5px;border-radius:5px;font-size:10.5px;font-weight:620;line-height:1.6;white-space:nowrap;color:var(--tone-ink,var(--tone-grey-ink));border:1px solid var(--tone-soft,var(--tone-grey-soft));background:transparent}
.count-pill{display:inline-flex;align-items:center;padding:0 7px;border-radius:999px;font-size:10.5px;font-weight:650;line-height:1.65;white-space:nowrap;color:var(--v-muted);background:var(--v-hover);border:1px solid var(--v-border)}
.btn{display:inline-flex;align-items:center;gap:5px;padding:4px 9px;border-radius:6px;border:1px solid var(--v-border);background:var(--v-bg);color:var(--v-fg);font:inherit;font-size:12px;font-weight:560;line-height:1.35;cursor:pointer;white-space:nowrap}
.btn:hover{background:var(--v-hover)}
.btn .ic{width:13px;height:13px}
.icon-btn{display:inline-flex;align-items:center;justify-content:center;width:26px;height:26px;padding:0;border-radius:6px;border:1px solid transparent;background:transparent;color:var(--v-muted);cursor:pointer;flex:none}
.icon-btn:hover{background:var(--v-hover);color:var(--v-strong)}
.icon-btn[aria-expanded="true"]{background:var(--v-hover);color:var(--v-strong)}
button{font-family:inherit}
button:focus-visible,[role="button"]:focus-visible{outline:2px solid var(--v-focus);outline-offset:1px}
.scroll{flex:1;min-height:0;overflow:auto;overscroll-behavior:contain}
.scroll::-webkit-scrollbar{width:10px;height:10px}
.scroll::-webkit-scrollbar-thumb{background:var(--tone-grey-soft);border-radius:999px;border:2px solid transparent;background-clip:padding-box}
.scroll::-webkit-scrollbar-thumb:hover{background:var(--tone-grey);border:2px solid transparent;background-clip:padding-box}
.scroll::-webkit-scrollbar-track{background:transparent}
.twisty{width:20px;height:20px;padding:0;flex:none;display:inline-flex;align-items:center;justify-content:center;border:0;border-radius:5px;background:transparent;color:var(--v-muted);cursor:pointer}
.twisty:hover{background:var(--v-hover);color:var(--v-strong)}
.twisty .ic{width:12px;height:12px;transition:transform .14s ease}
.twisty[aria-expanded="true"] .ic,.twisty.expanded .ic{transform:rotate(90deg)}
.twisty.leaf{visibility:hidden;pointer-events:none}
.menu-wrap{position:relative;display:inline-flex}
.menu{position:absolute;right:0;top:calc(100% + 4px);min-width:196px;padding:4px;border-radius:8px;border:1px solid var(--v-border);background:var(--v-bg);box-shadow:0 8px 24px rgba(0,0,0,.2);z-index:40;display:flex;flex-direction:column;gap:1px}
.menu-item{display:flex;align-items:center;gap:7px;width:100%;padding:5px 8px;border:0;border-radius:5px;background:transparent;color:var(--v-fg);font:inherit;font-size:12px;text-align:left;cursor:pointer;white-space:nowrap}
.menu-item:hover{background:var(--v-hover);color:var(--v-strong)}
.menu-item .ic{color:var(--v-muted)}
.menu-item:hover .ic{color:var(--v-accent)}
.menu-sep{height:1px;background:var(--v-border);margin:3px 2px}
.state{padding:22px 12px;display:flex;justify-content:center}
.state-card{display:flex;flex-direction:column;align-items:center;text-align:center;gap:8px;max-width:460px;width:100%;padding:18px 20px;border:1px solid var(--v-border);border-radius:11px;background:var(--v-elev);box-shadow:0 1px 3px rgba(0,0,0,.05)}
.state-ic{width:38px;height:38px;border-radius:10px;display:inline-flex;align-items:center;justify-content:center;color:var(--v-muted);background:var(--v-hover)}
.state-ic .ic{width:20px;height:20px}
.state-card.tone-error .state-ic{color:var(--v-danger);background:var(--v-danger-soft)}
.state-card.tone-warn .state-ic{color:var(--v-warning);background:var(--v-warning-soft)}
.state-card.tone-ok .state-ic{color:var(--v-success);background:var(--v-success-soft)}
.state-title{font-weight:650;color:var(--v-strong);font-size:13.5px;overflow-wrap:anywhere}
.state-detail{color:var(--v-muted);font-size:12px;overflow-wrap:anywhere;max-width:100%}
.state-actions{display:flex;gap:6px;flex-wrap:wrap;justify-content:center;margin-top:2px}
pre.stderr{margin:4px 0 0;padding:8px 10px;border-radius:6px;border:1px solid var(--v-border);background:var(--v-bg);color:var(--v-fg);font-size:11px;line-height:1.5;text-align:left;white-space:pre-wrap;overflow-wrap:anywhere;max-height:190px;overflow:auto;width:100%;max-width:100%}
.spinning .ic{animation:spin .85s linear infinite}
@keyframes spin{to{transform:rotate(360deg)}}
@media (prefers-reduced-motion:reduce){*{animation:none !important;transition:none !important}}
"##;

/// A centered state card (empty / error / cancelled) with trusted body HTML
/// (caller escapes any dynamic text) and optional action buttons.
pub fn state_card_html(
    tone_class: &str,
    icon_name: &str,
    title: &str,
    body_html: &str,
    actions: &str,
) -> String {
    let mut out = String::new();
    let _ = write!(
        out,
        "<div class=\"state\"><div class=\"state-card {}\"><span class=\"state-ic\">{}</span><div class=\"state-title\">{}</div>",
        tone_class,
        icon(icon_name),
        html_escape(title)
    );
    if !body_html.is_empty() {
        out.push_str(body_html);
    }
    if !actions.is_empty() {
        let _ = write!(out, "<div class=\"state-actions\">{}</div>", actions);
    }
    out.push_str("</div></div>");
    out
}

/// A centered state card with an escaped plain-text detail line.
pub fn state_card(
    tone_class: &str,
    icon_name: &str,
    title: &str,
    detail: &str,
    actions: &str,
) -> String {
    let body = if detail.is_empty() {
        String::new()
    } else {
        format!("<div class=\"state-detail\">{}</div>", html_escape(detail))
    };
    state_card_html(tone_class, icon_name, title, &body, actions)
}
