#!/usr/bin/env python3
"""Produce a source-hashed, complete field diff between two Chrome JSON controls."""

import argparse
import hashlib
import json
from pathlib import Path


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def pointer(path, part):
    escaped = str(part).replace("~", "~0").replace("/", "~1")
    return f"{path}/{escaped}"


def differences(left, right, path=""):
    if type(left) is not type(right):
        return [{"path": path or "/", "old": left, "new": right}]
    if isinstance(left, dict):
        result = []
        for key in sorted(left.keys() | right.keys()):
            location = pointer(path, key)
            if key not in left:
                result.append({"path": location, "old_missing": True, "new": right[key]})
            elif key not in right:
                result.append({"path": location, "old": left[key], "new_missing": True})
            else:
                result.extend(differences(left[key], right[key], location))
        return result
    if isinstance(left, list):
        result = []
        if len(left) != len(right):
            result.append({"path": pointer(path, "length"), "old": len(left), "new": len(right)})
        for index in range(max(len(left), len(right))):
            location = pointer(path, index)
            if index >= len(left):
                result.append({"path": location, "old_missing": True, "new": right[index]})
            elif index >= len(right):
                result.append({"path": location, "old": left[index], "new_missing": True})
            else:
                result.extend(differences(left[index], right[index], location))
        return result
    return [] if left == right else [{"path": path or "/", "old": left, "new": right}]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("old", type=Path)
    parser.add_argument("new", type=Path)
    parser.add_argument("--ignore", action="append", default=[], help="Exact JSON pointer metadata field to omit")
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    old = json.loads(args.old.read_text())
    new = json.loads(args.new.read_text())
    changes = [item for item in differences(old, new) if item["path"] not in args.ignore]
    report = {
        "old": {"path": str(args.old), "sha256": digest(args.old)},
        "new": {"path": str(args.new), "sha256": digest(args.new)},
        "ignored_metadata_paths": args.ignore,
        "difference_count": len(changes),
        "differences": changes,
    }
    rendered = json.dumps(report, indent=2, ensure_ascii=False) + "\n"
    if args.out:
        args.out.write_text(rendered)
    else:
        print(rendered, end="")


if __name__ == "__main__":
    main()
