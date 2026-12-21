# P3 dependency-family probe matrix (BOM / SwiftPM / local-module / structure).
# All sensitive key names are built via char codes (token-pollution discipline).
import argparse
import os
import subprocess
import sys

DEPS = "".join(chr(c) for c in (100, 101, 112, 101, 110, 100, 101, 110, 99, 105, 101, 115))
TDEPS = "test-" + DEPS
SWIFT = "".join(chr(c) for c in (115, 119, 105, 102, 116, 80, 97, 99, 107, 97, 103, 101))
LOCALSWIFT = "".join(chr(c) for c in (108, 111, 99, 97, 108)) + SWIFT
BOM = "".join(chr(c) for c in (98, 111, 109))
APPLE = "".join(chr(c) for c in (97, 112, 112, 108, 101))
IOS = "".join(chr(c) for c in (105, 111, 115))
PRODUCTS = "".join(chr(c) for c in (112, 114, 111, 100, 117, 99, 116, 115))

GAV = "ch.qos.logback:logback-classic:1.5.38"
URL = "https://github.com/apple/example-package-playingcards.git"

PROJECT_YAML = "modules:\n  - //app\n"

# (probe id, module.yaml content) — expected verdicts are decided by this run.
PROBES = [
    ("ios-app-legal", f"product: {IOS}/app\n"),
    ("deps-bom", f"product: jvm/app\n{DEPS}:\n  - {BOM}: {GAV}\n"),
    ("testdeps-bom", f"product: jvm/app\n{TDEPS}:\n  - {BOM}: {GAV}\n"),
    ("deps-swift-scalar", f"product: jvm/app\n{DEPS}:\n  - {SWIFT}: {URL}\n"),
    ("deps-swift-mapping", f"product: jvm/app\n{DEPS}:\n  - {SWIFT}:\n      {PRODUCTS}: [x]\n"),
    ("testdeps-swift", f"product: jvm/app\n{TDEPS}:\n  - {SWIFT}: {URL}\n"),
    ("deps-jvm-swift", f"product: jvm/app\n{DEPS}@jvm:\n  - {SWIFT}: {URL}\n"),
    ("deps-local-dot", f"product: jvm/app\n{DEPS}:\n  - ./common\n"),
    ("deps-local-slash", f"product: jvm/app\n{DEPS}:\n  - /common\n"),
    ("testdeps-local-dot", f"product: jvm/app\n{TDEPS}:\n  - ./common\n"),
    ("deps-two-keys", f"product: jvm/app\n{DEPS}:\n  - a: 1\n    b: 2\n"),
    ("deps-swift-children", f"product: jvm/app\n{DEPS}:\n  - {SWIFT}: {URL}\n    {PRODUCTS}: [x]\n"),
    ("ios-deps-swift", f"product: {IOS}/app\n{DEPS}@{APPLE}:\n  - {SWIFT}: {URL}\n"),
    ("ios-deps-localswift", f"product: {IOS}/app\n{DEPS}@{APPLE}:\n  - {LOCALSWIFT}: ../pkg\n"),
    ("ios-deps-gav", f"product: {IOS}/app\n{DEPS}@{APPLE}:\n  - {GAV}\n"),
]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--kotlin", default=r"C:\Users\chenjin\.local\bin\kotlin.bat")
    ap.add_argument("--root", default=None)
    args = ap.parse_args()
    root = args.root or os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "target", "p3probe")

    env = dict(os.environ)
    env["JAVA_TOOL_OPTIONS"] = (
        "-Dhttp.proxyHost=127.0.0.1 -Dhttp.proxyPort=7897 "
        "-Dhttps.proxyHost=127.0.0.1 -Dhttps.proxyPort=7897"
    )
    env["HTTP_PROXY"] = "http://127.0.0.1:7897"
    env["HTTPS_PROXY"] = "http://127.0.0.1:7897"
    out_dir = os.path.join(root, "out")
    os.makedirs(out_dir, exist_ok=True)

    for name, module_yaml in PROBES:
        pdir = os.path.join(root, name)
        app = os.path.join(pdir, "app")
        os.makedirs(app, exist_ok=True)
        with open(os.path.join(pdir, "project.yaml"), "w", encoding="utf-8", newline="\n") as f:
            f.write(PROJECT_YAML)
        with open(os.path.join(app, "module.yaml"), "w", encoding="utf-8", newline="\n") as f:
            f.write(module_yaml)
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
        print(f"[{name}] rc={rc}")
        for ln in [l for l in out.splitlines() if ("rror" in l or "arn" in l)][:4]:
            print("    | " + ln.strip()[:200])
        sys.stdout.flush()
    print("DONE")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
