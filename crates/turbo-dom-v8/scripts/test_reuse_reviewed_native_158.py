"""Synthetic finite-artifact CI controls; no real SDK/runtime acceptance."""
import copy
import hashlib
import io
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest import mock
import zipfile

import reuse_reviewed_native_158 as native

ENV = {"GITHUB_ACTIONS": "true", "GITHUB_EVENT_NAME": "workflow_dispatch",
       "GITHUB_REPOSITORY": "miaskiewicz/turbo-dom", "GITHUB_SHA": "e" * 40,
       "GITHUB_RUN_ID": "999", "GITHUB_JOB": "v8"}
SOURCE = "a" * 40


class FiniteNativeReuse(unittest.TestCase):
    def fixture(self, target="x86_64-pc-windows-msvc"):
        core = {"package": "turbo-dom-v8", "version": "158.0.0", "source": {"commit": "b" * 40},
                "v8": {"version": "15.8.62.31"}, "patches": {}, "generated": {"tree_sha256": "c" * 64}}
        archive = "rusty_v8.lib" if target.endswith("windows-msvc") else "librusty_v8.a"
        files = {archive: b"synthetic native archive", "src_binding.rs": b"synthetic bindings",
                 "args.gn": b"synthetic args", "pins-158.json": json.dumps(core).encode()}
        if target.startswith("aarch64"): files["native-toolchain-158.json"] = b"synthetic native tool provenance"
        manifest = {"schema": 1, "status": "candidate", "runtimeAcceptanceEstablished": False,
                    "published": False, "repositoryCommit": SOURCE, "target": target, "variant": "default",
                    "sourceIdentity": core, "filesSha256": {name: hashlib.sha256(raw).hexdigest() for name, raw in files.items()}}
        files["candidate.json"] = json.dumps(manifest).encode()
        raw = io.BytesIO()
        with zipfile.ZipFile(raw, "w") as zipped:
            for name, data in files.items(): zipped.writestr(name, data)
        pin = {"target": target, "runtime_version": "15.8.62.31-rusty",
               "archive_sha256": hashlib.sha256(files[archive]).hexdigest(),
               "src_binding_sha256": hashlib.sha256(files["src_binding.rs"]).hexdigest(),
               "ci_repository_commit": SOURCE, "ci_run_id": 42, "ci_job_id": 17,
               "candidate_artifact_id": 5, "candidate_zip_sha256": hashlib.sha256(raw.getvalue()).hexdigest()}
        pins = dict(core, sdk_test=pin)
        metadata = {"id": 5, "name": f"sdk-candidate-{target}-default", "expired": False,
                    "expires_at": "2030-01-01T00:00:00Z", "workflow_run": {"id": 42, "head_sha": SOURCE}}
        job = {"run_id": 42, "head_sha": SOURCE, "status": "completed", "conclusion": "success",
               "name": f"v8 + browser-env ({target}, default)",
               "steps": [{"name": name, "status": "completed", "conclusion": "success"} for name in native.RUNTIME_STEPS]}
        return pins, metadata, job, raw.getvalue()

    def run_restore(self, root, target, records, environment=None):
        pins, metadata, job, raw = records
        calls = []
        def api(path, output=None):
            calls.append(path)
            if output is not None:
                output.write_bytes(raw)
            elif path.startswith("actions/jobs/"): return job
            else: return metadata
        with mock.patch.dict(os.environ, ENV if environment is None else environment, clear=True), mock.patch.object(native, "github", side_effect=api):
            env = native.restore(root / "download", root / "target/release/gn_out", target, "default", pins)
        return env, calls

    def test_exact_windows_and_arm_bytes_restore_without_source_build(self):
        for target in ("x86_64-pc-windows-msvc", "aarch64-unknown-linux-gnu"):
            with self.subTest(target=target), tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                env, calls = self.run_restore(root, target, self.fixture(target))
                self.assertEqual(len(env), 4)
                self.assertEqual(len(calls), 3)
                receipt = json.loads((root / "target/release/gn_out/reviewed-candidate-restore.json").read_text())
                self.assertEqual(receipt["sourceRepositoryCommit"], SOURCE)
                self.assertEqual(receipt["currentValidationSourceCommit"], ENV["GITHUB_SHA"])
                self.assertTrue(receipt["containerZipVerified"])
                self.assertTrue(receipt["activeSdkPinVerified"])
                self.assertFalse(receipt["runtimeAcceptanceEstablished"])
                self.assertFalse(receipt["published"])
                if target.startswith("aarch64"):
                    self.assertTrue((root / "target/native-toolchain-158.json").is_file())

    def test_expired_wrong_source_pair_failed_runtime_and_zip_tampering_fail(self):
        cases = ("expired", "old_expiry", "wrong_source", "wrong_artifact", "wrong_pair", "failed_runtime",
                 "wrong_runtime_source", "skipped_runtime", "missing_runtime", "changed_zip", "changed_sdk_pin", "missing_provenance", "local")
        for case in cases:
            with self.subTest(case=case), tempfile.TemporaryDirectory() as directory:
                pins, metadata, job, raw = copy.deepcopy(self.fixture())
                env = ENV.copy()
                if case == "expired": metadata["expired"] = True
                if case == "old_expiry": metadata["expires_at"] = "2000-01-01T00:00:00Z"
                if case == "wrong_source": metadata["workflow_run"]["head_sha"] = "f" * 40
                if case == "wrong_artifact": metadata["id"] = 6
                if case == "wrong_pair": job["name"] = "different target/variant"
                if case == "failed_runtime": job["conclusion"] = "failure"
                if case == "wrong_runtime_source": job["head_sha"] = "f" * 40
                if case == "skipped_runtime": job["steps"][0]["conclusion"] = "skipped"
                if case == "missing_runtime": job["steps"] = []
                if case == "changed_zip": raw += b"changed"
                if case == "changed_sdk_pin": pins["sdk_test"]["archive_sha256"] = "0" * 64
                if case == "missing_provenance": pins["sdk_test"].pop("candidate_artifact_id")
                if case == "local": env.pop("GITHUB_ACTIONS")
                with self.assertRaises((ValueError, KeyError)):
                    self.run_restore(Path(directory), "x86_64-pc-windows-msvc", (pins, metadata, job, raw), env)
                self.assertFalse((Path(directory) / "target/release/gn_out").exists())


if __name__ == "__main__":
    unittest.main()
