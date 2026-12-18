#!/usr/bin/env python3
"""Strict optional Promise payload assembly; never alters parser/CSS artifacts."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import struct

REPO = Path(__file__).resolve().parents[1]
PLAN = Path("native-promise/inventory.json")
TARGETS = ["linux-x64-gnu", "linux-arm64-gnu", "darwin-arm64", "win32-x64-msvc"]
SOURCE_FIELDS = {
    "sourceSha256": Path("native-promise/promise_host.cc"),
    "buildConfigSha256": Path("native-promise/binding.gyp"),
    "builderSha256": Path("scripts/build-promise-host.mjs"),
    "targetResolverSha256": Path("src/runtime/promise-host-target.mjs"),
    "inventorySha256": PLAN,
}
RECEIPT_FIELDS = {"available", "node", "v8", "nodeAbi", "target", "apiVersion", "pointerCompression", "sandbox", "binarySha256", "output", *SOURCE_FIELDS}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def unique_object(pairs):
    value = {}
    for key, item in pairs:
        if key in value:
            raise ValueError(f"duplicate JSON key: {key}")
        value[key] = item
    return value


def invalid_constant(value):
    raise ValueError(f"invalid JSON constant: {value}")


def read_json(path):
    return json.loads(path.read_text(encoding="utf8"), object_pairs_hook=unique_object, parse_constant=invalid_constant)


def check_plan_identity(plan):
    expected = {"schema": 1, "apiVersion": 1, "nodeVersion": "26.11.0", "nodeAbi": "147", "v8Version": "14.6.202.34-node.37", "pointerCompression": 0, "sandbox": 0}
    for key, value in expected.items():
        if type(plan.get(key)) is not type(value) or plan[key] != value:
            raise ValueError(f"unreviewed Promise inventory identity: {key}")


def read_plan(root):
    plan = read_json(root / PLAN)
    if not isinstance(plan, dict):
        raise ValueError("Promise inventory must be an object")
    check_plan_identity(plan)
    if plan.get("targets") != TARGETS or plan.get("unsupportedTargets") != ["linux-x64-musl", "darwin-x64"]:
        raise ValueError("incomplete or unreviewed Promise target inventory")
    return plan


def names(plan, targets):
    return {f"promise-host.node-v{plan['nodeAbi']}.{target}.{extension}" for target in targets for extension in ("node", "json")}


def regular(path):
    if path.is_symlink() or not path.is_file() or path.stat().st_size == 0:
        raise ValueError(f"missing, empty or non-regular Promise artifact: {path.name}")


def is_payload(path):
    return path.suffix in (".node", ".json") and path.name != "inventory.json"


def artifact_map(directory, recursive):
    paths = directory.rglob("*") if recursive else directory.iterdir()
    result = {}
    for path in paths:
        if path.is_symlink():
            raise ValueError(f"symlink in Promise artifacts: {path}")
        if not path.is_file():
            continue
        if not recursive and not is_payload(path):
            continue
        regular(path)
        if path.name in result:
            raise ValueError(f"duplicate Promise artifact: {path.name}")
        result[path.name] = path
    return result


def elf_machine(data, target):
    expected = 62 if target == "linux-x64-gnu" else 183
    return len(data) >= 64 and data[:7] == b"\x7fELF\x02\x01\x01" and struct.unpack_from("<HH", data, 16) == (3, expected)


def macho_machine(data):
    return len(data) >= 32 and struct.unpack_from("<II", data)[0:2] == (0xFEEDFACF, 0x0100000C) and struct.unpack_from("<I", data, 12)[0] == 8


def pe_machine(data):
    if len(data) < 64:
        return False
    offset = struct.unpack_from("<I", data, 60)[0]
    if len(data) < offset + 26:
        return False
    return data[:2] == b"MZ" and data[offset:offset+4] == b"PE\0\0" and struct.unpack_from("<H", data, offset + 4)[0] == 0x8664 and struct.unpack_from("<H", data, offset + 24)[0] == 0x20B and bool(struct.unpack_from("<H", data, offset + 22)[0] & 0x2000)


def check_machine(path, target):
    data = path.read_bytes()
    if target.startswith("linux-"):
        valid = elf_machine(data, target)
    elif target == "darwin-arm64":
        valid = macho_machine(data)
    else:
        valid = pe_machine(data)
    if not valid:
        raise ValueError(f"Promise binary machine mismatch: {target}")


def check_metadata(record, plan, target, binary):
    if not isinstance(record, dict) or set(record) != RECEIPT_FIELDS:
        raise ValueError("Promise receipt fields mismatch")
    expected = {"available": True, "node": "v" + plan["nodeVersion"], "nodeAbi": plan["nodeAbi"], "target": target, "apiVersion": plan["apiVersion"], "v8": plan["v8Version"], "pointerCompression": plan["pointerCompression"], "sandbox": plan["sandbox"]}
    for key, value in expected.items():
        if type(record[key]) is not type(value) or record[key] != value:
            raise ValueError(f"Promise receipt mismatch: {key}")
    if not isinstance(record["output"], str) or record["output"].replace("\\", "/").split("/")[-1] != binary.name:
        raise ValueError("Promise output identity mismatch")


def check_sources(root, record):
    for key, relative in SOURCE_FIELDS.items():
        if record[key] != digest(root / relative):
            raise ValueError(f"Promise source identity mismatch: {key}")


def check_receipt(root, plan, target, binary, receipt):
    record = read_json(receipt)
    check_metadata(record, plan, target, binary)
    check_sources(root, record)
    if record["binarySha256"] != digest(binary):
        raise ValueError("Promise binary hash mismatch")
    check_machine(binary, target)
    return record


def check_files(root, plan, files, targets):
    if set(files) != names(plan, targets):
        raise ValueError("Promise artifact inventory mismatch: missing, extra or wrong ABI/target")
    records = []
    for target in targets:
        stem = f"promise-host.node-v{plan['nodeAbi']}.{target}"
        records.append(check_receipt(root, plan, target, files[stem + ".node"], files[stem + ".json"]))
    return records


def check(root, target=None):
    plan = read_plan(root)
    if target is not None and target not in plan["targets"]:
        raise ValueError("unreviewed Promise target")
    targets = [target] if target else plan["targets"]
    records = check_files(root, plan, artifact_map(root / "native-promise", False), targets)
    return {"scope": "target:" + target if target else "complete inventory", "records": records}


def bundle(artifacts, root):
    plan = read_plan(root)
    files = artifact_map(artifacts, True)
    check_files(root, plan, files, plan["targets"])
    destination = root / "native-promise"
    if artifact_map(destination, False):
        raise ValueError("Promise package already has payloads; refusing replacement")
    for name in sorted(files):
        shutil.copyfile(files[name], destination / name)
    return check(root)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("plan", "check", "bundle"))
    parser.add_argument("--root", type=Path, default=REPO)
    parser.add_argument("--artifacts", type=Path)
    parser.add_argument("--target")
    args = parser.parse_args()
    if args.command == "plan":
        result = read_plan(args.root)
    elif args.command == "check":
        result = check(args.root, args.target)
    else:
        if args.artifacts is None or args.target is not None:
            parser.error("bundle requires --artifacts and always checks the complete inventory")
        result = bundle(args.artifacts, args.root)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
