#!/usr/bin/env python3
"""Structural guard tests. Header fixtures are not executable platform proof."""
import importlib.util
import json
from pathlib import Path
import shutil
import struct
import tempfile
import unittest

REPO = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("promise_artifacts", REPO / "scripts/promise-host-artifacts.py")
artifacts = importlib.util.module_from_spec(spec)
spec.loader.exec_module(artifacts)


def header(target):
    data = bytearray(128)
    if target.startswith("linux-"):
        data[:7] = b"\x7fELF\x02\x01\x01"
        struct.pack_into("<HH", data, 16, 3, 62 if target == "linux-x64-gnu" else 183)
    elif target == "darwin-arm64":
        struct.pack_into("<IIII", data, 0, 0xFEEDFACF, 0x0100000C, 0, 8)
    else:
        data[:2] = b"MZ"
        struct.pack_into("<I", data, 60, 64)
        data[64:68] = b"PE\0\0"
        struct.pack_into("<H", data, 68, 0x8664)
        struct.pack_into("<H", data, 86, 0x2000)
        struct.pack_into("<H", data, 88, 0x20B)
    return bytes(data) + b"STRUCTURAL TEST FIXTURE - NOT A NATIVE ADDON"


class InventoryTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="promise-inventory-test-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name) / "package"
        for relative in artifacts.SOURCE_FIELDS.values():
            target = self.root / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(REPO / relative, target)
        self.plan = artifacts.read_plan(self.root)
        self.input = Path(self.temp.name) / "inputs"
        self.input.mkdir()
        for target in self.plan["targets"]:
            self.write_pair(target)

    def write_pair(self, target):
        stem = f"promise-host.node-v147.{target}"
        binary = self.input / (stem + ".node")
        binary.write_bytes(header(target))
        receipt = {"available": True, "node": "v" + self.plan["nodeVersion"], "v8": self.plan["v8Version"], "nodeAbi": "147", "target": target, "apiVersion": 1, "pointerCompression": 0, "sandbox": 0, "binarySha256": artifacts.digest(binary), "output": str(binary)}
        receipt.update({key: artifacts.digest(self.root / path) for key, path in artifacts.SOURCE_FIELDS.items()})
        (self.input / (stem + ".json")).write_text(json.dumps(receipt))

    def receipt(self, target="darwin-arm64"):
        return self.input / f"promise-host.node-v147.{target}.json"

    def test_complete_structural_inventory_copies_only_optional_payloads(self):
        sentinel = self.root / "native-css/unchanged.txt"
        sentinel.parent.mkdir()
        sentinel.write_text("existing payload remains")
        result = artifacts.bundle(self.input, self.root)
        self.assertEqual(result["scope"], "complete inventory")
        self.assertEqual(len(result["records"]), 4)
        self.assertEqual(sentinel.read_text(), "existing payload remains")
        self.assertEqual(artifacts.names(self.plan, self.plan["targets"]), set(artifacts.artifact_map(self.root / "native-promise", False)))
        with self.assertRaisesRegex(ValueError, "refusing replacement"):
            artifacts.bundle(self.input, self.root)

    def test_missing_extra_duplicate_and_wrong_abi_refuse_before_copy(self):
        original = self.receipt().read_bytes()
        self.receipt().unlink()
        with self.assertRaisesRegex(ValueError, "inventory mismatch"):
            artifacts.bundle(self.input, self.root)
        self.receipt().write_bytes(original)
        extra = self.input / "promise-host.node-v108.darwin-arm64.node"
        extra.write_bytes(header("darwin-arm64"))
        with self.assertRaisesRegex(ValueError, "inventory mismatch"):
            artifacts.bundle(self.input, self.root)
        extra.unlink()
        nested = self.input / "duplicate"
        nested.mkdir()
        shutil.copyfile(self.receipt(), nested / self.receipt().name)
        with self.assertRaisesRegex(ValueError, "duplicate Promise artifact"):
            artifacts.bundle(self.input, self.root)
        self.assertFalse(any((self.root / "native-promise").glob("*.node")))

    def test_receipt_identity_and_source_hashes_are_not_advisory(self):
        path = self.receipt()
        original = json.loads(path.read_text())
        mutations = {"available": False, "node": "v22.23.3", "v8": "wrong", "nodeAbi": "127", "target": "linux-x64-gnu", "apiVersion": True, "pointerCompression": 1, "sandbox": 1, "binarySha256": "0" * 64, "output": "wrong.node", "sourceSha256": "0" * 64, "buildConfigSha256": "0" * 64, "builderSha256": "0" * 64, "targetResolverSha256": "0" * 64, "inventorySha256": "0" * 64}
        for key, value in mutations.items():
            with self.subTest(key=key):
                path.write_text(json.dumps({**original, key: value}))
                with self.assertRaises(ValueError):
                    artifacts.bundle(self.input, self.root)
        path.write_text(json.dumps({**original, "extra": True}))
        with self.assertRaisesRegex(ValueError, "fields mismatch"):
            artifacts.bundle(self.input, self.root)

    def test_binary_machine_and_content_hash_are_checked_separately(self):
        target = "darwin-arm64"
        binary = self.input / "promise-host.node-v147.darwin-arm64.node"
        binary.write_bytes(header("linux-x64-gnu"))
        receipt = json.loads(self.receipt().read_text())
        receipt["binarySha256"] = artifacts.digest(binary)
        self.receipt().write_text(json.dumps(receipt))
        with self.assertRaisesRegex(ValueError, "machine mismatch"):
            artifacts.bundle(self.input, self.root)
        for target in self.plan["targets"]:
            binary.write_bytes(b"not a binary")
            with self.subTest(target=target), self.assertRaisesRegex(ValueError, "machine mismatch"):
                artifacts.check_machine(binary, target)

    def test_symlinks_empty_files_and_ambiguous_json_are_rejected(self):
        path = self.receipt()
        if hasattr(path, "symlink_to"):
            link = self.input / "link.json"
            try:
                link.symlink_to(path)
            except OSError:
                pass  # Windows runners may lack symlink permission.
            else:
                with self.assertRaisesRegex(ValueError, "symlink"):
                    artifacts.artifact_map(self.input, True)
                link.unlink()
        path.write_text("")
        with self.assertRaisesRegex(ValueError, "empty"):
            artifacts.bundle(self.input, self.root)
        for body in ['{"x":1,"x":2}', '{"x":NaN}']:
            path.write_text(body)
            with self.assertRaises(ValueError):
                artifacts.read_json(path)

    def test_target_check_is_explicitly_partial_and_cannot_clear_full_inventory(self):
        for path in self.input.iterdir():
            if "darwin-arm64" in path.name:
                shutil.copyfile(path, self.root / "native-promise" / path.name)
        self.assertEqual(artifacts.check(self.root, "darwin-arm64")["scope"], "target:darwin-arm64")
        with self.assertRaisesRegex(ValueError, "inventory mismatch"):
            artifacts.check(self.root)
        with self.assertRaisesRegex(ValueError, "unreviewed Promise target"):
            artifacts.check(self.root, "linux-x64-musl")

    def test_plan_cannot_silently_admit_unsupported_abi_or_duplicate_target(self):
        path = self.root / artifacts.PLAN
        original = json.loads(path.read_text())
        for change in [{"pointerCompression": 1}, {"sandbox": 1}, {"pointerCompression": False}, {"sandbox": False}, {"schema": True}, {"nodeAbi": "127"}, {"nodeVersion": "22.23.3"}, {"apiVersion": True}, {"v8Version": "wrong"}, {"targets": ["darwin-arm64"]}, {"targets": ["darwin-arm64", "darwin-arm64"]}, {"targets": ["linux-x64-musl"]}, {"targets": []}]:
            path.write_text(json.dumps({**original, **change}))
            with self.assertRaises(ValueError):
                artifacts.read_plan(self.root)


if __name__ == "__main__":
    unittest.main()
