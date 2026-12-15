# kotlin test 输出采样 fixture（Task 6）

最小 Kotlin Toolchain 项目，用于采集 `kotlin test` 真实输出供插件解析器测试使用。

## 结构

```
project.yaml        # modules: [app]
app/module.yaml     # product: jvm/app
app/src/main.kt     # add() 主源码
app/test/AdderTest.kt  # 4 用例：2 通过 + 2 故意失败（fail / assertTrue(1==2)）
```

## 复现命令

环境：Windows + Kotlin Toolchain CLI 0.14.1（全局 `kotlin` 命令）。在本目录执行：

```pwsh
# 失败样本（pretty 格式，退出码 1）——提交版源码直接跑
kotlin test 1> stdout.txt 2> stderr.txt

# 团队格式样本（机器可读 TeamCity 事件，退出码 1）
kotlin test --format=teamcity 1> tc-stdout.txt 2> tc-stderr.txt

# 通过样本（pretty 格式，退出码 0）——需先把 AdderTest.kt 两个失败用例改为通过
# （临时版本内容见 sample-pass.txt 文件头注；改回失败版即恢复提交版）
```

stdout/stderr 拼接进样本文件时以 `=== STDOUT ===` / `=== STDERR ===` 分隔，头注记录采集命令与环境。

## 样本清单

| 文件 | 格式 | 结果 | 退出码 |
|---|---|---|---|
| sample-pass.txt | pretty | 4 通过 0 失败 | 0 |
| sample-fail.txt | pretty | 2 通过 2 失败 | 1 |
| sample-fail-teamcity.txt | teamcity | 2 通过 2 失败 | 1 |

## 采集时观察到的解析锚点（0.14.1）

- pretty 格式：`Started <Suite>` / `Started <test>()` / `Passed|Failed <test>()` / `=> Exception: ...`（失败详情缩进块）/ `Completed <Suite>` / 结尾 `Failures (N):` 汇总块 + `[ N tests ... ]` 统计框。测试事件在 stdout；wrapper WARNING 与 `ERROR:` 在 stderr。
- teamcity 格式：`##teamcity[testSuiteStarted|testStarted|testFinished|testFailed|...]`，`locationHint='java:test://<FQCN>/<method>'`；非 ASCII（含中文）在 message/details 中以 `|0x6b64` 形式的 Unicode 码点转义；`|[` `|'` `|r|n` 为 TeamCity 转义。
- `--include-classes=<FQN>` / `--include-test=<FQN>` 为按类/方法过滤测试的参数（Task 6 `select_args` 可用）。
- stderr 首行 WARNING「wrapper script is missing」在无 wrapper 项目恒出现，解析时应忽略。
