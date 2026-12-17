//! `kt-install-lsp`：半自动安装 JetBrains Kotlin LSP（用户裁定的方案 C）。
//!
//! 为什么委托宿主进程而不是插件自己干：
//! - kotlin-server win.zip 是 368MB 级——`host::fs::write_bytes` 单文件上限
//!   16 MiB 且无 append，wasm 侧无法落盘；
//! - 同步 `host::run_command` 受插件 500ms 调用预算约束，下载必然超时。
//! 因此下载/SHA-256 校验/解压/清理全部由宿主 PowerShell 进程执行，经
//! `host::open_log_tab` 跟随输出（与 kt-check 等一次性命令批同一通道）；
//! 插件侧只生成脚本与提示文本，**零新增 crate 依赖**。
//!
//! 合规：引导下载 JetBrains 官方 Apache-2.0 发行包，插件不内嵌任何二进制
//! （仓库 NOTICE 已披露衍生关系）。PowerShell 为 Windows 系统自带；其他
//! 平台该命令输出手动安装指引（tar.gz / .sit 直链）。
//!
//! 幂等：安装完成由脚本写入标记文件（内容 = intellij-server 绝对路径）；
//! 命令入口检测到对应版本标记时直接回显已装路径与注册配置，不再重复下载。

use openidea_plugin::host;

/// JetBrains Kotlin LSP standalone 发行版本（与 URL/SHA 常量同步维护；升级
/// 时三处一起改并更新 EXPECTED_SHA256）。当前版本经 GitHub releases 实测。
pub const LSP_VERSION: &str = "271.3588.0";

/// Windows-x64 standalone zip 官方直链（download.jetbrains.com，release 页实测 302→CDN）。
pub const ZIP_URL: &str = "https://download.jetbrains.com/language-server/kotlin-server/271.3588.0/kotlin-server-271.3588.0.win.zip";

/// Linux-x64 standalone（手动安装指引用）。
pub const TAR_GZ_URL: &str = "https://download.jetbrains.com/language-server/kotlin-server/271.3588.0/kotlin-server-271.3588.0.tar.gz";

/// macOS-x64 standalone（手动安装指引用；.sit 为 JetBrains 自有格式）。
pub const SIT_URL: &str = "https://download.jetbrains.com/language-server/kotlin-server/271.3588.0/kotlin-server-271.3588.0.sit";

/// 当前 ZIP_URL 的官方 SHA-256（下载直链后实测取得；升级版本时同步更新）。
pub const EXPECTED_SHA256: &str =
    "ef08ed2c0453e34a99214e6f1185de300c83a11971ad232762cad745f37f46ec";

/// 注册到宿主 Settings › Language Servers 的推荐配置（rootMarkers 首两项为
/// Toolchain 工程标记——官方 kotlin.toml 只认 Gradle/Maven 文件，Toolchain
/// YAML 工程需要这两项才能激活 server）。
pub const RECOMMENDED_ROOT_MARKERS: &str = "project.yaml, module.yaml, settings.gradle.kts, settings.gradle, build.gradle.kts, build.gradle, pom.xml";

/// 标记文件名（内容 = intellij-server 绝对路径）。直接放 plugin_dir 根——
/// SDK fs 无 mkdir，子目录由宿主 PowerShell 进程创建，而插件侧 stat/read
/// 需要的标记必须在 wasm 视角已存在的目录（plugin_dir 恒存在）。
fn marker_name() -> String {
    format!(".installed-kotlin-lsp-{LSP_VERSION}")
}

fn marker_path(root: &str) -> String {
    format!("{}/{}", root.trim_end_matches(['/', '\\']), marker_name())
}

