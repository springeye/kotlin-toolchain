# CLI Upgrade Runbook

How to adapt this plugin when JetBrains/kotlin-toolchain ships a new CLI
version. Read this before touching anything; re-verify and update this
document as part of every upgrade.

中文版：[cli-upgrade-runbook.zh-CN.md](cli-upgrade-runbook.zh-CN.md)

## 1. Purpose & scope

- **Trigger**: a new stable (or notable dev) release of the Kotlin Toolchain
  CLI appears on `JetBrains/kotlin-toolchain` (GitHub releases, or the Maven
  metadata that the official plugin's quick-fix consumes). The patrol event
  detector (`scripts/agent-patrol-watch.py`) emits an `upstream_release`
  event for new stable releases: the resulting patrol runs the diff-audit
  and delivers an adaptation report first; implementation happens only
  after maintainer confirmation.
- **Goal**: keep every plugin feature aligned with the new CLI behavior —
  schema surface, built-in catalog aliases, wizard generator artifacts,
  command option tables, diagnostics, run/test parsing, wrapper mechanics —
  with minimal, evidence-driven changes.
- **Maintenance contract**: this runbook is re-read and updated on every
  upgrade. When a step proves wrong or incomplete, fix the runbook in the
  same batch as the fix.

## 2. Alignment principles

These condense the design red lines in `AGENTS.md` (which wins on conflict):

1. **The CLI is the judge.** The plugin never invents or overrides CLI
   semantics. Any behavioral question is settled by running the local CLI
   (`--help`, real generation, real build), never from memory.
2. **UI behavior follows the official JetBrains plugin** (`org.jetbrains.kotlin-toolchain`,
   decompiled tree under `_ref_official-plugin/decompiled/`), not the raw CLI,
   wherever they differ.
3. **Own features must be declared.** Anything the official plugin does not
   have (e.g. our CLI-version-compatibility notice) is an explicitly declared
   self-owned feature, not a silent addition.
4. **Deviations are ledgered.** Every known divergence from official behavior
   lives in the deviations table (§6) with its cause and re-check point.

## 3. Official mechanisms quick reference

Source references point into the decompiled plugin tree
(`_ref_official-plugin/decompiled/…`) or upstream sources.

### 3.1 Wrapper self-bootstrapping model

- The project root carries **two text scripts**: `kotlin.bat` (Windows) and
  `kotlin` (Unix). Each pins `kotlin_cli_version` + `kotlin_cli_sha256` and
  bootstraps: on first run (or version change, detected via the `.flag` file
  holding the dist SHA) it downloads
  `$KOTLIN_CLI_DOWNLOAD_ROOT/org/jetbrains/kotlin/kotlin-cli/$ver/kotlin-cli-$ver-dist.tgz`
  (default root `https://packages.jetbrains.team/maven/p/amper/amper`) plus a
  JRE (zulu via cdn.azul.com), unpacks into the OS cache
  (`%LOCALAPPDATA%\JetBrains\Kotlin\cli` on Windows; `~/Library/Caches/…` /
  `~/.cache/…` elsewhere), with a mutex against concurrent bootstraps.
- **Env family** (all optional): `KOTLIN_CLI_DOWNLOAD_ROOT`,
  `KOTLIN_CLI_JRE_DOWNLOAD_ROOT`, `KOTLIN_CLI_BOOTSTRAP_CACHE_DIR`,
  `KOTLIN_CLI_JAVA_HOME`, `KOTLIN_CLI_JAVA_OPTIONS`,
  `KOTLIN_CLI_NO_WELCOME_BANNER`,
  `KOTLIN_CLI_WRAPPER_ALWAYS_USE_INTRINSIC_VERSION`.
- **Execution**: the official plugin always runs the wrapper (command's first
  token = wrapper path, cwd = project root, registry key
  `amper.custom.wrapper.path` may override; `UtilsKt.kt:35-52`,
  `AmperTaskManager.kt:36-52`). **No PATH fallback** — wrapper missing means
  inspection error, not a global-PH attempt.
- **Version truth** = the wrapper script itself, parsed by regex
  (`AmperWrapperData.kt:106-108`): bat `^set kotlin_cli_version=(.*)$`, sh
  `^kotlin_cli_version=(.*)$` (sha likewise). Zero spawns, zero timeouts.
- Wrapper **templates** live upstream at
  `sources/amper-wrapper/resources/wrappers/wrapper.template.{sh,bat}` with
  macros `{{KOTLIN_TOOLCHAIN_VERSION}}` / `{{KOTLIN_TOOLCHAIN_DIST_TGZ_SHA256}}`
  and `{{include:...}}` expansion. The template itself has been byte-stable
  across 0.14.1 ↔ 0.15.0 (only the two macro values change).
- Measured bootstrap: first run ≈ 80.5 s / ≈ 688 MB (dist + JRE); subsequent
  runs ≈ 1.8 s. Banner format:
  `Kotlin Toolchain version $mavenVersion ($commitShortHash, $commitDate)`
  (`AmperVersion.kt`).

### 3.2 The two template lists (do not conflate)

- **Plugin UI `fileTemplates/internal/`** (7 templates): Kotlin JVM
  Application / Kotlin Desktop / Kotlin Android / Kotlin KMP Library /
  Kotlin JVM Library / Kotlin iOS / Kotlin Custom. This is the alignment
  target for our `kt-new-module` command (UI behavior follows the official
  plugin).
- **CLI `--from-template`** (project scaffolding): compose-android /
  compose-desktop / jvm-cli / kotlin-multiplatform-app /
  kotlin-multiplatform-library / ktor-server / spring-boot-kotlin.
- **Interactive `kotlin new` wizard** (0.15.0 measured): only **5 visible
  forms** — the parameterized ComposeApp flow (our `kmp-app`) plus 4 static
  templates (jvm-cli, kotlin-multiplatform-library, ktor-server,
  spring-boot-kotlin). compose-desktop / compose-android standalone forms are
  **not** offered by the CLI wizard; our wizard generator mirrors the 5, and
  their scenarios are covered by platform selection inside `kmp-app`.

### 3.3 Built-in catalog

- Hardcoded in the official frontend library
  (`libraries-amper/.../frontend/catalogs/BuiltInCatalog.kt`): alias list +
  GAV coordinates are code; **versions arrive as constructor parameters**
  (kotlin / compose / ktor / serialization / rpc / dataframe /
  compose-hot-reload) — a CLI release that bumps defaults changes exactly
  those values.
- `compose.desktop.currentOs` resolves its coordinate through the **host
  system** (`desktop-jvm-${systemInfo.getFamilyArch()}` → e.g.
  `desktop-jvm-windows-x64`).
- material3 derivation: `CatalogKt.composeMaterial3VersionForCMPVersion`
  (`CatalogKt.kt:50-114`) maps Compose versions to material3 versions
  (≥1.13.0-beta01 → aligned; 1.12.x → 1.12.0-alpha03; 1.11.x →
  1.11.0-alpha07; ≥1.10.0-beta02 → 1.10.0-alpha05; 1.10.0-beta01 →
  1.10.0-alpha04; 1.9.x table; 1.8.2 → aligned). Our port:
  `material3_version_for_cmp` in `src/builtin_coords.rs`.
- Our extracted counterparts: `src/catalog_data.rs` (aliases; 258 as of
  0.15.0) and `src/schema_data.rs` (schema surface).

### 3.4 Official quick-fix chain

`AmperNoBuildSystemConfiguredInspectionBase` walks up from the file's
directory (tailrec) looking for the wrapper file name (platform-dependent);
`projectLinked && wrapper inside project root` passes, otherwise WARNING
"Kotlin Toolchain is not configured" + `ConfigureAmperFix`, which runs
`fetchLatestVersion()` (Maven `maven-metadata.xml`, filters `-dev-`, takes
the max ComparableVersion; falls back to `latestKnownVersion`) and
`downloadKotlinWrappersTo(...)` from the distribution repo (default
`https://cache-redirector.jetbrains.com/maven/ultimate-public`, honors
`KOTLIN_CLI_DOWNLOAD_ROOT`).

## 4. Per-release diff checklist

For each domain: what to check / method / our file to touch.

| Domain | Check | Method | Files |
|---|---|---|---|
| Schema key surface | added/removed/hidden keys, `Since` values, doc wording | checkout the new tag in `_ref_kotlin-toolchain`, rerun `scripts/extract_schema_data.py` (+ `--check` idempotency; `hidden_keys_contract` test seeds from the script) | `src/schema_data.rs` (+ `catalog_data.rs` only if `catalog.kt` changed), `scripts/extract_schema_data.py` tests |
| Built-in catalog aliases | `catalog.kt` diff between tags | byte-diff the two versions (0.14.1→0.15.0 was zero-diff) | `src/catalog_data.rs` |
| material3 derivation | `CatalogKt` logic changes | read official source, port if-else verbatim, extend boundary tests | `src/builtin_coords.rs` |
| Template resources | `sources/amper-project-templates/resources/templates/` diff; wrapper template blob SHA | GitHub compare between tags | `src/newmodule.rs` (fileTemplates skeletons), `generators/kotlin-toolchain.toml` (scaffold artifacts) |
| Command option surface | all subcommand `--help` vs our option tables | loop `kotlin <cmd> --help` old vs new; diff | `src/lib.rs` tables, `kt-convert` (`tool convert-project`), `kt-jaeger` (`tool jaeger`), `kt-do` |
| Own diagnostics | representative cases still behave identically | run the probe matrix (`scripts/diagnostics_probe.py --kotlin <cli>`, 42 cases — 2026-12-18 baseline) and read the per-probe verdicts | `src/diagnostics*` |
| Build output / teamcity parsing | `✓ Compilation successful …` / `Build successful` / `╭─ ERROR` cards; teamcity message set | build + test a probe project, diff output shapes | `src/diag_forward.rs`, test-tree parser |
| Version string & Since gating | `kotlin --version` format; new `Since` values | run `--version`; grep schema diffs for `Since` | `src/completion.rs` (fallback baseline), schema data |
| Generator default versions | `DefaultVersions.kt` bumps (0.15.0: kotlin 2.5.0, compose 1.13.0, ktor 3.6.2, serialization 1.13.0, ksp 2.3.14, dataframe rc02, compose-hot-reload 1.3.0, androidCompileApiLevel split Major+Minor) | read upstream source; regenerate artifacts | `generators/kotlin-toolchain.toml` |
| Wrapper macro values | version + dist sha256 pair (template usually byte-stable) | render template with new values or extract from a real CLI-generated project | `generators/kotlin-toolchain.toml` |
| Official fileTemplates | `fileTemplates/internal/` list & contents | list the decompiled tree | `src/newmodule.rs` |

## 5. Upgrade procedure

Step-by-step, in order. Each numbered step lands as its own logical commit.

1. **Upgrade the local CLI** (stable channel only):
   - Acquire the stable wrapper the same way the official plugin does (§3.4)
     or the GitHub release asset; **distinguish dev vs stable** by the
     version line (`0.15.0` vs `0.15.0-dev-…`).
   - If the remote blob is LF, **convert to CRLF** before installing (cmd
     batch files break on LF — see §7).
   - Back up the previous wrapper (e.g. `kotlin.bat.bak-<oldver>` outside the
     repo), install, verify `kotlin --version` shows the stable version, and
     smoke-test `kotlin build` on a minimal jvm-cli project.
2. **Diff-audit batch** — run the §4 checklist against the new tag; produce a
   domain-by-domain adaptation list with risk levels.
3. **Schema re-extraction** — new tag into `_ref_kotlin-toolchain`, rerun the
   extractor, review the diff (expected: removed sections drop out, hidden
   keys enter the whitelist), `cargo test` green.
4. **Generator matrix re-test** — regenerate all combinations and byte-compare
   against real CLI artifacts. Baseline matrix (13): 9 KMP platform
   combinations (k-android / k-ios / k-desktop / k-web / k-server /
   k-default3 / k-all / k-ad / k-ws) + 4 template forms (jvm-cli /
   kmp-library / ktor-server / spring-boot-kotlin). `scripts/generate_generator_toml.py`
   must stay byte-identical (idempotency check).
5. **newmodule / fileTemplates alignment** — skeletons byte-identical to the
   official `.ft` templates for the 7 UI templates (§3.2).
6. **Version baseline updates** — `completion.rs` fallback baseline, the
   version-compatibility notice baseline (own feature), and any
   `Since`-gated completion behavior.
7. **Verify & ship locally** — `cargo test` all green → `sync-install.ps1
   -Install` (two dist/ copies covered by the script) → **pack + check with
   the release CLI** (v0.1.61-era Linux CLI under WSL; see §7 pitfall) →
   CHANGELOG (bilingual, user-facing tone per CHANGELOG.md/CHANGELOG.zh-CN.md;
   `plugin.toml` `change-notes` stays the fixed GitHub pointer, update only its
   host-requirement line if the host floor changes) → README/docs touch-ups.
8. **Re-verify this runbook** and record any corrections.

## 6. Known deviations ledger

| Deviation | Cause | Re-check point on upgrade |
|---|---|---|
| Plugin **command** channel (kt-build/check/package/…) runs global PATH `kotlin`, not the per-project wrapper | Host capability pin `(plugin_id, "process:<program>")` binds the program string at install time; per-project paths cannot enter the pin (ide-host `ledger.rs:458-484`, `plugins/mod.rs:584-590`) | Host API 1.24+: watch for capability/program decoupling; run-configuration channel also exports bare `kotlin` (host exact-match pin constraint; optional project-level `process:kotlin` override in Settings → Plugins) |
| `kmp-app` with **server-only** selection still emits `shared/` (CLI does not) | Host `when` lacks cross-field OR; mitigated by field hint ("select at least one UI platform; server-only → Ktor template") and header deviation note | Host scaffold engine gains OR/NOT conditions → fix generation |
| Generator file bodies use **LF** line endings (CLI Windows artifacts use CRLF) | Host scaffold engine has no per-platform newline logic; `kotlin.bat` is the exception (CRLF preserved via escaped `\r`) | Engine adds newline policy → switch |
| Missing-wrapper quick-fix **embeds** the template (official downloads from Maven at runtime) | Since batch H (2026-12-20): the quick fix mirrors `fetchLatestVersion` semantics over the optional `net:cache-redirector.jetbrains.com` grant and its 307 redirect target `net:artifacts-caching-proxy.aws.intellij.net` (metadata + `.sha256` sidecar GETs, `-dev-` filter, max version, embedded-stable fallback) and stamps the byte-identical templates with the fetched version. The official plain wrapper-script URL is lost in the decompiled bytecode and unpublished at the artifact path (verified live); stamping is the CLI's own substitution (`sources/amper-wrapper`), reaching the same end state. The official `KOTLIN_CLI_DOWNLOAD_ROOT` override does not affect plugin-side fetches (sandbox cannot read host env); it still reaches the generated scripts at CLI bootstrap | Metadata URL / sidecar shape on CLI upgrade (§5 step 1); env-honoring note |
| **CLI-version-compatibility notice** (own feature; official has none) | User-directed addition: warns when the project wrapper pin is older/newer than the plugin baseline (0.15.0) | Baseline bump each upgrade; keep notice-only semantics (never blocking) |
| Offline diagnostic **presentation** (severity levels + message wording) is ours | Severity follows the official frontend inspection tiers (missing/blank/type = Error; unknown-key/bad-dependency/platforms = Warning), while the CLI renders all of them as terminal ERROR; messages are concise ours except `missing-product` (official text). Rule set + anchors verified by the 2026-12-18 probe matrix (39 cases, locked in unit tests) | On upgrade re-run the probe matrix per rule; adjust only when the CLI's rule semantics (not severity) changed |
| Binary artifacts not generated: launcher PNGs / `Assets.xcassets` / `.mcp.json`; `{{kotlin.scripts}}` anchor not carried | Text-file generator scope; host renders unknown fields as empty | Host engine supports binary/asset output → revisit |
| iOS targets not build-verified | Windows-only dev machine | Any macOS availability |
| `git init` left to the host wizard's own checkbox | Host already offers it | — |

## 7. Pitfalls (project-level, upgrade-relevant)

- **`.bat` must be CRLF.** Remote blobs (GitHub raw) are LF; cmd breaks on
  LF. Convert before installing. Inside the generator TOML, `kotlin.bat`
  content uses a basic multiline string with explicit `\r` escapes (block
  scalars strip `\r`) — keep that representation when regenerating.
- **Windows longpaths**: `_ref_kotlin-toolchain` checkout produced ~5295
  phantom deletions; enabling git longpaths fixed it. Re-check after any
  clean re-clone.
- **JVM-spawning CLI commands need the proxy via `JAVA_TOOL_OPTIONS`** — the
  CLI's dependency downloads do not honor `HTTP_PROXY` alone.
- **dev vs stable wrapper**: distinguish by the pinned version line
  (`0.15.0-dev-4679` vs `0.15.0`). Only stable may serve as the alignment
  baseline.
- **Packing**: the locally cargo-installed `openidea-plugin` CLI (0.1.60-era)
  **silently drops** `[[contributes.projectGenerators]]` ("not supported by
  this version of the IDE; skipped"). Always pack/check with the release CLI
  (v0.1.61 Linux binary under WSL, kept in the job tmp dir; see AGENTS.md).
- **Display-layer token pollution**: single textual reads of keys/paths can
  show corrupted 8-letter tokens; judge by byte-level output (`od -c`, file
  hashes) or real runs, never one screenshot of text.
