# Contributing

Thanks for considering a contribution to the Kotlin Toolchain plugin for
OpenIDEA!

## Development environment

- Rust (stable) with the `wasm32-wasip2` std component
- Python 3 (for the schema pipeline)
- The `openidea-plugin` CLI (from the OpenIDEA SDK) for building and checking
  the wasm bundle
- PowerShell 7 (`pwsh`) for the install-sync script on Windows

See [docs/dev-environment.md](docs/dev-environment.md) for a full setup
walkthrough (CLI install, proxy, dogfood debugging, release packaging).

## Build, test, check

```sh
cargo test                                 # unit tests (mock host)
python scripts/extract_schema_data.py --check   # schema pipeline idempotency
openidea-plugin build .                    # -> dist/plugin.wasm
openidea-plugin check .                    # validate manifest & contributions
```

The schema data (`src/schema_data.rs`) is **generated** from the upstream
JetBrains/kotlin-toolchain schema sources by
`scripts/extract_schema_data.py`. Never hand-edit `schema_data.rs`; change the
generator instead, and keep `--check` idempotent (regenerating must produce a
byte-identical file).

## Submitting changes

1. Keep changes minimal and focused; one logical change per commit.
2. Commit messages are written in English (Conventional Commits prefixes:
   feat:/fix:/docs:/ci:/chore:/refactor:/test:/perf:). To avoid console
   encoding issues on Windows, write the message to a UTF-8 file and commit
   with `git commit -F <file>` rather than `-m`.
3. Run `cargo test` and `extract_schema_data.py --check` before committing.
   If you touch any generator input, also rebuild and smoke-test the wasm.
4. Limit commit scope with explicit pathspecs (`git commit -F msg.txt -- <paths>`)
   so unrelated work-in-progress never gets swept into your commit.
5. Every PR must keep CI green: `cargo fmt --check`, `cargo clippy`,
   `cargo test`, schema `--check`, and the wasm build.

## Documentation

Human-facing documents (README, docs/, GLOSSARY) are maintained bilingually:
the English version is the primary file without a suffix, and the Chinese
version carries the `.zh-CN.md` suffix (e.g. `README.md` / `README.zh-CN.md`).
When you add or change a human-facing document, update both languages in the
same change. Chinese translations are reference translations; in case of
conflict, the English text prevails.

## Reporting issues

- Bugs: use the bug report template
- Feature requests: use the feature request template
- Security vulnerabilities: follow [SECURITY.md](SECURITY.md) — never in a
  public issue

## Conduct

By participating you agree to abide by the
[Code of Conduct](CODE_OF_CONDUCT.md).

---

# 贡献指南（中文对照）

感谢考虑为本项目做贡献！

## 开发环境

Rust stable（含 `wasm32-wasip2` std 组件）、Python 3（schema 管线）、`openidea-plugin` CLI（OpenIDEA SDK 提供）、Windows 下的 PowerShell 7。

完整环境搭建指引（CLI 安装、代理、本地调试、release 打包）见 [docs/dev-environment.zh-CN.md](docs/dev-environment.zh-CN.md)。

## 构建、测试、检查

```sh
cargo test                                 # 单元测试（mock host）
python scripts/extract_schema_data.py --check   # schema 管线幂等校验
openidea-plugin build .                    # -> dist/plugin.wasm
openidea-plugin check .                    # 清单与贡献校验
```

`src/schema_data.rs` 是由 `scripts/extract_schema_data.py` 从上游
JetBrains/kotlin-toolchain 的 schema 源**生成**的——不要手工编辑；要改就改生成器，并保持 `--check` 幂等（重新生成必须字节一致）。

## 提交变更

1. 改动最小化、聚焦，一次提交一个逻辑变更。
2. 提交说明一律英文（Conventional Commits 前缀：feat:/fix:/docs:/ci:/chore:/refactor:/test:/perf:）。Windows 控制台编码易出问题：把说明写进 UTF-8 文件，用 `git commit -F <file>` 提交，不用 `-m`。
3. 提交前跑 `cargo test` 与 `extract_schema_data.py --check`；动了生成器输入则重新构建 wasm 并冒烟。
4. 用显式 pathspec（`git commit -F msg.txt -- <paths>`）限定提交范围，避免裹挟无关的进行中改动。
5. PR 必须保持 CI 全绿：`cargo fmt --check`、`cargo clippy`、`cargo test`、schema `--check`、wasm 构建。

## 文档

面向人的文档（README、docs/、GLOSSARY）双语维护：英文主版不带后缀，中文版加 `.zh-CN.md` 后缀（如 `README.md` / `README.zh-CN.md`）。新增或修改这类文档时，同一变更内两种语言同步更新。中文版为参考译版；如有冲突，以英文原文为准。

## 反馈渠道

缺陷用 bug 模板、功能建议用 feature 模板；安全漏洞走 [SECURITY.md](SECURITY.md)，不要走公开 issue。参与即视为同意[行为准则](CODE_OF_CONDUCT.md)。
