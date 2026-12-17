# OpenIDEA Kotlin Toolchain Plugin

An OpenIDEA plugin providing support for Kotlin Toolchain (JetBrains'
unified build tool, formerly Amper) projects.

> The Chinese version of this glossary is at
> [GLOSSARY.zh-CN.md](GLOSSARY.zh-CN.md).

## Language

**Kotlin Toolchain project**:
a project whose root contains `project.yaml` or any `module.yaml`, built by
the Kotlin Toolchain CLI.
_Avoid_: Amper project, Gradle project

**Toolchain CLI**:
JetBrains' `kotlin` command line (wrapper `kotlin.bat` / `kotlin`), providing
build/run/test/show subcommands.
_Avoid_: the Kotlin compiler, kotlinc

**Execution configuration**:
a runnable entry the plugin exports to OpenIDEA, mapping one Toolchain CLI
invocation (run or test).
_Avoid_: run configuration (in the generic sense), launch config

**Config intelligence**:
completion, diagnostics and navigation for `module.yaml` / `project.yaml` /
the catalog, powered by the static schema.
_Avoid_: language service (this project has no LSP of its own)

**Project detection (root marker)**:
the marker file OpenIDEA uses to classify a project's type
(`project.yaml` / `module.yaml`).
_Avoid_: project file