/// PowerShell 单引号字面量转义（`'` → `''`）。
fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// 生成安装脚本（全 ASCII——PS5.1 对无 BOM 文件按 ANSI 误读，非 ASCII 会炸；
/// 输出文案一律英文）。路径全部经 [`ps_quote`] 注入。
fn install_script(plugin_dir: &str) -> String {
    // 正斜杠路径：PowerShell 全程接受，且与宿主路径形态一致。
    let root = format!("{}/kotlin-lsp", plugin_dir.trim_end_matches(['/', '\\']));
    let mut s = String::with_capacity(2048);
    s.push_str("$ErrorActionPreference = 'Stop'\n");
    s.push_str("$ProgressPreference = 'SilentlyContinue'\n");
    s.push_str(&format!("$root = {}\n", ps_quote(&root)));
    s.push_str(&format!(
        "$zip  = Join-Path $root ('kotlin-server-' + '{LSP_VERSION}' + '.win.zip')\n"
    ));
    s.push_str(&format!("$dest = Join-Path $root '{LSP_VERSION}'\n"));
    s.push_str("New-Item -ItemType Directory -Force -Path $root | Out-Null\n");
    // 下载：curl.exe（Windows 10+ 系统自带）优先，缺失回落 Invoke-WebRequest。
    s.push_str(&format!("$url = {}\n", ps_quote(ZIP_URL)));
    s.push_str("if (-not (Test-Path $zip)) {\n");
    s.push_str("  Write-Output ('downloading: ' + $url)\n");
    s.push_str("  $dl = $false\n");
    s.push_str("  try { $curl = Get-Command curl.exe -ErrorAction Stop; $dl = $true } catch { $dl = $false }\n");
    s.push_str("  if ($dl) { & $curl.Source -sSL -o $zip $url; if (-not (Test-Path $zip)) { throw 'curl download failed' } }\n");
    s.push_str("  else { Invoke-WebRequest -Uri $url -OutFile $zip; if (-not (Test-Path $zip)) { throw 'download failed' } }\n");
    s.push_str("}\n");
    // SHA-256 校验（宿主进程算哈希，插件侧不引依赖）。
    s.push_str(&format!("$expected = '{}'\n", EXPECTED_SHA256));
    s.push_str("Write-Output 'verifying SHA-256...'\n");
    s.push_str("$hash = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower()\n");
    s.push_str("if ($hash -ne $expected) { throw ('SHA-256 mismatch: ' + $hash + ' (expected ' + $expected + ')') }\n");
    // 解压（368MB 级，Expand-Archive 需要一段时间）。
    s.push_str("Write-Output 'extracting (this can take a few minutes)...'\n");
    s.push_str("New-Item -ItemType Directory -Force -Path $dest | Out-Null\n");
    s.push_str("Expand-Archive -Path $zip -DestinationPath $dest -Force\n");
    // 定位 server 可执行文件（官方 README：bin/intellij-server；兜底 kotlin-lsp*.exe）。
    s.push_str("$server = Get-ChildItem $dest -Recurse -Filter 'intellij-server*.exe' | Select-Object -First 1\n");
    s.push_str("if (-not $server) { $server = Get-ChildItem $dest -Recurse -Filter 'kotlin-lsp*.exe' | Select-Object -First 1 }\n");
    s.push_str("if (-not $server) { throw 'intellij-server executable not found in archive' }\n");
    s.push_str(&format!(
        "Set-Content -Path {} -Value $server.FullName -Encoding Ascii\n",
        ps_quote(&format!(
            "{}/{}",
            plugin_dir.trim_end_matches(['/', '\\']),
            marker_name()
        ))
    ));
    // 完成信息 + 注册配置（日志 tab 内可复制）。
    s.push_str("Write-Output ''\n");
    s.push_str("Write-Output '=== Kotlin LSP installed ==='\n");
    s.push_str("Write-Output $server.FullName\n");
    s.push_str("Write-Output ''\n");
    s.push_str("Write-Output 'Register once in OpenIDEA: Settings > Languages & Frameworks > Language Servers:'\n");
    s.push_str("Write-Output ('  command:     ' + $server.FullName)\n");
    s.push_str("Write-Output ('  languages:   kotlin')\n");
    s.push_str(&format!(
        "Write-Output ('  rootMarkers: {}')\n",
        RECOMMENDED_ROOT_MARKERS
    ));
    s.push_str("Write-Output ''\n");
    s.push_str("Write-Output 'Restart the IDE afterwards. SDK/stdlib class navigation becomes semantic via kotlin-lsp.'\n");
    s
}

/// 生成注册配置段（已装回显与降级指引共用）。
fn registration_text(server_path: &str) -> String {
    format!(
        "command: {}\nlanguages: kotlin\nrootMarkers: {}",
        server_path, RECOMMENDED_ROOT_MARKERS
    )
}

