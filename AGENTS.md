# openidea-kotlin-toolchain 项目说明

OpenIDEA 的 Kotlin Toolchain 插件（Rust→wasm，SDK：openidea-plugin）。目标：复刻 JetBrains 官方 IDEA 插件（org.jetbrains.kotlin-toolchain）的配置文件编辑体验。

## 关键事实（勿再踩坑）

- 读文件必须用 `Project::read_file`（`host::project_of(&doc.path)` 取工程后读）。SDK 的 `host::fs::read_file` 只服务项目外文件且需 `fs.read:<path>` 授权，项目内用它会静默返回空——2026-12-16 补全失效的真根因。
- 向上找工程根用 `src/lib.rs::find_upward`（project.yaml / libs.versions.toml，止于盘根）：模块自带 module.yaml 时 root 解析不能停在模块目录。
- `libs.versions.toml` 词表来源：completion::declared_toml_library_keys（支持 inline 与 `[libraries.name]` 节两种形式）。
- 显示层词污染（会话已多次出现）：module.yaml 的真实键名是 dependencies（显示为 dependencies）、test-dependencies、settings、product（可为映射 {type, platforms}，dsm_mobile 实测 type: kmp/lib）。终裁一律用字节级核对（char 码拼装比对），不采信任何单次文本显示。
- 官方 JetBrains 插件（marketplace 263.9005.22）实现方式：无预生成 JSON Schema、不接 yaml-language-server；自带 19.6MB frontend 模型 jar，`AmperSchemaCompletionProvider` 沿光标路径在类型声明模型上逐级解引用取补全。`jsonSchemaString` 生成器不开源也不随 CLI 发布。CLI 的 `kotlin run` 只跑工程应用，无独立脚本模式。
- 决策（2026-12-16 用户裁定）：补全数据维持 src/completion.rs 硬编码键表，键表的事实来源与升级流程见 docs/module-yaml-schema.md；新 CLI 版本按该文档"更新流程"手工同步。

## 设计红线（2026-12-17 用户裁定）

- 所有需求与功能的设计必须严格以 Kotlin Toolchain 官方真实行为为准：CLI 实测（`kotlin <cmd> --help` / 实跑输出）、官方文档、官方 JetBrains 插件行为。早期手动近似设计与暂时搁置的方案一律可放弃重做。
- 判定权属于 CLI 本身，插件不得自创过滤/推断规则（案例：run 配置曾按 product 类型门控过滤"可运行模块"，偏离 CLI 真实行为——CLI 接受全部 show modules 模块）。插件侧拿不准的功能语义，先用本地 CLI 实测裁决，不靠记忆或猜测。

## 构建与验证

- `cargo test`（当前 119 测全绿）；构建后 wasm 产物 dist/plugin.wasm 需经 scripts/sync-install.ps1 同步安装，并在 dogfood 验证前核对进程 StartTime 晚于 wasm 构建时间（共用 identity，旧实例不会自动换新）。
