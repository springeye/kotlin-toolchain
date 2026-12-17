# Summary / 摘要

<!-- One or two sentences: what does this PR change? / 一两句话说明本 PR 改了什么。 -->

## Verification / 验证

<!-- CI must be green; list what you ran locally. / CI 必须全绿；列出本地实跑结果。 -->

- [ ] `cargo fmt --check` / `cargo clippy`
- [ ] `cargo test`
- [ ] `python scripts/extract_schema_data.py --check` (required if generator inputs changed / 若动了生成器输入则必勾)
- [ ] `openidea-plugin build .` + smoke test in IDE (if user-facing / 若面向用户，IDE 冒烟)

## Notes / 备注

<!-- Breaking changes, official-behavior references, or open questions. / 破坏性变更、官方行为依据或遗留问题。 -->
