#!/usr/bin/env python3
"""Offline causal controls for validation-only reuse, not SDK runtime acceptance."""
import copy
from datetime import datetime, timezone
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

import reuse_candidate_sdk_158 as reuse
from sdk_bundle_158 import IDENTITY

NOW = datetime(2026, 11, 30, tzinfo=timezone.utc)


class Reuse(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.bundle = self.root / "candidate"
        self.bundle.mkdir()
        self.pins = {key: {"reviewed": key} for key in IDENTITY}
        for name, data in {"librusty_v8.a": b"archive", "src_binding.rs": b"bindings",
                           "args.gn": b'target_cpu="x64"',
                           "pins-158.json": json.dumps(self.pins).encode()}.items():
            (self.bundle / name).write_bytes(data)
        self.candidate = {"schema": 1, "status": "candidate", "published": False,
                          "runtimeAcceptanceEstablished": False, "repositoryCommit": "reviewed-source",
                          "target": "x86_64-unknown-linux-gnu", "variant": "default",
                          "sourceIdentity": self.pins,
                          "filesSha256": {p.name: reuse.digest(p) for p in self.bundle.iterdir()}}
        self.config = {"schema": 1, "repository": "miaskiewicz/turbo-dom", "runId": 42,
                       "expiresAt": "2026-12-14T00:00:00Z", "repositoryCommit": "reviewed-source",
                       "target": self.candidate["target"], "variants": {"default": {
                           "artifactId": 5, "archiveSha256": reuse.digest(self.bundle / "librusty_v8.a"),
                           "bindingSha256": reuse.digest(self.bundle / "src_binding.rs"),
                           "filesSha256": self.candidate["filesSha256"]}}}
        self.write_manifest()

    def write_manifest(self):
        (self.bundle / "candidate.json").write_text(json.dumps(self.candidate))
        self.config["variants"]["default"]["candidateSha256"] = reuse.digest(self.bundle / "candidate.json")

    def verify(self, **kwargs):
        return reuse.verify(self.bundle, self.config["target"], "default", self.pins,
                            self.config, now=kwargs.get("now", NOW))

    def test_restore_preserves_source_and_negative_policy_layout(self):
        result = reuse.restore(self.bundle, self.root / "gn_out", self.config["target"],
                               "default", self.pins, self.config, now=NOW)
        self.assertEqual(len(result), 4)
        self.assertTrue(result["RUSTY_V8_ARCHIVE"].endswith("gn_out/obj/librusty_v8.a"))
        receipt = json.loads((self.root / "gn_out/reviewed-candidate-restore.json").read_text())
        self.assertEqual(receipt["sourceRepositoryCommit"], "reviewed-source")
        self.assertEqual(receipt["candidate"], self.candidate)
        self.assertFalse(receipt["runtimeAcceptanceEstablished"])
        self.assertFalse(receipt["published"])
        self.assertFalse(receipt["containerZipVerified"])
        self.assertTrue(receipt["payloadFilesVerified"])
        self.assertEqual((self.root / "gn_out/args.gn").read_bytes(), (self.bundle / "args.gn").read_bytes())
        with self.assertRaisesRegex(ValueError, "already exists"):
            reuse.restore(self.bundle, self.root / "gn_out", self.config["target"], "default",
                          self.pins, self.config, now=NOW)

    def test_each_tampered_file_rejected(self):
        for name in reuse.INVENTORY:
            with self.subTest(name=name):
                path = self.bundle / name
                original = path.read_bytes()
                path.write_bytes(original + b"tampered")
                with self.assertRaises(ValueError):
                    self.verify()
                path.write_bytes(original)

    def test_self_rehashed_args_cannot_change_reviewed_inventory(self):
        (self.bundle / "args.gn").write_text("evil args")
        self.candidate["filesSha256"] = dict(self.candidate["filesSha256"])
        self.candidate["filesSha256"]["args.gn"] = reuse.digest(self.bundle / "args.gn")
        self.write_manifest()
        with self.assertRaisesRegex(ValueError, "reviewed inventory"):
            self.verify()

    def test_provenance_schema_and_qualification_rejected(self):
        for key, value in [("repositoryCommit", "current-not-original"), ("schema", 2),
                           ("status", "accepted"), ("target", "aarch64-unknown-linux-gnu"),
                           ("variant", "simdutf"), ("runtimeAcceptanceEstablished", True),
                           ("published", True)]:
            with self.subTest(key=key):
                original = self.candidate[key]
                self.candidate[key] = value
                self.write_manifest()
                with self.assertRaises(ValueError):
                    self.verify()
                self.candidate[key] = original
        self.write_manifest()

    def test_current_identity_change_rejected_but_nonidentity_sdk_metadata_allowed(self):
        self.pins = copy.deepcopy(self.pins)
        self.pins["sdk_unrelated"] = {"receipt": "later"}
        self.verify()
        self.pins["v8"]["reviewed"] = "changed"
        with self.assertRaisesRegex(ValueError, "identity"):
            self.verify()

    def test_expired_missing_extra_symlink_and_unreviewed_pair(self):
        with self.assertRaisesRegex(ValueError, "expired"):
            self.verify(now=datetime(2026, 12, 14, tzinfo=timezone.utc))
        for target, variant in [("aarch64-unknown-linux-gnu", "default"), (self.config["target"], "other")]:
            with self.assertRaisesRegex(ValueError, "not reviewed"):
                reuse.verify(self.bundle, target, variant, self.pins, self.config, NOW)
        path = self.bundle / "args.gn"
        original = path.read_bytes()
        path.unlink()
        with self.assertRaisesRegex(ValueError, "inventory"):
            self.verify()
        path.symlink_to(self.root / "missing")
        with self.assertRaisesRegex(ValueError, "regular"):
            self.verify()
        path.unlink()
        path.write_bytes(original)
        (self.bundle / "unexpected").write_text("extra")
        with self.assertRaisesRegex(ValueError, "inventory"):
            self.verify()

    def test_invalid_cli_emits_no_environment(self):
        result = subprocess.run([sys.executable, str(Path(reuse.__file__)), "--bundle", str(self.bundle),
                                 "--gn-out", str(self.root / "output"), "--target", self.config["target"],
                                 "--variant", "default"], env={"GITHUB_EVENT_NAME": "pull_request"},
                                text=True, capture_output=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(result.stdout, "")
        self.assertFalse((self.root / "output").exists())


class WorkflowDefaults(unittest.TestCase):
    def test_manual_only_and_all_gates_retained(self):
        root = Path(__file__).resolve().parents[3]
        workflow = (root / ".github/workflows/ci.yml").read_text()
        dispatch = workflow.split("  workflow_dispatch:\n", 1)[1].split("  workflow_call:", 1)[0]
        self.assertIn("type: boolean\n        default: false", dispatch)
        self.assertNotIn("reuse_reviewed", workflow.split("  workflow_call:", 1)[1].split("concurrency:", 1)[0])
        config = json.loads(reuse.CONFIG.read_text())
        self.assertEqual(config["runId"], 46354648489)
        self.assertEqual({entry["artifactId"] for entry in config["variants"].values()},
                         {15352635657, 15352670656})
        for step in ["Download reviewed Linux x64 SDK candidate (manual validation only)",
                     "Verify and restore reviewed candidate without relabeling provenance",
                     "Download reviewed default SDK candidate for manual coverage validation",
                     "Verify and restore reviewed coverage candidate"]:
            block = workflow.split("      - name: " + step + "\n", 1)[1].split("      - name:", 1)[0]
            self.assertIn("if: github.event_name == 'workflow_dispatch' && inputs.reuse_reviewed_linux_x64_sdk &&", block)
        for fragment in workflow.split("uses: actions/download-artifact@v4")[1:]:
            self.assertIn("run-id: 46354648489", fragment.split("      - name:", 1)[0])
            self.assertIn("artifact-ids:", fragment.split("      - name:", 1)[0])
        for step in ["Build patched Chrome 158 native SDK", "Preserve fresh SDK candidate bytes and provenance",
                     "Build patched Chrome 158 native SDK for browser-env coverage",
                     "Preserve coverage SDK candidate bytes and provenance"]:
            block = workflow.split("      - name: " + step + "\n", 1)[1].split("      - name:", 1)[0]
            self.assertIn("!(github.event_name == 'workflow_dispatch' && inputs.reuse_reviewed_linux_x64_sdk", block)
        for step in ["Reject missing and mismatched SDK artifacts", "tarpaulin ${{ matrix.label || matrix.crate }} (fail under ${{ matrix.floor }}%)"]:
            block = workflow.split("      - name: " + step + "\n", 1)[1].split("      - name:", 1)[0]
            self.assertNotIn("reuse_reviewed", block)
        self.assertNotIn("reuse_reviewed", (root / ".github/workflows/publish.yml").read_text())


if __name__ == "__main__":
    unittest.main()
