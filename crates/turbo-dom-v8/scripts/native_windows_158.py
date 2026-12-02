#!/usr/bin/env python3
"""Initialize and verify Windows tools using the pinned parent's Git identity."""
import argparse
import json
import subprocess
from pathlib import Path

from native_source_identity import require_clean_checkout

ROOT = Path(__file__).resolve().parents[1]
PINS = json.loads((ROOT / "pins-158.json").read_text())
TOOLS_PATH = "tools/win"
TOOLS_URL = "https://chromium.googlesource.com/chromium/src/tools/win"


def git(source, *args):
    return subprocess.check_output(
        ["git", "-C", str(source), *args], text=True
    ).strip()


def pinned_tools_commit(source):
    if git(source, "rev-parse", "HEAD") != PINS["source"]["commit"]:
        raise ValueError("rusty_v8 source commit differs from pin")
    entry = git(source, "ls-tree", "HEAD", "--", TOOLS_PATH).split()
    if len(entry) != 4 or entry[:2] != ["160000", "commit"] or entry[3] != TOOLS_PATH:
        raise ValueError("pinned parent has no Windows tools gitlink")
    # submodule update consumes the index, so it must match the pinned HEAD too.
    index = git(source, "ls-files", "--stage", "--", TOOLS_PATH).split()
    if index != ["160000", entry[2], "0", TOOLS_PATH]:
        raise ValueError("Windows tools index differs from pinned parent")
    return entry[2]


def verify(source):
    expected = pinned_tools_commit(source)
    tools = source / TOOLS_PATH
    if Path(git(tools, "rev-parse", "--show-toplevel")).resolve() != tools.resolve():
        raise ValueError("Windows tools is not an initialized Git checkout")
    if git(tools, "rev-parse", "HEAD") != expected:
        raise ValueError("Windows tools commit differs from pinned parent")
    require_clean_checkout(tools, "Windows tools")


def prepare(source):
    pinned_tools_commit(source)
    # --checkout overrides upstream's update=none. Use the reviewed official
    # mirror, not an inherited local URL, and let unavailable exact objects fail.
    subprocess.run([
        "git", "-c", "core.symlinks=true", "-c",
        f"submodule.{TOOLS_PATH}.url={TOOLS_URL}", "-C", str(source),
        "submodule", "update", "--init", "--checkout", "--", TOOLS_PATH,
    ], check=True)
    verify(source)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--verify-only", action="store_true")
    args = parser.parse_args()
    (verify if args.verify_only else prepare)(args.source.resolve())


if __name__ == "__main__":
    main()
