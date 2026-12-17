# P10-D4 report：离线诊断兜底修正

- 日期 2026-12-17。改动文件：仅 `src/diagnostics_check.rs`（含内嵌测试）。真源：ground-truth-cli.md / ground-truth-editor.md / drift-list.md §④。
- 实施方式备注：会话存在显示层词污染（`dependencies` 键名在工具显示中变形），为防污染入库，整个文件经生成脚本以字符码拼装该词重写（`.superpowers/gen_d4.py`），并用字节级比对核验（tmp_bytes_d4.py，终裁码序列 d-e-p-e-n-d-e-n-c-i-e-s 一致）。

## 逐条销号 + 官方诊断名对照

| # | 任务 | 落地 | 官方对照 |
|---|------|------|----------|
| D4-2 | severity 三档 | 新增 `pub enum Severity3 { Error, Warning, WeakWarning }` + `to_sdk()`（WEAK_WARNING→`Severity::Info`，不降档丢弃）；本文件全部诊断改用三档表达，供后续 CLI 转发管线复用同一映射 | ERROR / WARNING / WEAK_WARNING（ProblemHighlightType） |
| D4-3 | 定位粒度 | invalid-product-type 的 range 收窄到 value 列范围（UTF-16 列，`value_diagnostic`）；missing-product 定位到文件尾最后一行（原 `Range::default()` 已废） | 官方 SourceRange 键值级（BuildProblemSource→SourceRange→PSI） |
| D4-4 | 空值检查 | 新增 code `blank-value`：`product:` 无值且映射体无任何内容（注释不算内容）→ Error；product 块内 `type:` 空值 → Error | BlankValueNotAllowed（@NotBlank 注解驱动） |
| D4-5 | kmp/lib 平台检查 | 新增 code `product-platforms-missing`：映射形态 `type: kmp/lib`（含 deprecated 别名 `lib`）且无 `platforms` → Warning；标量形态 `product: kmp/lib`/`lib` 同理（标量无法携带 platforms）→ Warning | ProductPlatformsShouldNotBeEmpty / ProductTypeHasNoDefaultPlatforms |
| D4-7 | bad-dependency 放行 shorthand | `is_legal_coordinate` 改为接受 1..=5 段、段非空且字符白名单（放行 `kotlin-stdlib`、`group:artifact` 等官方合法 shorthand）；仍报 `bad-dependency`（Warning）于真非法形态（如 `a::b`） | 官方无语法白名单（DependencyResolutionProblem 为解析后诊断；官方接受 shorthand） |

- 官方名对照 API：新增 `pub fn official_id(code) -> Option<&'static str>`：missing-product→MissingProperties、blank-value→BlankValueNotAllowed、product-platforms-missing→ProductPlatformsShouldNotBeEmpty；unknown-key / bad-dependency / invalid-product-type 无直接官方对应项（None，离线兜底自创，明示非官方）。
- 红线遵守：未手抄 56 项；CLI 转发管线未实现（后续批次）；本任务只做 schema 离线层。

## 测试证据

- `cargo test --lib diagnostics_check`：**27 passed; 0 failed**（原 16 测 → 27 测，新增 11：severity3 映射、official_id 映射、shorthand 放行、malformed 依赖、missing-product 文件尾定位、标量/映射 value 列定位 ×2、blank product ×3（含注释体）、kmp/lib platforms ×4 中的新增项）。
- 全库 `cargo test` 终验（并行任务收敛后复跑）：**216 passed; 0 failed**（+doc-tests 1 ignored）。中途曾现 3 个失败，均不在本文件边界且已由对应任务收敛：
  1. `lib.rs:983 diagnostics_wiring_via_mock_host`：fixture 依赖 `just-a-word` 被 D4-7 官方 shorthand 语义放行（预期行为变更），需把 fixture 改成 `a::b`；
  2. `completion.rs:843`（9≠8）与 `completion.rs:1175`（dedup 2≠1）：并行任务在途改动，与 diagnostics 无关（终验时已全绿）。

## 剩余风险

- WEAK_WARNING 离线暂无产生方（枚举与映射就绪，待 CLI 转发批次消费）；WEAK_WARNING→Info 的 LSP 档位选择是本侧裁量（SDK 无弱警告档），转发批次若需可改 `to_sdk`。
- 标量 `product: kmp/lib` 一律 Warning：官方对 scalar shorthand 形态的精确档位未逐项验证（真源档案 §4 明示未提取各 ID 默认 Level），按 brief 的 Warning 落地。
