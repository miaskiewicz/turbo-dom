"""Synthetic offline evidence tests; no real SDK, compiler, network or acceptance."""
import copy
import hashlib
import io
import json
import tarfile
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import audit_release_158 as audit


class AuditTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.pins = {"package": "turbo-dom-v8", "version": "158.0.0", "v8": {"version": "15.8"},
                     "source": {"commit": "a" * 40, "sha256": self.file("upstream", b"source")["sha256"]},
                     "generated": {"tree_sha256": "b" * 64}}
        self.pin = {"archive_sha256": "c" * 64, "src_binding_sha256": "d" * 64}
        self.record = {"schema": 1, "releaseCommit": "e" * 40,
                       "pinsSha256": audit.sdk_bundle.digest(audit.generator.PINS_PATH),
                       "sourceArchive": self.file("upstream", b"source"),
                       "delivery": {"kind": "reviewed-local-transfer", "permanentDistributionEstablished": False},
                       "pairs": []}
        package = self.package()
        package_file = self.file("candidate.crate", package)
        fingerprint = audit.payload_digest(package, self.pins)
        for index, (target, variant) in enumerate(sorted(audit.sdk_bundle.MATRIX)):
            self.file(f"sdk{index}/sdk.json", b"synthetic")
            checks = {name: {"passed": True, "log": self.file(f"{index}-{name}.log", b"synthetic log"),
                             "archiveSha256": self.pin["archive_sha256"],
                             "bindingSha256": self.pin["src_binding_sha256"]} for name in audit.CHECKS}
            receipt = {"name": "turbo-dom-v8", "version": "158.0.0",
                       "sourceCommit": self.pins["source"]["commit"],
                       "sourceArchiveSha256": self.pins["source"]["sha256"],
                       "generatedTreeSha256": "b" * 64,
                       "archiveSha256": package_file["sha256"],
                       "verifiedTarget": target, "verifiedVariant": variant,
                       "cargoPackageVerified": True, "published": False}
            self.record["pairs"].append({"target": target, "variant": variant, "sdkBundle": f"sdk{index}",
                "provenance": {"repository": "miaskiewicz/turbo-dom", "workflow": "ci.yml",
                               "runId": "123", "job": f"original-{index}", "sourceCommit": "f" * 40,
                               "evidence": self.file(f"provenance{index}.json", b"original CI record")},
                "runtimeVersion": "15.8-rusty", "checks": checks,
                "package": package_file, "packagePayloadSha256": fingerprint,
                "packageReceipt": self.file(f"receipt{index}.json", json.dumps(receipt).encode())})
        self.verify = mock.patch.object(audit.sdk_bundle, "verify", return_value={})
        self.sdk_pin = mock.patch.object(audit.sdk_bundle, "sdk_pin", return_value=self.pin)
        patches = mock.patch.object(audit.generator, "verify_native_patches")
        patches.start()
        self.addCleanup(patches.stop)
        self.verify.start()
        self.sdk_pin.start()
        self.addCleanup(self.verify.stop)
        self.addCleanup(self.sdk_pin.stop)

    def file(self, name, raw):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(raw)
        return {"path": name, "sha256": hashlib.sha256(raw).hexdigest()}

    def package(self, suffix=b""):
        files = {"Cargo.toml": b'[package]\nname="turbo-dom-v8"\nversion="158.0.0"\nlinks="rusty_v8"\n' + suffix,
                 "Cargo.toml.orig": b"original", "LICENSE": b"license", "build.rs": b"build",
                 "src/binding.cc": b"binding", "src/isolate.rs": b"isolate", "src/function.rs": b"function"}
        raw = io.BytesIO()
        with tarfile.open(fileobj=raw, mode="w:gz") as archive:
            for name, content in files.items():
                entry = tarfile.TarInfo("turbo-dom-v8-158.0.0/" + name)
                entry.size = len(content)
                archive.addfile(entry, io.BytesIO(content))
        return raw.getvalue()

    def run_audit(self, record=None):
        path = self.root / "audit.json"
        path.write_text(json.dumps(self.record if record is None else record))
        return audit.audit(path, self.pins)

    def test_complete_evidence_keeps_publication_blocked(self):
        result = self.run_audit()
        self.assertTrue(result["reviewedEvidenceComplete"])
        self.assertEqual(result["verifiedPairs"], 8)
        for key in ("releaseReady", "published", "publicationRouteEnabled"):
            self.assertIs(result[key], False)
        self.assertIn("PERMANENT_DISTRIBUTION_UNREVIEWED", result["blockers"])

    def test_missing_duplicate_extra_and_unknown_variant(self):
        for change in (lambda x: x["pairs"].pop(),
                       lambda x: x["pairs"].append(copy.deepcopy(x["pairs"][0])),
                       lambda x: x["pairs"][0].update(target="x86_64-apple-darwin"),
                       lambda x: x["pairs"][0].update(variant="other")):
            record = copy.deepcopy(self.record)
            change(record)
            with self.subTest(change=change), self.assertRaises(ValueError):
                self.run_audit(record)

    def test_identity_and_candidate_promotion_rejected(self):
        changes = [lambda x: x.update(schema=True), lambda x: x.update(pinsSha256="wrong"),
                   lambda x: x.update(releaseCommit="short"),
                   lambda x: x["sourceArchive"].update(sha256="wrong"),
                   lambda x: x["delivery"].update(kind="ci-artifact"),
                   lambda x: x["delivery"].update(permanentDistributionEstablished=True),
                   lambda x: x["pairs"][0].update(runtimeAccepted=False),
                   lambda x: x["pairs"][0].update(runtimeVersion="150-rusty"),
                   lambda x: x["pairs"][0]["provenance"].update(sourceCommit="wrong"),
                   lambda x: x["pairs"][0]["provenance"].update(runId=""),
                   lambda x: x["pairs"][0]["provenance"].update(repository="another/repo")]
        for change in changes:
            record = copy.deepcopy(self.record)
            change(record)
            with self.subTest(change=change), self.assertRaises(ValueError):
                self.run_audit(record)

    def test_no_compile_only_or_wrong_sdk_receipts(self):
        for name in audit.CHECKS:
            for field, value in (("passed", False), ("archiveSha256", "wrong"), ("bindingSha256", "wrong")):
                record = copy.deepcopy(self.record)
                record["pairs"][0]["checks"][name][field] = value
                with self.subTest(name=name, field=field), self.assertRaises(ValueError):
                    self.run_audit(record)
        self.record["pairs"][0]["checks"].pop("extractedConsumerExec")
        with self.assertRaises(ValueError):
            self.run_audit()

    def test_tampered_log_receipt_or_bundle_rejected(self):
        log = self.record["pairs"][0]["checks"]["runtime"]["log"]
        (self.root / log["path"]).write_bytes(b"changed")
        with self.assertRaises(ValueError):
            self.run_audit()
        log.update(self.file(log["path"], b"restored"))
        receipt = self.record["pairs"][0]["packageReceipt"]
        parsed = json.loads((self.root / receipt["path"]).read_text())
        parsed["cargoPackageVerified"] = False
        receipt.update(self.file(receipt["path"], json.dumps(parsed).encode()))
        with self.assertRaises(ValueError):
            self.run_audit()
        with mock.patch.object(audit.sdk_bundle, "verify", side_effect=ValueError("wrong bundle")):
            with self.assertRaises(ValueError):
                self.run_audit()

    def test_portable_final_manifest_and_distribution_identity(self):
        for suffix in (b'[patch.crates-io]\nx={path="/tmp/x"}\n',
                       b'[dependencies]\nx={path="../x"}\n', b'[dependencies]\nx={git="https://example.invalid"}\n'):
            with self.subTest(suffix=suffix), self.assertRaises(ValueError):
                audit.portable_manifest_bytes(b'[package]\nname="x"\n' + suffix)
        self.record["pairs"][0]["packagePayloadSha256"] = "wrong"
        with self.assertRaises(ValueError):
            self.run_audit()

    def test_package_receipt_wrong_source_target_and_compile_status(self):
        for field, value in (("sourceCommit", "0" * 40), ("generatedTreeSha256", "wrong"),
                             ("verifiedVariant", "other"), ("archiveSha256", "wrong"),
                             ("cargoPackageVerified", False), ("published", True)):
            record = copy.deepcopy(self.record)
            receipt = record["pairs"][0]["packageReceipt"]
            parsed = json.loads((self.root / receipt["path"]).read_text())
            parsed[field] = value
            receipt.update(self.file("altered.json", json.dumps(parsed).encode()))
            with self.subTest(field=field), self.assertRaises(ValueError):
                self.run_audit(record)

    def test_different_valid_payloads_across_targets_are_rejected(self):
        item = self.record["pairs"][0]
        raw = self.package(b'description="changed"\n')
        item["package"] = self.file("other.crate", raw)
        item["packagePayloadSha256"] = audit.payload_digest(raw, self.pins)
        receipt = item["packageReceipt"]
        parsed = json.loads((self.root / receipt["path"]).read_text())
        parsed["archiveSha256"] = item["package"]["sha256"]
        receipt.update(self.file(receipt["path"], json.dumps(parsed).encode()))
        with self.assertRaisesRegex(ValueError, "different distribution"):
            self.run_audit()

    def test_release_entry_point_is_offline_and_always_blocked(self):
        evidence = self.root / "audit.json"
        evidence.write_text(json.dumps(self.record))
        with (mock.patch.object(audit.release.generator, "verify_native_patches"),
              mock.patch.object(audit.release, "published_archive") as network,
              mock.patch.object(audit, "audit", return_value={"releaseReady": False,
                   "published": False, "publicationRouteEnabled": False}),
              mock.patch("builtins.print")):
            self.assertEqual(audit.release.main(["audit-plan", "--evidence", str(evidence)]), 0)
            network.assert_not_called()
        workflow = (Path(__file__).resolve().parents[3] / ".github/workflows/publish.yml").read_text()
        self.assertIn("needs: v8-release-contracts", workflow)
        self.assertIn("publish_158.py registry-verify", workflow)
        self.assertNotIn("scripts/release.py --out", workflow)

    def test_unsafe_local_paths(self):
        for path in ("/tmp/x", "../x", "", "missing"):
            with self.subTest(path=path), self.assertRaises(ValueError):
                audit.local_file(self.root, path)
        (self.root / "linked").symlink_to(self.root / "upstream")
        with self.assertRaises(ValueError):
            audit.local_file(self.root, "linked")

    def test_cli_errors_stay_blocked_without_network_or_publish(self):
        path = self.root / "bad.json"
        path.write_text("{}")
        with mock.patch.object(audit.generator, "verify_native_patches"), mock.patch("builtins.print") as output:
            self.assertEqual(audit.main(["--evidence", str(path)]), 1)
        result = json.loads(output.call_args.args[0])
        self.assertFalse(result["releaseReady"])
        self.assertFalse(result["published"])
        with self.assertRaises(SystemExit):
            audit.main(["--publish"])


if __name__ == "__main__":
    unittest.main()
