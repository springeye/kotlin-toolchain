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

/// Brand/tech icon for a platform chip (`android`, `apple`, `java`, `web`),
/// or `None` for platforms without a dedicated glyph.
pub fn platform_icon(platform: &str) -> Option<&'static str> {
    let p = platform.to_ascii_lowercase();
    if p.contains("android") {
        Some("android")
    } else if p.contains("ios") || p.contains("mac") {
        Some("apple")
    } else if p.contains("jvm") || p.contains("java") {
        Some("java")
    } else if p.contains("wasm") || p.contains("js") || p.contains("web") {
        Some("web")
    } else {
        None
    }
}

/// Inline SVG icon referencing the sprite below.
pub fn icon(name: &str) -> String {
    format!(
        "<svg class=\"ic\" aria-hidden=\"true\"><use href=\"#i-{}\"></use></svg>",
        name
    )
}

/// Hidden inline sprite shared by every HTML view page (one definition per
/// page, then tiny `<use>` references per row). All glyphs are monochrome
/// line icons (`stroke-width` 1.4-1.65, `currentColor`).
pub fn sprite() -> &'static str {
    r##"<svg width="0" height="0" style="position:absolute;overflow:hidden" aria-hidden="true" focusable="false">
<symbol id="i-module" viewBox="0 0 16 16"><path d="M8 1.6 14 5v6l-6 3.4L2 11V5l6-3.4Z" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linejoin="round"/><path d="M2 5l6 3.4L14 5M8 8.4v6" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linejoin="round"/></symbol>
<symbol id="i-library" viewBox="0 0 16 16"><path d="M3 2.5h7.2a2.3 2.3 0 0 1 2.3 2.3v8.7H4.8A1.8 1.8 0 0 1 3 11.7V2.5Z" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linejoin="round"/><path d="M5.4 5.3h4.6M5.4 7.7h4.6M5.4 10.1h2.8" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linecap="round"/></symbol>
<symbol id="i-link" viewBox="0 0 16 16"><path d="M6.6 9.4a2.7 2.7 0 0 0 3.8 0l1.9-1.9a2.7 2.7 0 0 0-3.8-3.8l-1 1M9.4 6.6a2.7 2.7 0 0 0-3.8 0L3.7 8.5a2.7 2.7 0 0 0 3.8 3.8l1-1" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/></symbol>
<symbol id="i-refresh" viewBox="0 0 16 16"><path d="M13 8a5 5 0 1 1-1.5-3.5M13 2.8v2.9h-2.9" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></symbol>
<symbol id="i-sync" viewBox="0 0 16 16"><path d="M12.8 5.6A5.2 5.2 0 0 0 3.6 4M3.2 10.4A5.2 5.2 0 0 0 12.4 12M13 2.6v3.2h-3.2M3 13.4v-3.2h3.2" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></symbol>
<symbol id="i-tree" viewBox="0 0 16 16"><rect x="2" y="1.8" width="5" height="3.2" rx="0.9" fill="none" stroke="currentColor" stroke-width="1.4"/><rect x="9" y="6.4" width="5" height="3.2" rx="0.9" fill="none" stroke="currentColor" stroke-width="1.4"/><rect x="9" y="11" width="5" height="3.2" rx="0.9" fill="none" stroke="currentColor" stroke-width="1.4"/><path d="M4.5 5v6.6c0 1 .8 1.8 1.8 1.8h2.7M4.5 8h4.5" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/></symbol>
<symbol id="i-tasks" viewBox="0 0 16 16"><path d="M3 4.2l1 1 2-2M7.6 4.4h5.2M3 8.2l1 1 2-2M7.6 8.4h5.2M3 12.2l1 1 2-2M7.6 12.4h5.2" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></symbol>
<symbol id="i-chevron" viewBox="0 0 16 16"><path d="M6 3.6 10.4 8 6 12.4" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></symbol>
<symbol id="i-dots" viewBox="0 0 16 16"><circle cx="3.5" cy="8" r="1.2" fill="currentColor"/><circle cx="8" cy="8" r="1.2" fill="currentColor"/><circle cx="12.5" cy="8" r="1.2" fill="currentColor"/></symbol>
<symbol id="i-open" viewBox="0 0 16 16"><path d="M9.2 2.8h4v4M13 3 7.6 8.4M11.6 9.2v3.2a1 1 0 0 1-1 1H3.6a1 1 0 0 1-1-1V5.4a1 1 0 0 1 1-1h3.2" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></symbol>
<symbol id="i-error" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M8 4.7v4.1" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/><circle cx="8" cy="11.2" r="0.85" fill="currentColor"/></symbol>
<symbol id="i-warning" viewBox="0 0 16 16"><path d="M8 2.1 14.2 13H1.8L8 2.1Z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/><path d="M8 6.2v3.3" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/><circle cx="8" cy="11.4" r="0.8" fill="currentColor"/></symbol>
<symbol id="i-cancel" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M5.9 5.9l4.2 4.2M10.1 5.9l-4.2 4.2" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/></symbol>
<symbol id="i-empty" viewBox="0 0 16 16"><path d="M2.2 8.6 4 3.2h8l1.8 5.4v3.5a1 1 0 0 1-1 1H3.2a1 1 0 0 1-1-1V8.6Z" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linejoin="round"/><path d="M2.2 8.8H5l1 1.7h4l1-1.7h2.8" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linejoin="round"/></symbol>
<symbol id="i-info" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M8 7.2v4" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/><circle cx="8" cy="4.9" r="0.85" fill="currentColor"/></symbol>
<symbol id="i-check" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M5.2 8.2 7.1 10l3.7-3.9" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"/></symbol>
<symbol id="i-folder" viewBox="0 0 16 16"><path d="M2 4.3a1 1 0 0 1 1-1h3l1.2 1.4H13a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V4.3Z" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linejoin="round"/></symbol>
<symbol id="i-android" viewBox="0 0 16 16"><path d="M4.4 5.3a3.6 3.6 0 0 1 7.2 0" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/><path d="M5.5 2.8 4.5 1.4M10.5 2.8l1-1.4" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/><circle cx="6.3" cy="4.1" r="0.6" fill="currentColor"/><circle cx="9.7" cy="4.1" r="0.6" fill="currentColor"/><rect x="3.6" y="6.3" width="8.8" height="5" rx="1.3" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M3.6 7.5H2.3M12.4 7.5h1.3M5.4 11.3v2.3M10.6 11.3v2.3" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/></symbol>
<symbol id="i-apple" viewBox="0 0 16 16"><path d="M8.8 4.3C9 3.1 10 2.2 11.3 2.1c0 1.2-.9 2.2-2.2 2.4" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/><path d="M8 5.3C7.4 5.3 6.9 5.8 6.1 5.8C5.4 5.8 4.8 5.3 4 5.3C2.6 5.3 1.5 6.8 1.5 8.8C1.5 11.1 2.9 13.4 4.4 13.9C5.1 14.1 5.7 13.8 6.4 13.4C6.9 13.1 7.4 13 8 13C8.6 13 9.1 13.1 9.6 13.4C10.3 13.8 10.9 14.1 11.6 13.9C12.5 13.6 13.3 12.5 13.8 11.3C13.1 11.1 12.2 10.5 12.2 9.3C12.2 8.2 12.9 7.5 13.8 7.2C13.3 6 12.4 5.3 11.4 5.3C10.6 5.3 10 5.8 9.3 5.8C8.9 5.8 8.5 5.3 8 5.3Z" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linejoin="round"/></symbol>
<symbol id="i-kotlin" viewBox="0 0 16 16"><path d="M4.3 2.3v11.4M4.3 8.1l7.6-5.8M7.5 7.7l5.2 6" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"/></symbol>
<symbol id="i-java" viewBox="0 0 16 16"><path d="M3.3 6.8h7.6v3.3a2.4 2.4 0 0 1-2.4 2.4H5.7a2.4 2.4 0 0 1-2.4-2.4V6.8Z" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linejoin="round"/><path d="M10.9 7.7h1a1.7 1.7 0 0 1 0 3.4h-1M2.5 14.2h9.3" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linecap="round"/><path d="M5.2 5.2c-.6-.7.6-1.2 0-2.2M7.2 5.2c-.6-.7.6-1.2 0-2.2M9.2 5.2c-.6-.7.6-1.2 0-2.2" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round"/></symbol>
<symbol id="i-web" viewBox="0 0 16 16"><circle cx="8" cy="8" r="5.7" fill="none" stroke="currentColor" stroke-width="1.45"/><path d="M2.4 8h11.2M8 2.3c1.7 1.5 2.5 3.5 2.5 5.7S9.7 12.2 8 13.7C6.3 12.2 5.5 10.2 5.5 8S6.3 3.8 8 2.3Z" fill="none" stroke="currentColor" stroke-width="1.35"/></symbol>
</svg>"##
}

