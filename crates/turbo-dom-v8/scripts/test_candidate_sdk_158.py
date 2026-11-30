#!/usr/bin/env python3
import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

SPEC = importlib.util.spec_from_file_location("candidate", Path(__file__).with_name("candidate_sdk_158.py"))
SDK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(SDK)


class Candidate(unittest.TestCase):
    def test_exact_bytes_and_candidate_qualification(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            gn = root / "target/release/gn_out"
            gn.mkdir(parents=True)
            archive, binding = gn / "librusty_v8.a", gn / "src_binding.rs"
            archive.write_bytes(b"native archive")
            binding.write_bytes(b"matching bindings")
            (gn / "args.gn").write_text('target_cpu="arm64"')
            (gn.parent.parent / "native-toolchain-158.json").write_text('{"rust":"1.99.0"}')
            pins = root / "pins.json"
            pins.write_text('{"source":{"commit":"pinned"}}')
            expected = (SDK.digest(archive), SDK.digest(binding))
            result = SDK.create(root / "candidate", archive, binding, gn, pins, "repo-sha", "aarch64-unknown-linux-gnu", "default", expected)
            self.assertEqual(result["status"], "candidate")
            self.assertFalse(result["runtimeAcceptanceEstablished"])
            self.assertFalse(result["published"])
            self.assertEqual(result["sourceIdentity"]["source"]["commit"], "pinned")
            self.assertEqual(len(result["filesSha256"]), 5)
            self.assertEqual(json.loads((root / "candidate/candidate.json").read_text()), result)
            self.assertEqual((root / "candidate/librusty_v8.a").read_bytes(), archive.read_bytes())
            with self.assertRaisesRegex(ValueError, "must not exist"):
                SDK.create(root / "candidate", archive, binding, gn, pins, "repo", "target", "default", expected)
            archive.write_bytes(b"changed")
            with self.assertRaisesRegex(ValueError, "output hashes"):
                SDK.create(root / "wrong", archive, binding, gn, pins, "repo", "target", "default", expected)
            self.assertFalse((root / "wrong").exists())
            (gn / "args.gn").unlink()
            with self.assertRaisesRegex(ValueError, "candidate input"):
                SDK.create(root / "missing", archive, binding, gn, pins, "repo", "target", "default", expected)


if __name__ == "__main__":
    unittest.main()