/// 手动安装指引（无 `process:powershell` 授权或非 Windows 平台时输出）。
fn manual_hint() -> String {
    format!(
        "Kotlin LSP install needs the optional 'process:powershell' grant (Windows). \
Manual install instead:\n1. Download: {ZIP_URL}\n2. Verify SHA-256 = {EXPECTED_SHA256}\n\
3. Extract and locate bin/intellij-server.exe\n\
4. OpenIDEA Settings > Languages & Frameworks > Language Servers > add a custom server:\n\
{REG}\n5. Restart the IDE.\nOther platforms: Linux {TAR} | macOS {SIT}",
        REG = registration_text("<path to intellij-server.exe>"),
        TAR = TAR_GZ_URL,
        SIT = SIT_URL,
    )
}

/// `kt-install-lsp` 命令入口。幂等：已有当前版本标记时回显已装路径；
/// 未装时写脚本 + `open_log_tab` 委托宿主 PowerShell 执行；授权缺失时输出
/// 手动指引。返回给命令通道的提示文本。
pub fn install_command() -> Result<Option<String>, Error> {
    let dir = host::fs::plugin_dir()?;
    let marker = marker_path(&dir);
    if let Ok(installed) = host::fs::read_file(&marker) {
        let path = installed.trim();
        return Ok(Some(format!(
            "Kotlin LSP {} already installed.\n{}\n\nRe-run after deleting the plugin data folder to reinstall.",
            LSP_VERSION,
            registration_text(if path.is_empty() { "<path>" } else { path })
        )));
    }
    let script_path = format!(
        "{}/install-kotlin-lsp.ps1",
        dir.trim_end_matches(['/', '\\'])
    );
    host::fs::write_file(&script_path, &install_script(&dir))?;
    let log = openidea_plugin::details::ProcessLog::new(
        "powershell",
        &[
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &script_path,
        ],
    );
    match host::open_log_tab("kt-install-lsp", "Kotlin LSP Installer", &log) {
        Ok(()) => Ok(Some(format!(
            "Download/verify/extract started ({} MB archive) — follow the 'Kotlin LSP Installer' \
output tab; the tab prints the intellij-server path and the registration snippet when done. \
Then register it once in Settings > Languages & Frameworks > Language Servers and restart.",
            ZIP_MB
        ))),
        Err(_) => Ok(Some(manual_hint())),
    }
}

/// 直链体积（Content-Length 实测），仅用于提示文本。
const ZIP_MB: u32 = 369;

use openidea_plugin::Error;

#[cfg(test)]
mod tests {
    use super::*;

    /// 常量一致性：URL 含版本号、SHA 为 64 位 hex。
    #[test]
    fn constants_are_consistent() {
        assert!(
            ZIP_URL.contains(LSP_VERSION),
            "zip url must embed the version"
        );
        assert!(ZIP_URL.ends_with(".win.zip"));
        assert!(TAR_GZ_URL.contains(LSP_VERSION));
        assert!(SIT_URL.contains(LSP_VERSION));
        assert_eq!(EXPECTED_SHA256.len(), 64);
        assert!(EXPECTED_SHA256.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(RECOMMENDED_ROOT_MARKERS.starts_with("project.yaml, module.yaml"));
    }

    /// 脚本关键步骤齐全且路径注入已转义。
    #[test]
    fn script_has_all_steps() {
        let script = install_script("C:/Users/x/AppData/plugin-data/files");
        for needle in [
            "$ErrorActionPreference = 'Stop'",
            ZIP_URL,
            EXPECTED_SHA256,
            "Get-FileHash",
            "Expand-Archive",
            "intellij-server*.exe",
            "kotlin-lsp*.exe",
            RECOMMENDED_ROOT_MARKERS,
            "Settings > Languages & Frameworks > Language Servers",
        ] {
            assert!(script.contains(needle), "script missing: {needle}");
        }
        // 单引号字面量包裹的根路径（PS 转义形态；正斜杠与宿主路径形态一致）。
        assert!(script.contains("$root = 'C:/Users/x/AppData/plugin-data/files/kotlin-lsp'"));
        // 全 ASCII（PS5.1 无 BOM ANSI 误读红线）。
        assert!(
            script.chars().all(|c| (c as u32) < 128),
            "script must stay ASCII"
        );
    }

    /// ps_quote 的 PS 单引号转义。
    #[test]
    fn ps_quote_escapes_single_quotes() {
        assert_eq!(ps_quote("a'b"), "'a''b'");
        assert_eq!(ps_quote("plain"), "'plain'");
    }
}
