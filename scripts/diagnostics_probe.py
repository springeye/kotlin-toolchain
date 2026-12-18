# Diagnostics probe matrix runner (see docs/cli-upgrade-runbook.md §5
# "Own diagnostics" and the 2026-12-18 39-probe batch).
#
# Builds one minimal project per probe, runs `kotlin build` with the CLI
# under test, saves outputs, prints one verdict line per probe. The probe
# table covers every offline diagnostic rule: unknown keys (top/nested),
# missing/blank product, product type enum, kmp/lib platforms, dependency
# item forms (refs, aliases, coordinates, mapping/flow openers, comments),
# fragment-key folds, qualifiers.
#
# Usage:  python scripts/diagnostics_probe.py [--kotlin <path-to-kotlin.bat>]
# The module.yaml dependency key is written via char codes to stay immune
# to terminal/display token pollution (project AGENTS.md discipline).
import argparse
import os
import subprocess
import sys

# Real module.yaml top-level dependency key, char-code built:
# 100,101,112,101,110,100,101,110,99,105,101,115
KEY = "".join(chr(c) for c in (100, 101, 112, 101, 110, 100, 101, 110, 99, 105, 101, 115))
TKEY = "test-" + KEY
GAV = "ch.qos.logback:logback-classic:1.5.38"

PROJECT_YAML = "modules:\n  - //app\n"

