"""Synthetic byte controls for same-job CI execution, never SDK acceptance."""
import json
import os
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import ci_candidate_sdk_158 as candidate

ENV = {"GITHUB_ACTIONS": "true", "GITHUB_REPOSITORY": "miaskiewicz/turbo-dom",
       "GITHUB_SHA": "a" * 40, "GITHUB_RUN_ID": "12345", "GITHUB_JOB": "v8"}
PINS = {"package": "turbo-dom-v8", "version": "158.0.0", "source": {"commit": "b" * 40},
        "v8": {"version": "15.8.62.31"}, "patches": {"fork.patch": "c" * 64},
        "generated": {"tree_sha256": "d" * 64}}


class CandidateExecution(unittest.TestCase):
    def fixture(self, root, target="aarch64-unknown-linux-gnu", variant="default"):
        archive = "rusty_v8.lib" if target.endswith("windows-msvc") else "librusty_v8.a"
        for name in (archive, "src_binding.rs", "args.gn", "native-toolchain-158.json"):
            (root / name).write_bytes(("synthetic " + name).encode())
        (root / "pins-158.json").write_text(json.dumps(PINS))
        record = {"schema": 1, "status": "candidate", "runtimeAcceptanceEstablished": False,
                  "published": False, "repositoryCommit": ENV["GITHUB_SHA"], "target": target,
                  "variant": variant, "sourceIdentity": PINS,
                  "filesSha256": {path.name: candidate.sdk_bundle.digest(path) for path in root.iterdir()}}
        (root / "candidate.json").write_text(json.dumps(record))
        return record

    def test_exact_ci_source_pair_and_all_member_bytes_are_bound(self):
        for target in ("aarch64-unknown-linux-gnu", "x86_64-pc-windows-msvc"):
            with self.subTest(target=target), tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                original = self.fixture(root, target, "simdutf")
                with mock.patch.dict(os.environ, ENV, clear=True):
                    environment, proof = candidate.verify(root, target, "simdutf", PINS)
                self.assertEqual(proof["filesSha256"], original["filesSha256"])
                self.assertEqual(proof["sourceIdentity"], candidate.sdk_bundle.identity(PINS))
                self.assertEqual(proof["sourceCommit"], ENV["GITHUB_SHA"])
                self.assertEqual(proof["runId"], ENV["GITHUB_RUN_ID"])
                self.assertEqual(proof["manifestSha256"], candidate.sdk_bundle.digest(root / "candidate.json"))
                self.assertEqual(len(environment), 4)
                self.assertFalse(proof["runtimeAcceptanceEstablished"])
                self.assertFalse(proof["published"])

    def test_invalid_context_provenance_schema_source_and_bytes_fail_closed(self):
        cases = ("local", "foreign_repo", "missing_run", "old_commit", "wrong_pair", "promoted",
                 "published", "boolean_schema", "source", "changed_bytes", "extra_file", "symlink")
        for case in cases:
            with self.subTest(case=case), tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                record = self.fixture(root)
                env = ENV.copy()
                if case == "local": env.pop("GITHUB_ACTIONS")
                if case == "foreign_repo": env["GITHUB_REPOSITORY"] = "foreign/repo"
                if case == "missing_run": env.pop("GITHUB_RUN_ID")
                if case == "old_commit": record["repositoryCommit"] = "e" * 40
                if case == "wrong_pair": record["variant"] = "simdutf"
                if case == "promoted": record["runtimeAcceptanceEstablished"] = True
                if case == "published": record["published"] = True
                if case == "boolean_schema": record["schema"] = True
                if case == "source": record["sourceIdentity"] = {}
                if case == "changed_bytes": (root / "src_binding.rs").write_bytes(b"changed")
                if case == "extra_file": (root / "extra.txt").write_text("extra")
                if case == "symlink":
                    (root / "librusty_v8.a").unlink()
                    (root / "librusty_v8.a").symlink_to(root / "args.gn")
                (root / "candidate.json").write_text(json.dumps(record))
                with mock.patch.dict(os.environ, env, clear=True), self.assertRaises((ValueError, KeyError)):
                    candidate.verify(root, "aarch64-unknown-linux-gnu", "default", PINS)


if __name__ == "__main__":
    unittest.main()
