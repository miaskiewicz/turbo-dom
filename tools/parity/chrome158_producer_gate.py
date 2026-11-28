#!/usr/bin/env python3
"""Run the checked-in producer controls offline; this is not consumer network parity."""
import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
import platform
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
FIXTURES = {
    "crates/turbo-dom/tests/fixtures/rtdom_core_chrome158.json": "83b75c741fbe54a5e0af34aa824c133218c1d8d826d4c55b6ab16f4591eb11e3",
    "crates/turbo-dom-browser-env/tests/fixtures/navigator_profile_chrome158.json": "3231a91c817bbeca63058a5b53c4dfcc3f1b4895d8cd89b8b55452ede3079e09",
    "crates/turbo-dom-browser-env/src/window_getter_receivers_chrome158_0_8127_88.json": "fee3132b69a048890db544019dc26bb9e9de0fabdafe74cf642b491b8fbadd9b",
    "crates/turbo-dom-browser-env/src/window_getter_receivers_chrome158.json": "0c52ed2fe5d49c0af6aef738b569c2b4accc9740efac0738128ea3df3ab1c83a",
    "crates/turbo-dom-layout/tests/fixtures/live_geometry_chrome156.json": "cccf7ebf0de91991cab216a49749588fe1c7015cd0ccb5623418f33f73fac534",
    "scripts/rtdom-core-chrome-control.mjs": "7edffdcbd50a133580c04422a0168835b6d19a8b8b0ad99d1a537d8234d5d809",
    "scripts/navigator-profile-chrome-control.mjs": "25fd4686e6e14a2694023c3c61c947c9e6c726432d299c59531f8f67005b1bdb",
    "crates/turbo-dom-browser-env/tests/fixtures/navigator_profile_chrome158.mjs": "25fd4686e6e14a2694023c3c61c947c9e6c726432d299c59531f8f67005b1bdb",
    "scripts/window-getters-stable-chrome-control.mjs": "eac5d3a00921659c3eb53afd7f8acf15779845c235656eeda7f284fe19a708dc",
    "crates/turbo-dom-browser-env/src/window_getter_receivers_probe.js": "13010e1dd3e7d93893fbbba981518be95f6b1bb8d62b0e8389fd1ff2421a621f",
}
SDK = {
    "RUSTY_V8_ARCHIVE": ("RUSTY_V8_ARCHIVE_SHA256", "c0fb08bd40b347ae58583c420193c9a1ef990221c58592d53b796fd2584d1665"),
    "RUSTY_V8_SRC_BINDING_PATH": ("RUSTY_V8_SRC_BINDING_SHA256", "d9bd6f77bfcfc6910c68c13c6894b55c4f11773888a4fd786045a6de1fa055c0"),
}
# The navigator test checks control consistency, not an embedder's network stack.
GATES = {
    "v8-runtime-identity": (["--manifest-path", "crates/turbo-dom-v8/crate/Cargo.toml", "--test", "chrome_158_identity"], 1),
    "dom-mutations-chrome158": (["-p", "turbo-dom", "--test", "rtdom_core_chrome"], 16),
    "navigator-control-integrity": (["-p", "turbo-dom-browser-env", "--test", "navigator_profile_chrome158"], 1),
    "window-getters-chrome158-v8": (["-p", "turbo-dom-browser-env", "--features", "host-internals", "--test", "auxiliary_window_proxy", "window_getter_receivers_match_chrome158_before_and_after_retirement", "--", "--exact"], 1),
    "static-geometry-chrome156": (["-p", "turbo-dom-layout", "--test", "fullscreen_chrome"], 3),
}


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def validate_sdk(environ):
    if sys.platform != "darwin" or platform.machine() != "arm64":
        raise ValueError("this gate pins the macOS arm64 SDK; use a reviewed platform-specific gate")
    for key in ("V8_FROM_SOURCE", "DOCS_RS", "DENO_TRYBUILD", "RUSTFLAGS",
                "CARGO_ENCODED_RUSTFLAGS", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER",
                "CARGO_BUILD_TARGET"):
        if environ.get(key):
            raise ValueError(f"unset {key}; it can change the tested build")
    for path_key, (hash_key, expected) in SDK.items():
        if not environ.get(path_key) or environ.get(hash_key) != expected:
            raise ValueError(f"set {path_key} and {hash_key} to the reviewed macOS 158 SDK")
        if sha(environ[path_key]) != expected:
            raise ValueError(f"{path_key} does not match the recorded SDK hash")


