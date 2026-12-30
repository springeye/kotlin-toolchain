# Sync the built OpenIDEA plugin into a complete installable package folder.
#
# `openidea-plugin build` only produces dist/plugin.wasm; installing needs the
# full package: plugin.toml + the wasm + icons/. This script:
#   1. reads plugin.toml (id, wasm path),
#   2. assembles a complete package at dist/plugin/ (default),
#   3. validates it with `openidea-plugin check`,
#   4. with -Install, mirrors it into <OPENIDEA_PLUGINS_DIR>\<id> (the IDE
#      plugins directory; env var overrides the default app-data location).
#
# Usage:
#   pwsh -File scripts/sync-install.ps1            # assemble + check dist/plugin
#   pwsh -File scripts/sync-install.ps1 -Install   # also sync to the plugins dir
#   pwsh -File scripts/sync-install.ps1 -To <dir>  # also sync to a custom dir
param(
    [switch]$Install,
    [string]$To
)

$ErrorActionPreference = "Stop"
$repo = Split-Path -Parent $PSScriptRoot
Set-Location $repo

# --- read plugin.toml: id and wasm path ---
$manifestPath = Join-Path $repo "plugin.toml"
$manifest = Get-Content $manifestPath -Raw
$id = [regex]::Match($manifest, '(?m)^\s*id\s*=\s*"([^"]+)"').Groups[1].Value
$wasm = [regex]::Match($manifest, '(?m)^\s*wasm\s*=\s*"([^"]+)"').Groups[1].Value
if (-not $id -or -not $wasm) { throw "cannot parse id/wasm from plugin.toml" }

$wasmSrc = Join-Path $repo $wasm
if (-not (Test-Path $wasmSrc)) { throw "missing build output: $wasmSrc (run: openidea-plugin build .)" }
$iconsSrc = Join-Path $repo "icons"

# --- assemble complete package at dist/plugin ---
$pkg = Join-Path $repo "dist\plugin"
New-Item -ItemType Directory -Force -Path (Join-Path $pkg "dist"), (Join-Path $pkg "icons") | Out-Null
Copy-Item $manifestPath (Join-Path $pkg "plugin.toml") -Force
Copy-Item $wasmSrc (Join-Path $pkg $wasm.Replace("/", "\")) -Force
if (Test-Path $iconsSrc) { Copy-Item (Join-Path $iconsSrc "*") (Join-Path $pkg "icons") -Recurse -Force }
# web/ 声明的表单页目录（contributes.runConfigTypes 的 web 页）整树进包。
$webSrc = Join-Path $repo "web"
if (Test-Path $webSrc) {
    New-Item -ItemType Directory -Force -Path (Join-Path $pkg "web") | Out-Null
    Copy-Item (Join-Path $webSrc "*") (Join-Path $pkg "web") -Recurse -Force
}
# plugin.toml 的 icon 字段引用的文件（相对仓库根，如 icon.svg）也进包根。
$iconField = [regex]::Match($manifest, '(?m)^\s*icon\s*=\s*"([^"]+)"').Groups[1].Value
if ($iconField) {
    $iconSrc = Join-Path $repo $iconField
    if (Test-Path $iconSrc) { Copy-Item $iconSrc (Join-Path $pkg ($iconField.Replace("/", "\"))) -Force }
}
# generators/ 目录（contributes.projectGenerators 声明的生成器 TOML）整树进包——
# manifest 引用了相对路径文件，缺了宿主报 "no such file in the plugin"。
$generatorsSrc = Join-Path $repo "generators"
if (Test-Path $generatorsSrc) {
    New-Item -ItemType Directory -Force -Path (Join-Path $pkg "generators") | Out-Null
    Copy-Item (Join-Path $generatorsSrc "*") (Join-Path $pkg "generators") -Recurse -Force
}
# mcp/ 目录（contributes.mcpTools 的 inputSchema JSON Schema 文件）整树进包——
# 宿主安装与 openidea-plugin check 会检查 manifest 引用的 schema 文件是否在包内。
$mcpSrc = Join-Path $repo "mcp"
if (Test-Path $mcpSrc) {
    New-Item -ItemType Directory -Force -Path (Join-Path $pkg "mcp") | Out-Null
    Copy-Item (Join-Path $mcpSrc "*") (Join-Path $pkg "mcp") -Recurse -Force
}
# [contributes.settings] 段声明的 schema 文件（相对仓库根，如 settings.schema.json）也进包根——
# manifest 引用的文件缺了宿主安装与 openidea-plugin check 会报 "no such file in the plugin"。
# schema 键在其他段（mcpTools 的 inputSchema）也出现，因此只在 [contributes.settings] 段内解析。
$settingsSection = [regex]::Match($manifest, '(?ms)^\s*\[contributes\.settings\]\s*$.*?(?=^\s*\[|\z)').Value
$settingsSchema = [regex]::Match($settingsSection, '(?m)^\s*schema\s*=\s*"([^"]+)"').Groups[1].Value
if ($settingsSchema) {
    $schemaSrc = Join-Path $repo $settingsSchema
    if (Test-Path $schemaSrc) { Copy-Item $schemaSrc (Join-Path $pkg ($settingsSchema.Replace("/", "\"))) -Force }
}
# description-file / change-notes-file 等文档声明文件（相对仓库根的 .md）也进包。
$descFile = [regex]::Match($manifest, '(?m)^\s*description-file\s*=\s*"([^"]+)"').Groups[1].Value
if ($descFile) {
    $descSrc = Join-Path $repo $descFile
    if (Test-Path $descSrc) {
        $descDst = Join-Path $pkg $descFile.Replace("/", "\")
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent $descDst) | Out-Null
        Copy-Item $descSrc $descDst -Force
    }
}

# --- validate as the IDE would install it ---
$check = openidea-plugin check $pkg 2>&1
if ($LASTEXITCODE -ne 0) { $check | Out-String | Write-Host; throw "openidea-plugin check failed" }
Write-Host "check ok: $pkg"

# --- mirror the complete package into a target install dir ---
function Sync-Package([string]$target) {
    if (-not $target) { throw "empty target dir" }
    New-Item -ItemType Directory -Force -Path $target | Out-Null
    Copy-Item (Join-Path $pkg "*") $target -Recurse -Force
    Write-Host "synced -> $target"
    Get-ChildItem $target -Recurse -File | ForEach-Object {
        "{0}  {1,8} bytes  {2}" -f $_.LastWriteTime.ToString("yyyy-MM-dd HH:mm:ss"), $_.Length, $_.FullName.Substring($target.Length + 1)
    } | Write-Host
}

if ($Install) {
    $pluginsDir = $env:OPENIDEA_PLUGINS_DIR
    if (-not $pluginsDir) { $pluginsDir = Join-Path $env:APPDATA "ai.l0ng.openidea\plugins" }
    Sync-Package (Join-Path $pluginsDir $id)
}
if ($To) { Sync-Package $To }
