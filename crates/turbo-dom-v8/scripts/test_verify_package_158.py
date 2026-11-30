"""Offline controls for reproducible extracted-package native acceptance."""
import io
import json
import tarfile
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import verify_package_158 as verify


class ExtractedPackage(unittest.TestCase):
    def archive(self, output, changed=False):
        files = {"Cargo.toml": b'[package]\nname="turbo-dom-v8"\nversion="158.0.0"\nlinks="rusty_v8"\n',
                 "Cargo.toml.orig": b"original manifest", "LICENSE": b"MIT", "build.rs": b"build",
                 "src/binding.cc": b"patched", "src/isolate.rs": b"isolate", "src/function.rs": b"function",
                 "README.md": b"changed" if changed else b"reviewed"}
        with tarfile.open(output, "w:gz") as archive:
            for name, data in files.items():
                info = tarfile.TarInfo("turbo-dom-v8-158.0.0/" + name)
                info.size = len(data)
                archive.addfile(info, io.BytesIO(data))
        return output

    def test_reproduced_bytes_then_actual_extracted_contract_command(self):
        for changed in (False, True):
            with self.subTest(changed=changed), tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                candidate = self.archive(root / "candidate.crate", changed)
                pins_file = root / "pins.json"
                pins_file.write_text(json.dumps({"package": "turbo-dom-v8", "version": "158.0.0",
                                                "generated": {"tree_sha256": "tree"}}))
                env = {"RUSTY_V8_ARCHIVE_SHA256": "archive", "RUSTY_V8_SRC_BINDING_SHA256": "binding"}
                def prepare(output, generated, archive):
                    expected = output / "target/package/turbo-dom-v8-158.0.0.crate"
                    expected.parent.mkdir(parents=True)
                    self.archive(expected)
                    return {"archiveSha256": "reference"}
                with (mock.patch.object(verify.generator, "PINS_PATH", pins_file),
                      mock.patch.object(verify.generator, "verify_native_patches"),
                      mock.patch.object(verify.generator, "source_archive", return_value=root / "source.tar.gz"),
                      mock.patch.object(verify.generator, "generate"),
                      mock.patch.object(verify.package, "prepare", side_effect=prepare),
                      mock.patch.object(verify.sdk_bundle, "verify", return_value=env),
                      mock.patch.object(verify.subprocess, "run") as run,
                      mock.patch.dict(verify.os.environ, {key: "1" for key in verify.BYPASSES})):
                    if changed:
                        with self.assertRaisesRegex(verify.release.ReleaseBlocked, "differ"):
                            verify.verify(candidate, root / "source.tar.gz", root / "sdk", "aarch64-apple-darwin", "default", root / "out")
                        run.assert_not_called()
                        self.assertFalse((root / "out").exists())
                        continue
                    result = verify.verify(candidate, root / "source.tar.gz", root / "sdk", "aarch64-apple-darwin", "simdutf", root / "out")
                command = run.call_args.args[0]
                self.assertEqual(command[0:2], ["cargo", "test"])
                self.assertIn(str(root / "out/extracted/Cargo.toml"), command)
                self.assertIn("--offline", command)
                self.assertEqual(command[command.index("--features") + 1], "simdutf")
                self.assertEqual(command.count("--test"), 4)
                self.assertNotIn("--no-verify", command)
                self.assertTrue(all(key not in run.call_args.kwargs["env"] for key in verify.BYPASSES))
                self.assertTrue(result["extractedContractsExecuted"])
                for key in ("published", "releaseReady", "publicationRouteEnabled"):
                    self.assertFalse(result[key])

    def test_ci_candidate_receipt_binds_package_execution_and_rejects_candidate_changes(self):
        import ci_candidate_sdk_158
        for changed in (False, True):
            with self.subTest(changed=changed), tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                candidate = self.archive(root / "candidate.crate")
                pins_file = root / "pins.json"
                pins_file.write_text(json.dumps({"package": "turbo-dom-v8", "version": "158.0.0",
                                                "generated": {"tree_sha256": "tree"}}))
                env = {"RUSTY_V8_ARCHIVE_SHA256": "archive", "RUSTY_V8_SRC_BINDING_SHA256": "binding"}
                proof = {"filesSha256": {"librusty_v8.a": "archive"}, "sourceIdentity": {"patches": {}},
                         "target": "aarch64-unknown-linux-gnu", "variant": "default"}
                after = dict(proof, changed=True) if changed else proof
                def prepare(output, generated, archive, **kwargs):
                    self.assertEqual(kwargs["ci_candidate"], (root / "sdk", "aarch64-unknown-linux-gnu", "default"))
                    expected = output / "target/package/turbo-dom-v8-158.0.0.crate"
                    expected.parent.mkdir(parents=True)
                    self.archive(expected)
                    (output / "package.log").write_text("synthetic Cargo verification log")
                    (output / "receipt.json").write_text('{"cargoPackageVerified":true}')
                    return {"archiveSha256": "reference", "cargoPackageVerified": True}
                with (mock.patch.object(verify.generator, "PINS_PATH", pins_file),
                      mock.patch.object(verify.generator, "verify_native_patches"),
                      mock.patch.object(verify.generator, "source_archive", return_value=root / "source.tar.gz"),
                      mock.patch.object(verify.generator, "generate"),
                      mock.patch.object(verify.package, "prepare", side_effect=prepare),
                      mock.patch.object(ci_candidate_sdk_158, "verify", side_effect=[(env, proof), (env, after)]),
                      mock.patch.object(verify.subprocess, "run") as run):
                    if changed:
                        with self.assertRaisesRegex(ValueError, "changed during"):
                            verify.verify(candidate, root / "source.tar.gz", root / "sdk", "aarch64-unknown-linux-gnu", "default", root / "out", ci_candidate=True)
                        self.assertFalse((root / "out/receipt.json").exists())
                        continue
                    receipt = verify.verify(candidate, root / "source.tar.gz", root / "sdk", "aarch64-unknown-linux-gnu", "default", root / "out", ci_candidate=True)
                self.assertTrue(run.called)
                self.assertTrue(receipt["referenceCargoPackageVerified"])
                self.assertTrue(receipt["extractedContractsExecuted"])
                self.assertEqual(receipt["sdkCandidateProof"], proof)
                self.assertFalse(receipt["sdkCandidatePromotedToReviewedPin"])
                self.assertFalse(receipt["releaseReady"])
                self.assertFalse(receipt["published"])

    def test_no_existing_output_or_upload_option(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            with self.assertRaisesRegex(ValueError, "must not exist"):
                verify.verify(root, root, root, "target", "default", root)
        with self.assertRaises(SystemExit):
            verify.main(["--publish"])


if __name__ == "__main__":
    unittest.main()
