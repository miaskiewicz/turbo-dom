#!/usr/bin/env python3
"""Apply pinned Chrome 158, Deno, and timezone sources to rusty_v8 checkout.

First checkout denoland/rusty_v8 at the pinned source commit and initialize its
submodules. This script does not clone, download binaries, or publish anything.
"""

import argparse
import hashlib
import json
import subprocess
import sys
from pathlib import Path
from native_source_identity import require_clean_checkout
from native_windows_158 import verify as verify_windows_tools

ROOT = Path(__file__).resolve().parents[1]
PINS = json.loads((ROOT / "pins-158.json").read_text())


def git(directory, *args):
    return subprocess.check_output(["git", "-C", str(directory), *args], text=True).strip()


def run(directory, *args):
    subprocess.run(["git", "-C", str(directory), *args], check=True)


def verify(source):
    if git(source, "rev-parse", "HEAD") != PINS["source"]["commit"]:
        raise ValueError("rusty_v8 source commit differs from pin")
    if sys.platform == "win32":
        verify_windows_tools(source)
    v8 = source / "v8"
    if git(v8, "rev-parse", "HEAD^{tree}") != PINS["v8"]["patched_tree"]:
        raise ValueError("patched V8 tree differs from Chrome/Deno/timezone pin")
    require_clean_checkout(v8, "V8")
    icu = source / "third_party" / "icu"
    if git(icu, "rev-parse", "HEAD") != PINS["v8"]["icu_v8_deps_revision"]:
        raise ValueError("standalone V8 ICU submodule differs from V8 DEPS")
    require_clean_checkout(icu, "ICU")
    binding = source / "src" / "binding.cc"
    expected = PINS["generated"]["key_files"]["src/binding.cc"]
    if hashlib.sha256(binding.read_bytes()).hexdigest() != expected:
        raise ValueError("native binding shim differs from generated 158 crate")
    print(f"Verified V8 15.8.62.31 source tree {PINS['v8']['patched_tree']}")


def prepare(source):
    v8 = source / "v8"
    if git(source, "rev-parse", "HEAD") != PINS["source"]["commit"]:
        raise ValueError("rusty_v8 source commit differs from pin")
    if git(v8, "rev-parse", "HEAD") != PINS["v8"]["deno_submodule_revision"]:
        raise ValueError("initial V8 submodule differs from upstream rusty_v8 pin")
    if git(v8, "status", "--porcelain"):
        raise ValueError("initial V8 submodule has local changes")
    for field, digest_field in (
        ("deno_patch", "deno_patch_sha256"),
        ("timezone_patch", "timezone_patch_sha256"),
    ):
        path = ROOT / "patches" / PINS["v8"][field]
        actual = hashlib.sha256(path.read_bytes()).hexdigest()
        if actual != PINS["v8"][digest_field]:
            raise ValueError(f"native patch hash differs: {path.name}")
    chrome = PINS["v8"]["chrome_revision"]
    try:
        git(v8, "cat-file", "-e", f"{chrome}^{{commit}}")
    except subprocess.CalledProcessError:
        run(v8, "fetch", "origin", chrome)
    run(v8, "checkout", "--detach", chrome)
    for field in ("deno_patch", "timezone_patch"):
        run(v8, "apply", str(ROOT / "patches" / PINS["v8"][field]))
    run(v8, "add", "-u")
    run(v8, "-c", "user.name=turbo-dom-build", "-c",
        "user.email=build@turbo-dom.invalid", "commit", "-m",
        "Apply pinned Deno and timezone patches to Chrome 158 V8")
    for name, expected in PINS["patches"].items():
        path = ROOT / "patches" / name
        if hashlib.sha256(path.read_bytes()).hexdigest() != expected:
            raise ValueError(f"rusty_v8 patch hash differs: {name}")
        run(source, "apply", str(path))
    verify(source)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--verify-only", action="store_true")
    args = parser.parse_args()
    source = args.source.resolve()
    verify(source) if args.verify_only else prepare(source)


if __name__ == "__main__":
    main()
