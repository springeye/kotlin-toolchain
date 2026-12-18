# Development environment setup

This guide walks through setting up a machine to build, debug, and patrol the
plugin. All commands were verified on Windows 10 / PowerShell 7 (`pwsh`);
unverified steps are marked as such. For a headless machine that only needs
the AI patrol, see the [patrol bootstrap](agent-patrol-schedule.md) instead.

## Requirements

- Rust stable (via rustup, e.g. through scoop) with the `wasm32-wasip2` target
- Python 3 (schema pipeline, patrol scripts)
- PowerShell 7 (`pwsh`) on Windows (install-sync script, host integration)
- The `openidea-plugin` CLI (from the OpenIDEA SDK)
- A proxy for GitHub access when behind a firewall (this document assumes
  `http://127.0.0.1:7897`)

## Installing and verifying

```sh
rustup target add wasm32-wasip2        # wasm target
cargo --version                        # rustup toolchain on PATH
python --version
pwsh --version
```

GitHub access needs the proxy in the current pwsh session:

```powershell
$env:HTTP_PROXY  = "http://127.0.0.1:7897"
$env:HTTPS_PROXY = "http://127.0.0.1:7897"
```

Install the CLI from the SDK repository (large compile; needs the proxy):

```sh
cargo install --git https://github.com/l0ng-ai/openidea ide-host --bin openidea-plugin
openidea-plugin --version   # verify; not verified on this machine — see note
```

> **Note (Windows):** the official OpenIDEA releases ship no Windows CLI
> asset (Linux has `openidea-plugin-linux-x86_64.gz`), so on Windows the CLI
> must be built with `cargo install` as above. Also note that older CLI
> builds reject `contributes.projectGenerators` when packing — if
> `openidea-plugin check`/`pack` complains about the generator contribution,
> your CLI is too old; rebuild/reinstall from the SDK `main`. (Verified with
> the WSL v0.1.61 CLI; the Windows-built version is unverified.)

## Build and test

```sh
cargo test                                 # unit tests (mock host)
openidea-plugin build .                    # -> dist/plugin.wasm
openidea-plugin check .                    # validate manifest & contributions
```

If the CLI is missing, `cargo build --release --target wasm32-wasip2` builds
the equivalent wasm to `target/wasm32-wasip2/release/*.wasm`; copy it to
`dist/plugin.wasm` yourself.

Commit rules (English Conventional Commits, test gates, pathspec discipline) live in [CONTRIBUTING.md](../CONTRIBUTING.md).

## Local debugging (dogfood)

1. Assemble the installable bundle (and check it):
   `pwsh -File scripts/sync-install.ps1` — without `-Install` this only
   assembles `dist/plugin` and runs `check`; add `-Install` to sync it to the
   IDE plugin directory.
2. Link it for development: `openidea-plugin link dist/plugin`. (Alternatively
   hand-write `%APPDATA%/ai.l0ng.openidea/plugins/links.json` as
   `{"paths": ["<absolute path to the bundle directory>"]}`; the bundle
   directory must contain `plugin.toml`, `dist/plugin.wasm`, `icon.svg`,
   `icons/`, `web/`, `generators/`, and `README.md`.)
3. On first load the host prompts for the five required capabilities
   (`project.read`, `project.write`, `process:kotlin`, `events`, `storage`);
   grants are recorded in `%APPDATA%/ai.l0ng.openidea/plugins/grants.json`
   keyed by plugin id (marketplace) or bundle directory path (dev-link), so a
   rebuild of the same capability set is accepted silently. Marketplace
   uninstall/reinstall clears the grant.
   **Pitfall:** dropping the bundle manually into `plugins/<id>/` (installed
   form) skips the consent UI and leaves the plugin stuck in `NeedsConsent`
   with no contributions registered — always use `link` or the marketplace.
4. Reload: trigger a re-read in `Settings › Plugins` or restart the host. The
   host process must have been started **after** the wasm build time to pick
   up the new wasm.
5. Run/test configuration program: exported configurations use bare
   `kotlin`, matching the manifest's `process:kotlin` declaration. Wrapper
   scripts are used for detection only (version pin, diagnostics, quick fix)
   — do **not** use the wrapper absolute path as a dynamic run-config
   `program`: the host only accepts a program string that exactly matches an
   existing pin and silently drops unmatched configurations. To run the
   project wrapper instead, optionally set a project-level `process:kotlin`
   program override to the wrapper in Settings → Plugins. If run/test
   configurations fail to appear, check the plugin's grants/pins in
   Settings.

### Troubleshooting

- Host log: `%LOCALAPPDATA%/ai.l0ng.openidea/logs/openidea.<date>.log`;
  plugin `eprintln!` output appears there with the
  `ide_plugin::runtime: stderr:` prefix.
- Each plugin call has a 500 ms hard timeout; overruns kill the plugin
  process. Keep chained work memoized and off the hot path.
- If a change does not appear, check the host process start time against the
  wasm build time (step 4 above).

## Release packaging

```sh
openidea-plugin pack    # packs from the repo root per plugin.toml
openidea-plugin check <pkg>
```

Windows caveat: a cargo-installed CLI older than 0.1.61 rejects
`contributes.projectGenerators` and silently drops `generators/` from the
package. Verify packaging with the v0.1.61 Linux CLI (release asset
`openidea-plugin-linux-x86_64.gz`, e.g. under WSL): unpack the `.oiplugin`
and confirm the `generators/` entries, then `check` without warnings. See the
[release notes in AGENTS.md](../AGENTS.md) and
[cli-upgrade-runbook.md](cli-upgrade-runbook.md) for the release process.

## Automated patrol

The AI patrol (Issue patrol + PR review tracking) uses an event detector plus
a daily automation fallback. On a new machine, follow the one-prompt
bootstrap in [agent-patrol-schedule.md](agent-patrol-schedule.md)
("New Environment Bootstrap"); it sets up the watcher
(`python scripts/agent-patrol-watch.py --watch --interval 300`), the daily
automation (cron `30 9 * * *`, tz `Asia/Shanghai`), and the per-time-slot
model rule (peak Beijing weekday hours: GLM-family models only; off-peak:
DeepSeek allowed) automatically.
