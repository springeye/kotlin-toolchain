# P3 dependency probe round 2 (scoped contexts + corrected localSwiftPackage).
import argparse
import os
import subprocess
import sys

DEPS = "".join(chr(c) for c in (100, 101, 112, 101, 110, 100, 101, 110, 99, 105, 101, 115))
SWIFT = "".join(chr(c) for c in (115, 119, 105, 102, 116, 80, 97, 99, 107, 97, 103, 101))
LOCALSWIFT = "".join(chr(c) for c in (108, 111, 99, 97, 108, 83, 119, 105, 102, 116, 80, 97, 99, 107, 97, 103, 101))
BOM = "".join(chr(c) for c in (98, 111, 109))
APPLE = "".join(chr(c) for c in (97, 112, 112, 108, 101))
IOS = "".join(chr(c) for c in (105, 111, 115))

GAV = "ch.qos.logback:logback-classic:1.5.38"
URL = "https://github.com/apple/example-package-playingcards.git"
PROJECT_YAML = "modules:\n  - //app\n"

PROBES = [
    ("jvm-deps-bom", f"product: jvm/app\n{DEPS}@jvm:\n  - {BOM}: {GAV}\n"),
    ("jvm-deps-local", f"product: jvm/app\n{DEPS}@jvm:\n  - ./common\n"),
    ("jvm-deps-swift-map", f"product: jvm/app\n{DEPS}@jvm:\n  - {SWIFT}:\n      repository:\n        url: {URL}\n"),
    ("ios-deps-localswift", f"product: {IOS}/app\n{DEPS}@{APPLE}:\n  - {LOCALSWIFT}: ../pkg\n"),
    ("ios-deps-localswift-abs", f"product: {IOS}/app\n{DEPS}@{APPLE}:\n  - {LOCALSWIFT}: C:/elsewhere/pkg\n"),
    ("jvm-deps-localswift", f"product: jvm/app\n{DEPS}@jvm:\n  - {LOCALSWIFT}: ../pkg\n"),
]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--kotlin", default=r"C:\Users\develop\.local\bin\kotlin.bat")
    ap.add_argument("--root", default=None)
    args = ap.parse_args()
    root = args.root or os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "target", "p3probe2")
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
        sys.stdout.flush()
    print("DONE")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