/// Shared base stylesheet for both HTML tool-window pages. Restrained
/// developer-tool look: neutral grayscale surfaces, 1px hairlines, 3-6px
/// radii, flat layers, one blue accent for primary/active/focus. Semantic
/// tones only tint tiny dots, 2px bars and status glyphs. Uses the host's
/// `--openidea-*` tokens with light fallbacks and dark-theme tone overrides.
pub const BASE_CSS: &str = r##"
*{box-sizing:border-box}
[hidden]{display:none !important}
html,body{height:100%;margin:0;padding:0}
body{overflow:hidden;background:var(--v-bg);color:var(--v-fg);font-family:var(--openidea-font-ui,system-ui,-apple-system,"Segoe UI",sans-serif);font-size:var(--openidea-font-size,12.5px);line-height:1.4;-webkit-font-smoothing:antialiased}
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
  --tone-blue:#2563eb;--tone-blue-soft:rgba(37,99,235,.11);--tone-blue-ink:#1d4ed8;
  --tone-cyan:#0891b2;--tone-cyan-soft:rgba(8,145,178,.11);--tone-cyan-ink:#0e7490;
  --tone-purple:#9333ea;--tone-purple-soft:rgba(147,51,234,.11);--tone-purple-ink:#7e22ce;
  --tone-green:#16a34a;--tone-green-soft:rgba(22,163,74,.11);--tone-green-ink:#15803d;
  --tone-amber:#d97706;--tone-amber-soft:rgba(217,119,6,.12);--tone-amber-ink:#b45309;
  --tone-grey:#64748b;--tone-grey-soft:rgba(100,116,139,.12);--tone-grey-ink:#475569;
  --tone-teal:#0d9488;--tone-teal-soft:rgba(13,148,136,.11);--tone-teal-ink:#0f766e;
  --tone-indigo:#4f46e5;--tone-indigo-soft:rgba(79,70,229,.11);--tone-indigo-ink:#4338ca;
}
html[data-theme="dark"]{
  --v-danger-soft:rgba(248,81,73,.16);
  --v-warning-soft:rgba(210,153,34,.16);
  --v-success-soft:rgba(63,185,80,.16);
  --v-info-soft:rgba(88,166,255,.16);
  --tone-blue:#3b82f6;--tone-blue-soft:rgba(96,165,250,.16);--tone-blue-ink:#93c5fd;
  --tone-cyan:#06b6d4;--tone-cyan-soft:rgba(34,211,238,.15);--tone-cyan-ink:#67e8f9;
  --tone-purple:#a855f7;--tone-purple-soft:rgba(192,132,252,.16);--tone-purple-ink:#d8b4fe;
  --tone-green:#22c55e;--tone-green-soft:rgba(74,222,128,.15);--tone-green-ink:#86efac;
  --tone-amber:#f59e0b;--tone-amber-soft:rgba(251,191,36,.16);--tone-amber-ink:#fcd34d;
  --tone-grey:#64748b;--tone-grey-soft:rgba(148,163,184,.16);--tone-grey-ink:#cbd5e1;
  --tone-teal:#14b8a6;--tone-teal-soft:rgba(45,212,191,.15);--tone-teal-ink:#5eead4;
  --tone-indigo:#6366f1;--tone-indigo-soft:rgba(129,140,248,.16);--tone-indigo-ink:#a5b4fc;
}
.tone-blue{--tone-color:var(--tone-blue);--tone-soft:var(--tone-blue-soft);--tone-ink:var(--tone-blue-ink)}
.tone-cyan{--tone-color:var(--tone-cyan);--tone-soft:var(--tone-cyan-soft);--tone-ink:var(--tone-cyan-ink)}
.tone-purple{--tone-color:var(--tone-purple);--tone-soft:var(--tone-purple-soft);--tone-ink:var(--tone-purple-ink)}
.tone-green{--tone-color:var(--tone-green);--tone-soft:var(--tone-green-soft);--tone-ink:var(--tone-green-ink)}
.tone-amber{--tone-color:var(--tone-amber);--tone-soft:var(--tone-amber-soft);--tone-ink:var(--tone-amber-ink)}
.tone-grey{--tone-color:var(--tone-grey);--tone-soft:var(--tone-grey-soft);--tone-ink:var(--tone-grey-ink)}
.tone-teal{--tone-color:var(--tone-teal);--tone-soft:var(--tone-teal-soft);--tone-ink:var(--tone-teal-ink)}
.tone-indigo{--tone-color:var(--tone-indigo);--tone-soft:var(--tone-indigo-soft);--tone-ink:var(--tone-indigo-ink)}
.app{display:flex;flex-direction:column;height:100%;min-height:0;background:var(--v-bg)}
.app-header{flex:none;display:flex;align-items:center;gap:8px;flex-wrap:wrap;min-height:38px;padding:5px 10px;border-bottom:1px solid var(--v-border);background:var(--v-elev)}
.brand{display:flex;align-items:center;gap:8px;min-width:0;flex:1 1 170px}
.app-icon{width:24px;height:24px;border-radius:6px;display:inline-flex;align-items:center;justify-content:center;flex:none;color:var(--v-accent);background:var(--v-bg);border:1px solid var(--v-border)}
.app-icon .ic{width:14px;height:14px}
.title-block{min-width:0;flex:1}
.title-line{display:flex;align-items:center;gap:6px;flex-wrap:wrap;min-width:0}
.title-line h1{margin:0;font-size:13.5px;font-weight:650;letter-spacing:.1px;color:var(--v-strong);line-height:1.25;white-space:nowrap}
.subtitle{color:var(--v-muted);font-size:11px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;margin-top:0}
.header-actions{display:flex;align-items:center;gap:4px;flex-wrap:wrap;margin-left:auto}
.mono{font-family:var(--v-mono)}
.muted{color:var(--v-muted)}
.strong{font-weight:650}
.ic{width:14px;height:14px;flex:none;display:inline-block;vertical-align:middle}
.badge{display:inline-flex;align-items:center;gap:4px;padding:0 4px;border-radius:3px;font-size:10px;font-weight:550;line-height:1.65;white-space:nowrap;color:var(--v-muted);background:transparent;border:1px solid var(--v-border)}
.chip{display:inline-flex;align-items:center;gap:3px;padding:0 4px;border-radius:3px;font-size:10px;font-weight:550;line-height:1.65;white-space:nowrap;color:var(--v-muted);border:1px solid var(--v-border);background:transparent}
.chip .ic{width:11px;height:11px;color:var(--v-muted)}
.tdot{display:inline-block;width:6px;height:6px;border-radius:3px;flex:none;background:var(--tone-color,var(--v-muted))}
.count-pill{display:inline-flex;align-items:center;padding:0 5px;border-radius:4px;font-size:10px;font-weight:600;line-height:1.6;white-space:nowrap;color:var(--v-muted);background:var(--v-hover);border:1px solid var(--v-border)}
.btn{display:inline-flex;align-items:center;justify-content:center;gap:4px;height:26px;padding:0 8px;border-radius:5px;border:1px solid var(--v-border);background:var(--v-bg);color:var(--v-fg);font:inherit;font-size:11.5px;font-weight:550;line-height:1;cursor:pointer;white-space:nowrap}
.btn:hover{background:var(--v-hover)}
.btn .ic{width:13px;height:13px}
.btn.primary{border-color:var(--v-accent);background:var(--v-accent);color:#fff}
.btn.primary:hover{background:var(--v-accent);filter:brightness(1.06)}
.icon-btn{display:inline-flex;align-items:center;justify-content:center;width:26px;height:26px;padding:0;border-radius:5px;border:1px solid transparent;background:transparent;color:var(--v-muted);cursor:pointer;flex:none}
.icon-btn:hover{background:var(--v-hover);color:var(--v-strong)}
.icon-btn[aria-expanded="true"]{background:var(--v-hover);color:var(--v-strong)}
button{font-family:inherit}
button:focus-visible,[role="button"]:focus-visible{outline:2px solid var(--v-focus);outline-offset:-1px}
.scroll{flex:1;min-height:0;overflow:auto;overscroll-behavior:contain}
.scroll::-webkit-scrollbar{width:8px;height:8px}
.scroll::-webkit-scrollbar-thumb{background:var(--tone-grey-soft);border-radius:3px;border:1px solid transparent;background-clip:padding-box}
.scroll::-webkit-scrollbar-thumb:hover{background:var(--tone-grey);border-radius:3px;border:1px solid transparent;background-clip:padding-box}
.scroll::-webkit-scrollbar-track{background:transparent}
.twisty{width:18px;height:18px;padding:0;flex:none;display:inline-flex;align-items:center;justify-content:center;border:0;border-radius:4px;background:transparent;color:var(--v-muted);cursor:pointer}
.twisty:hover{background:var(--v-hover);color:var(--v-strong)}
.twisty .ic{width:13px;height:13px;transition:transform .12s ease}
.twisty[aria-expanded="true"] .ic,.twisty.expanded .ic{transform:rotate(90deg)}
.twisty.leaf{visibility:hidden;pointer-events:none}
.menu-wrap{position:relative;display:inline-flex}
.menu{position:absolute;right:0;top:calc(100% + 3px);min-width:188px;padding:3px;border-radius:6px;border:1px solid var(--v-border);background:var(--v-bg);box-shadow:0 1px 2px rgba(0,0,0,.10);z-index:40;display:flex;flex-direction:column;gap:1px}
.menu-item{display:flex;align-items:center;gap:6px;width:100%;padding:4px 7px;border:0;border-radius:3px;background:transparent;color:var(--v-fg);font:inherit;font-size:11.5px;text-align:left;cursor:pointer;white-space:nowrap}
.menu-item:hover{background:var(--v-hover);color:var(--v-strong)}
.menu-item .ic{width:13px;height:13px;color:var(--v-muted)}
.menu-item:hover .ic{color:var(--v-accent)}
.menu-sep{height:1px;background:var(--v-border);margin:3px 2px}
.state{padding:16px 10px;display:flex;justify-content:center}
.state-card{display:flex;flex-direction:column;align-items:flex-start;text-align:left;gap:6px;max-width:520px;width:100%;padding:12px 14px;border:1px solid var(--v-border);border-left:2px solid var(--v-border);border-radius:6px;background:var(--v-bg)}
.state-ic{width:20px;height:20px;border-radius:3px;display:inline-flex;align-items:center;justify-content:center;color:var(--v-muted);background:transparent;flex:none}
.state-ic .ic{width:16px;height:16px}
.state-card.tone-error{border-left-color:var(--v-danger)}
.state-card.tone-warn{border-left-color:var(--v-warning)}
.state-card.tone-ok{border-left-color:var(--v-success)}
.state-card.tone-error .state-ic{color:var(--v-danger)}
.state-card.tone-warn .state-ic{color:var(--v-warning)}
.state-card.tone-ok .state-ic{color:var(--v-success)}
.state-title{font-weight:650;color:var(--v-strong);font-size:12.5px;overflow-wrap:anywhere}
.state-detail{color:var(--v-muted);font-size:11.5px;overflow-wrap:anywhere;max-width:100%}
.state-actions{display:flex;gap:5px;flex-wrap:wrap;justify-content:flex-start;margin-top:1px}
pre.stderr{margin:2px 0 0;padding:6px 8px;border-radius:4px;border:1px solid var(--v-border);background:var(--v-elev);color:var(--v-fg);font-size:10.5px;line-height:1.45;text-align:left;white-space:pre-wrap;overflow-wrap:anywhere;max-height:190px;overflow:auto;width:100%;max-width:100%}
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

/// ---- 过滤搜索框（模块树 / Show 报表共享）----
///
/// 纯前端过滤：输入事件只切换 `[data-filter-item]` 的 `hidden`，全部被
/// 过滤掉时展示 `[data-filter-empty]` 提示；零插件往返、不写 storage。
/// 样式直接用 `--openidea-*` 变量（两个页面都注入了主题变量，不依赖
/// 各自的局部 CSS 体系）。
pub const FILTER_CSS: &str = r##"
.filter-row{display:flex;align-items:center;gap:6px;margin:0 0 8px}
input.vs-filter{flex:1;min-width:0;height:24px;padding:0 7px;border-radius:5px;border:1px solid var(--openidea-border,#d0d7de);background:transparent;color:var(--openidea-fg,#1f2328);font:inherit;font-size:11.5px}
input.vs-filter:focus-visible{outline:2px solid var(--openidea-focus-ring,var(--openidea-accent,#0969da));outline-offset:-1px}
input.vs-filter::placeholder{color:var(--openidea-fg-muted,#6b7280)}
.filter-empty{color:var(--openidea-fg-muted,#6b7280);font-size:11.5px;padding:6px 2px}
[data-filter-item][hidden]{display:none !important}
"##;

/// 过滤输入框 + 「无匹配」提示行的共享标记。`placeholder` / `empty_text`
/// 由调用方按 locale 取词，这里统一转义。
pub fn filter_box_html(placeholder: &str, empty_text: &str) -> String {
    format!(
        "<div class=\"filter-row\"><input type=\"search\" class=\"vs-filter\" data-filter-input placeholder=\"{ph}\" aria-label=\"{ph}\" autocomplete=\"off\"></div><div class=\"filter-empty\" data-filter-empty hidden>{empty}</div>",
        ph = html_escape(placeholder),
        empty = html_escape(empty_text)
    )
}

/// 过滤行为脚本（独立 IIFE，可与各页面自己的脚本叠加）。
pub const FILTER_JS: &str = r##"(function(){
var input=document.querySelector('[data-filter-input]');
if(!input)return;
var empty=document.querySelector('[data-filter-empty]');
var apply=function(){
  var q=input.value.trim().toLowerCase();
  var visible=0;
  var items=document.querySelectorAll('[data-filter-item]');
  for(var i=0;i<items.length;i++){
    var hit=(q==='')||((items[i].textContent||'').toLowerCase().indexOf(q)!==-1);
    items[i].hidden=!hit;
    if(hit)visible++;
  }
  if(empty)empty.hidden=!((q!=='')&&(visible===0));
};
input.addEventListener('input',apply);
})();"##;