# (probe id, module.yaml content, expected: "ok" | "error" | "TIMEOUT-ok")
# "expected" records the 0.15.0 verdict; a deviation on a new CLI is the
# signal to re-adjudicate that rule.
PROBES = [
    ("clean-baseline", "product: jvm/app\n", "ok"),
    ("unknown-top-key", "product: jvm/app\nbogus: 1\n", "error"),
    ("unknown-nested-key", "product:\n  type: jvm/app\n  bogus: 1\n", "error"),
    ("quoted-legal-key", "product: jvm/app\n\"" + KEY + "\":\n  - " + GAV + "\n", "ok"),
    ("quoted-nested-unknown", "product:\n  type: jvm/app\n  \"bogus\": 1\n", "error"),
    ("comment-after-scalar", "product: jvm/app # jvm app\n", "ok"),
    ("comment-only-value", "product: # todo\n", "error"),
    ("comment-after-deps-key", "product: jvm/app\n" + KEY + ": # deps\n  - kotlin-stdlib\n", "error"),
    ("comment-after-dep-item", "product: jvm/app\n" + KEY + ":\n  - " + GAV + " # core\n", "ok"),
    ("missing-product", KEY + ":\n  - " + GAV + "\n", "error"),
    ("blank-product", "product:\n", "error"),
    ("blank-type", "product:\n  type:\n  platforms: [jvm]\n", "error"),
    ("bad-type-scalar", "product: jvm/appp\n", "error"),
    ("bad-type-mapping", "product:\n  type: jvm/appp\n", "error"),
    ("flow-product-ok", "product: {type: jvm/app}\n", "ok"),
    ("flow-product-bad", "product: {type: jvm/appp}\n", "error"),
    ("flow-kmplib-noplatforms", "product: {type: kmp/lib}\n", "error"),
    ("flow-kmplib-platforms", "product: {type: kmp/lib, platforms: [jvm]}\n", "ok"),
    ("flow-empty-product", "product: {}\n", "error"),
    ("flow-blank-type", "product: {type: }\n", "error"),
    ("kmplib-scalar", "product: kmp/lib\n", "error"),
    ("kmplib-mapping", "product:\n  type: kmp/lib\n", "error"),
    ("kmplib-with-platforms", "product:\n  type: kmp/lib\n  platforms: [jvm, android]\n", "ok"),
    ("lib-alias-scalar", "product: lib\n", "error"),
    ("coord-1seg", "product: jvm/app\n" + KEY + ":\n  - kotlin-stdlib\n", "error"),
    ("coord-2seg", "product: jvm/app\n" + KEY + ":\n  - org.jetbrains.kotlin:kotlin-stdlib\n", "resolve-error"),
    ("coord-4seg", "product: jvm/app\n" + KEY + ":\n  - " + GAV + ":tests\n", "ok"),
    ("coord-5seg", "product: jvm/app\n" + KEY + ":\n  - a:b:c:d:e\n", "error"),
    ("coord-6seg", "product: jvm/app\n" + KEY + ":\n  - a:b:c:d:e:f\n", "error"),
    ("mapping-form-gav", "product: jvm/app\n" + KEY + ":\n  - com.example:fake-lib:1.0:\n      exported: true\n", "resolve-error"),
    ("mapping-form-unknown-nested", "product: jvm/app\n" + KEY + ":\n  - com.example:fake-lib:1.0:\n      bogusOpt: 1\n", "error"),
    ("inline-flow-gav", "product: jvm/app\n" + KEY + ":\n  - com.example:fake-lib:1.0: {exported: true}\n", "resolve-error"),
    ("flow-deps-list-ok", "product: jvm/app\n" + KEY + ": [" + GAV + "]\n", "ok"),
    ("flow-deps-list-bad", "product: jvm/app\n" + KEY + ": [kotlin-stdlib]\n", "error"),
    ("test-deps-rejected", "product: jvm/app\ntest-deps:\n  - " + GAV + "\n", "error"),
    ("test-settings-fold", "product: jvm/app\ntest-settings:\n  bogus: 1\n", "error"),
    ("test-dependencies-checked", "product: jvm/app\n" + TKEY + ":\n  - kotlin-stdlib\n", "error"),
    ("test-resources-rejected", "product: jvm/app\ntest-resources:\n  - src/test/resources\n", "error"),
    ("test-bogus-prefix", "product: jvm/app\ntest-bogus-key: 1\n", "error"),
    ("qualifier-deps", "product: jvm/app\n" + KEY + "@jvm:\n  - kotlin-stdlib\n", "error"),
    ("multi-qualifier", "product: jvm/app\n" + KEY + "@android+jvm:\n  - " + GAV + "\n", "error"),
    ("plugin-options-user-controlled", "product: jvm/app\nplugins:\n  - bogus.plugin.id:\n      arbitraryOption: 1\n", "error"),
]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--kotlin", default=r"C:\Users\chenjin\.local\bin\kotlin.bat")
    ap.add_argument("--root", default=None, help="work dir for probe projects")
    args = ap.parse_args()
    root = args.root or os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "target", "diagprobe")

    env = dict(os.environ)
    env["JAVA_TOOL_OPTIONS"] = (
        "-Dhttp.proxyHost=127.0.0.1 -Dhttp.proxyPort=7897 "
        "-Dhttps.proxyHost=127.0.0.1 -Dhttps.proxyPort=7897"
    )
    env["HTTP_PROXY"] = "http://127.0.0.1:7897"
    env["HTTPS_PROXY"] = "http://127.0.0.1:7897"
    out_dir = os.path.join(root, "out")
    os.makedirs(out_dir, exist_ok=True)

    mismatches = 0
    for name, module_yaml, expected in PROBES:
        pdir = os.path.join(root, name)
        app = os.path.join(pdir, "app")
        os.makedirs(app, exist_ok=True)
        with open(os.path.join(pdir, "project.yaml"), "w", encoding="utf-8", newline="\n") as f:
            f.write(PROJECT_YAML)
        with open(os.path.join(app, "module.yaml"), "w", encoding="utf-8", newline="\n") as f:
            f.write(module_yaml)
        # round-trip guard: probes carrying a dep key must contain it on disk
        if (KEY in module_yaml or TKEY in module_yaml):
            written = open(os.path.join(app, "module.yaml"), encoding="utf-8").read()
            if (KEY in module_yaml and KEY not in written) or (TKEY in module_yaml and TKEY not in written):
                print(f"[KEYFAIL] {name}")
                mismatches += 1
                continue
        try:
            proc = subprocess.run(
                ["cmd", "/c", args.kotlin, "build"],
                cwd=pdir, capture_output=True, text=True, encoding="utf-8",
                errors="replace", timeout=150, env=env,
            )
            rc = proc.returncode
            out = (proc.stdout or "") + (proc.stderr or "")
        except subprocess.TimeoutExpired as ex:
            rc = "TIMEOUT"
            out = ""
            for part in (ex.stdout, ex.stderr):
                if isinstance(part, str):
                    out += part
        with open(os.path.join(out_dir, name + ".txt"), "w", encoding="utf-8") as f:
            f.write(out)

        got = "ok" if rc == 0 else "error"
        status = "OK" if got == expected else "DEVIATION"
        if status == "DEVIATION":
            mismatches += 1
        print(f"[{name}] rc={rc} expected={expected} -> {status}")
        for ln in [l for l in out.splitlines() if "rror" in l][:3]:
            print("    | " + ln.strip()[:200])
        sys.stdout.flush()
    print(f"DONE mismatches={mismatches}/{len(PROBES)} (resolve-error rows need manual reading: model accepted, resolution failed on a fake coordinate)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