def validate_fixtures(root=ROOT):
    for path, expected in FIXTURES.items():
        if sha(root / path) != expected:
            raise ValueError(f"control hash mismatch: {path}")


def check_result(output, returncode, minimum):
    match = re.search(r"test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;", output)
    return bool(returncode == 0 and match and int(match[1]) >= minimum and int(match[2]) == 0 and int(match[3]) == 0)


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", required=True, help="new evidence directory")
    args = parser.parse_args()
    validate_sdk(os.environ)
    validate_fixtures()
    if git("status", "--porcelain"):
        raise ValueError("commit or account for checkout changes before collecting final-commit evidence")
    if not os.environ.get("CARGO_TARGET_DIR"):
        raise ValueError("set CARGO_TARGET_DIR to an isolated producer target")
    out = Path(args.out).resolve()
    out.mkdir(parents=True, exist_ok=False)
    head = git("rev-parse", "HEAD")
    locks = [ROOT / "Cargo.lock", ROOT / "crates/turbo-dom-v8/crate/Cargo.lock"]
    lock_hashes = {str(path.relative_to(ROOT)): sha(path) for path in locks}
    report = {"commit": head, "timestamp_utc": datetime.now(timezone.utc).isoformat(),
              "rustc": subprocess.check_output(["rustc", "+stable", "--version"], text=True).strip(),
              "lock_sha256": lock_hashes,
              "sdk_sha256": {key: value[1] for key, value in SDK.items()},
              "network_parity": "not run: transport owned by downstream", "chrome158_render_parity": "not run: geometry fixtures below are Chrome 156", "results": {}}
    environment = dict(os.environ, CARGO_BUILD_JOBS="1", CARGO_NET_OFFLINE="true")
    identity = [sys.executable, "crates/turbo-dom-v8/scripts/generate_158.py", "--check",
                "--archive", "crates/turbo-dom-v8/.download/rusty_v8-158-source.tar.gz"]
    checked = subprocess.run(identity, cwd=ROOT, env=environment, stdout=subprocess.PIPE,
                             stderr=subprocess.STDOUT, text=True)
    identity_log = out / "generated-v8-source.log"
    identity_log.write_text(checked.stdout)
    report["generated_v8_source"] = {"command": identity, "exit": checked.returncode,
                                     "log_sha256": sha(identity_log)}
    if checked.returncode:
        (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
        return 1
    for name, (args, minimum) in GATES.items():
        # Cargo options must precede the test harness's `--` separator.
        command = ["cargo", "+stable", "test", "--locked", "--offline", "-j", "1", *args]
        result = subprocess.run(command, cwd=ROOT, env=environment, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        log = out / f"{name}.log"
        log.write_text(result.stdout)
        ok = check_result(result.stdout, result.returncode, minimum)
        report["results"][name] = {"command": command, "exit": result.returncode, "passed": ok, "log_sha256": sha(log)}
        if not ok:
            break
    checked_after = subprocess.run(identity, cwd=ROOT, env=environment, stdout=subprocess.PIPE,
                                   stderr=subprocess.STDOUT, text=True)
    after_log = out / "generated-v8-source-after.log"
    after_log.write_text(checked_after.stdout)
    report["generated_v8_source_after"] = {"exit": checked_after.returncode,
                                           "log_sha256": sha(after_log)}
    report["source_unchanged"] = (head == git("rev-parse", "HEAD") and not git("status", "--porcelain")
                                  and checked_after.returncode == 0
                                  and lock_hashes == {str(path.relative_to(ROOT)): sha(path) for path in locks})
    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    return 0 if len(report["results"]) == len(GATES) and all(x["passed"] for x in report["results"].values()) and report["source_unchanged"] else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print(f"producer parity gate: {error}", file=sys.stderr)
        sys.exit(2)
