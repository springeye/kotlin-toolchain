# Security Policy

## Supported Versions

We release security fixes for the latest released version of the plugin.

## Reporting a Vulnerability

**Please do not report security vulnerabilities through public GitHub issues.**

Use [GitHub Security Advisories](https://github.com/springeye/kotlin-toolchain/security/advisories/new)
("Report a vulnerability") to submit a private vulnerability report. Include:

- The plugin version and the host IDE version involved
- Steps to reproduce or a proof of concept
- Impact assessment and any suggested fix

You can expect an initial response within a reasonable time frame. We will
credit reporters in the fix release unless they prefer to stay anonymous.

## Scope

- Plugin code in this repository (Rust → wasm) and its manifests
- How the plugin invokes the Kotlin Toolchain CLI and handles its output
- Out of scope: vulnerabilities in the OpenIDEA host IDE itself (report to the
  host project) and in the JetBrains Kotlin Toolchain CLI (report to JetBrains)

---

## 安全策略（中文对照）

**请不要通过公开 GitHub issue 报告安全漏洞。**

请使用 [GitHub Security Advisories](https://github.com/springeye/kotlin-toolchain/security/advisories/new)
（"Report a vulnerability"）提交私密漏洞报告，内容包含：涉及的插件与宿主版本、复现步骤或概念验证、影响评估与修复建议。我们会在合理时间内首次响应，并在修复版本中署名（除非你希望匿名）。

适用范围：本仓库的插件代码（Rust → wasm）与清单、插件对 Kotlin Toolchain CLI 的调用与输出处理。宿主 IDE 自身漏洞请报告给宿主项目；JetBrains CLI 漏洞请报告给 JetBrains。
