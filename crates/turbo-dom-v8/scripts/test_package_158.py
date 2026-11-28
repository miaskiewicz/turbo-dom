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
