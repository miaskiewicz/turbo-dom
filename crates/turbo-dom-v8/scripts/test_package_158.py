"""Offline negative controls for local Chrome 158 packaging."""
import io
import tarfile
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import package_158 as package


class Package158Tests(unittest.TestCase):
    def setUp(self):
        self.pins = {"package": "turbo-dom-v8", "version": "158.0.0"}
        self.manifest = b'[package]\nname="turbo-dom-v8"\nversion="158.0.0"\nlinks="rusty_v8"\n'
        self.source = {"Cargo.toml": self.manifest, "LICENSE": b"MIT", "build.rs": b"build",
                       "src/binding.cc": b"patched shim", "src/isolate.rs": b"isolate",
                       "src/function.rs": b"function"}
        self.payload = dict(self.source)
        self.payload["Cargo.toml.orig"] = self.manifest
        self.names = list(self.payload)

    def write_archive(self, directory, changes=None, extra=None):
        path = Path(directory) / "candidate.crate"
        payload = dict(self.payload)
        payload.update(changes or {})
        with tarfile.open(path, "w:gz") as archive:
            for name, data in payload.items():
                if data is None:
                    continue
                item = tarfile.TarInfo("turbo-dom-v8-158.0.0/" + name)
                item.size = len(data)
                archive.addfile(item, io.BytesIO(data))
            if extra:
                item = tarfile.TarInfo(extra)
                item.size = 1
                archive.addfile(item, io.BytesIO(b"x"))
        return path

    def test_accepts_only_expected_patched_payload(self):
        with tempfile.TemporaryDirectory() as directory:
            package.checked_payload(self.write_archive(directory), self.names, self.source, self.pins)
            for changes in ({"src/binding.cc": b"stock"}, {"LICENSE": None},
                            {"Cargo.toml.orig": b"wrong"},
                            {"Cargo.toml": self.manifest.replace(b"158.0.0", b"150.0.0")}):
                with self.subTest(changes=changes), self.assertRaises(ValueError):
                    package.checked_payload(self.write_archive(directory, changes), self.names,
                                            self.source, self.pins)
            for extra in ("turbo-dom-v8-158.0.0/../escape", "different/file",
                          "turbo-dom-v8-158.0.0/LICENSE"):
                with self.subTest(extra=extra), self.assertRaises(ValueError):
                    package.checked_payload(self.write_archive(directory, extra=extra), self.names,
                                            self.source, self.pins)

    def test_windows_cargo_list_uses_native_separators_without_changing_archive_names(self):
        with tempfile.TemporaryDirectory() as directory:
            archive = self.write_archive(directory)
            windows_names = [name.replace("/", "\\") for name in self.names]
            self.assertEqual(package.checked_payload(archive, windows_names, self.source, self.pins), self.payload)
            for names in (windows_names + ["src/function.rs"], windows_names + ["../escape"],
                          windows_names + ["C:\\outside"], windows_names + ["/outside"]):
                with self.subTest(names=names), self.assertRaises(ValueError):
                    package.checked_payload(archive, names, self.source, self.pins)

    def test_no_publish_option_and_no_nested_output(self):
        with mock.patch.object(package, "prepare") as prepare:
            with self.assertRaises(SystemExit):
                package.main(["--out", "unused", "--publish"])
            prepare.assert_not_called()
        with tempfile.TemporaryDirectory() as directory:
            crate = Path(directory) / "crate"
            crate.mkdir()
            with self.assertRaisesRegex(ValueError, "outside"):
                package.prepare(crate / "out", crate, None)

    def test_verified_bundle_enables_real_cargo_verification(self):
        for variant in ("default", "simdutf"):
            with self.subTest(variant=variant), tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                crate = root / "crate"
                crate.mkdir()
                output = root / "out"
                commands = []
                sdk = (root / "bundle", "aarch64-apple-darwin", variant)
                def cargo(command, **kwargs):
                    commands.append((command, kwargs["env"]))
                    if "--list" in command:
                        kwargs["stdout"].write("Cargo.toml\n")
                    else:
                        path = output / "target/package/turbo-dom-v8-158.0.0.crate"
                        path.parent.mkdir(parents=True)
                        path.write_bytes(b"synthetic package")
                with (mock.patch.object(package.generator, "verify_native_patches"),
                      mock.patch.object(package.generator, "source_archive"),
                      mock.patch.object(package.generator, "generate", return_value={}),
                      mock.patch.object(package.generator, "files", return_value={}),
                      mock.patch.object(package.sdk_bundle, "verify", return_value={"RUSTY_V8_ARCHIVE": "verified"}),
                      mock.patch.object(package, "checked_payload", return_value={}),
                      mock.patch.object(package.subprocess, "run", side_effect=cargo),
                      mock.patch.dict(package.os.environ, {"DOCS_RS": "1", "DENO_TRYBUILD": "1",
                                                         "V8_FROM_SOURCE": "1", "PRINT_GN_ARGS": "1",
                                                         "RUSTY_V8_SKIP_DOWNLOAD": "1"})):
                    receipt = package.prepare(output, crate, None, sdk)
                command, env = commands[1]
                self.assertNotIn("--no-verify", command)
                self.assertIn("--target", command)
                self.assertEqual("--features" in command, variant == "simdutf")
                self.assertEqual(env["RUSTY_V8_ARCHIVE"], "verified")
                for key in ("DOCS_RS", "DENO_TRYBUILD", "V8_FROM_SOURCE", "PRINT_GN_ARGS",
                            "RUSTY_V8_SKIP_DOWNLOAD"):
                    self.assertNotIn(key, env)
                self.assertTrue(receipt["cargoPackageVerified"])
                self.assertFalse(receipt["nativeSdkValidated"])
                self.assertFalse(receipt["published"])

    def test_ci_candidate_package_verifies_and_revalidates_without_promoting_pins(self):
        import ci_candidate_sdk_158
        for changed in (False, True):
            with self.subTest(changed=changed), tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                crate = root / "crate"
                crate.mkdir()
                output = root / "out"
                sdk = (root / "candidate", "aarch64-unknown-linux-gnu", "simdutf")
                env = {"RUSTY_V8_ARCHIVE": "verified", "RUSTY_V8_ARCHIVE_SHA256": "archive",
                       "RUSTY_V8_SRC_BINDING_PATH": "binding", "RUSTY_V8_SRC_BINDING_SHA256": "binding-hash"}
                proof = {"filesSha256": {"librusty_v8.a": "archive"}, "runtimeAcceptanceEstablished": False}
                after = dict(proof, changed=True) if changed else proof
                commands = []
                def cargo(command, **kwargs):
                    commands.append(command)
                    if "--list" in command: kwargs["stdout"].write("Cargo.toml\n")
                    else:
                        path = output / "target/package/turbo-dom-v8-158.0.0.crate"
                        path.parent.mkdir(parents=True)
                        path.write_bytes(b"synthetic package")
                with (mock.patch.object(package.generator, "verify_native_patches"),
                      mock.patch.object(package.generator, "source_archive"),
                      mock.patch.object(package.generator, "generate", return_value={}),
                      mock.patch.object(package.generator, "files", return_value={}),
                      mock.patch.object(ci_candidate_sdk_158, "verify", side_effect=[(env, proof), (env, after)]),
                      mock.patch.object(package.sdk_bundle, "verify") as reviewed,
                      mock.patch.object(package, "checked_payload", return_value={}),
                      mock.patch.object(package.subprocess, "run", side_effect=cargo)):
                    if changed:
                        with self.assertRaisesRegex(ValueError, "changed during"):
                            package.prepare(output, crate, None, ci_candidate=sdk)
                        self.assertFalse((output / "receipt.json").exists())
                        continue
                    receipt = package.prepare(output, crate, None, ci_candidate=sdk)
                reviewed.assert_not_called()
                self.assertNotIn("--no-verify", commands[1])
                self.assertIn("--target", commands[1])
                self.assertIn("--features", commands[1])
                self.assertTrue(receipt["cargoPackageVerified"])
                self.assertFalse(receipt["nativeSdkValidated"])
                self.assertFalse(receipt["sdkCandidatePromotedToReviewedPin"])
                self.assertFalse(receipt["published"])

    def test_sdk_cli_requires_complete_identity(self):
        for arguments in (["--sdk-bundle", "bundle"], ["--target", "target"],
                          ["--variant", "simdutf"]):
            with self.subTest(arguments=arguments), mock.patch.object(package, "prepare") as prepare:
                with self.assertRaises(SystemExit):
                    package.main(["--out", "unused", *arguments])
                prepare.assert_not_called()

    def test_source_drift_fails_before_output_or_cargo(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            output = root / "out"
            crate = root / "crate"
            crate.mkdir()
            with (mock.patch.object(package.generator, "verify_native_patches"),
                  mock.patch.object(package.generator, "source_archive"),
                  mock.patch.object(package.generator, "generate", return_value={"src/a.rs": b"reviewed"}),
                  mock.patch.object(package.generator, "files", return_value={"src/a.rs": b"changed"}),
                  mock.patch.object(package.subprocess, "run") as cargo):
                with self.assertRaisesRegex(ValueError, "differs"):
                    package.prepare(output, crate, None)
                cargo.assert_not_called()
                self.assertFalse(output.exists())


if __name__ == "__main__":
    unittest.main()
