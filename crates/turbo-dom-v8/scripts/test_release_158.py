"""Offline contracts for the fail-closed source-only 158 release route."""
import io
import json
import tarfile
import tempfile
import unittest
import urllib.error
from pathlib import Path
from unittest import mock

import release_158 as release


class Release158Tests(unittest.TestCase):
    def setUp(self):
        self.pins = {"package": "turbo-dom-v8", "version": "158.0.0"}
        self.files = {"Cargo.toml": b'[package]\nname="turbo-dom-v8"\nversion="158.0.0"\nlinks="rusty_v8"\n',
                      "Cargo.toml.orig": b"original", "LICENSE": b"license", "build.rs": b"build",
                      "src/binding.cc": b"binding", "src/isolate.rs": b"isolate",
                      "src/function.rs": b"function"}

    def archive(self, changes=None, extra=None):
        files = dict(self.files)
        files.update(changes or {})
        if extra:
            files.update(extra)
        raw = io.BytesIO()
        with tarfile.open(fileobj=raw, mode="w:gz") as archive:
            for name, data in files.items():
                if data is None:
                    continue
                info = tarfile.TarInfo("turbo-dom-v8-158.0.0/" + name)
                info.size = len(data)
                archive.addfile(info, io.BytesIO(data))
        return raw.getvalue()

    def test_missing_matrix_reports_every_pair_without_cargo(self):
        with (mock.patch.object(release.generator, "verify_native_patches"),
              mock.patch.object(release.package, "prepare") as prepare):
            with self.assertRaises(release.ReleaseBlocked) as result:
                release.prepare(Path("out"), Path("crate"), Path("source"),
                                Path("missing"), "aarch64-apple-darwin", "default", self.pins)
        self.assertEqual(result.exception.receipt["code"], "SDK_MATRIX_INCOMPLETE")
        failures = result.exception.receipt["failures"]
        self.assertEqual({(item["target"], item["variant"]) for item in failures}, release.sdk_bundle.MATRIX)
        prepare.assert_not_called()

    def test_preflight_checks_each_bundle_even_after_failure(self):
        with (mock.patch.object(release.generator, "verify_native_patches"),
              mock.patch.object(release.sdk_bundle, "verify", side_effect=ValueError("wrong hash")) as verify):
            with self.assertRaises(release.ReleaseBlocked):
                release.preflight(Path("sdk"), self.pins)
        self.assertEqual(verify.call_count, 8)

    def test_exact_registry_source_comparison_ignores_only_generated_records(self):
        expected = self.archive(extra={"Cargo.lock": b"local", ".cargo_vcs_info.json": b"local"})
        actual = self.archive(extra={"Cargo.lock": b"registry", ".cargo_vcs_info.json": b"registry"})
        release.require_same_distribution(expected, actual, self.pins)
        for name in self.files:
            with self.subTest(name=name), self.assertRaises(release.ReleaseBlocked):
                release.require_same_distribution(expected, self.archive({name: None}), self.pins)
        with self.assertRaisesRegex(release.ReleaseBlocked, "differ"):
            release.require_same_distribution(expected, self.archive({"src/binding.cc": b"stock"}), self.pins)
        with self.assertRaises(release.ReleaseBlocked):
            release.require_same_distribution(expected, self.archive(extra={"extra.rs": b"extra"}), self.pins)

    def test_unsafe_registry_archive_is_rejected(self):
        with self.assertRaises(release.ReleaseBlocked):
            release.payload(self.archive(extra={"../escape": b"bad"}), self.pins)
        with self.assertRaises(release.ReleaseBlocked):
            release.payload(self.archive({"Cargo.toml": self.files["Cargo.toml"].replace(b"158.0.0", b"150.4.0")}), self.pins)

    def test_registry_api_404_only_establishes_absence(self):
        for status in (403, 404, 500):
            error = urllib.error.HTTPError("https://crates.io", status, "status", {}, io.BytesIO())
            with mock.patch.object(release.urllib.request, "urlopen", side_effect=error):
                if status == 404:
                    self.assertIsNone(release.published_archive(self.pins))
                else:
                    with self.assertRaises(urllib.error.HTTPError):
                        release.published_archive(self.pins)

    def test_registry_existing_version_denied_archive_is_fatal(self):
        metadata = mock.MagicMock()
        metadata.__enter__.return_value = io.StringIO(json.dumps({"version": {
            "crate": "turbo-dom-v8", "num": "158.0.0"}}))
        denied = urllib.error.HTTPError("archive", 403, "denied", {}, io.BytesIO())
        with mock.patch.object(release.urllib.request, "urlopen", side_effect=[metadata, denied]):
            with self.assertRaises(urllib.error.HTTPError):
                release.published_archive(self.pins)

    def test_prepare_requires_actual_package_verification(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory)
            pair = ("aarch64-apple-darwin", "default")
            with (mock.patch.object(release, "preflight", return_value={pair: Path("bundle")}),
                  mock.patch.object(release.package, "prepare", return_value={"cargoPackageVerified": True}) as prepare):
                receipt = release.prepare(output, Path("crate"), Path("source"), Path("sdk"), *pair, self.pins)
            self.assertEqual(prepare.call_args.args[-1], (Path("bundle"), *pair))
            self.assertFalse(receipt["releaseReady"])
            self.assertFalse(receipt["publicationRouteEnabled"])
            with (mock.patch.object(release, "preflight", return_value={pair: Path("bundle")}),
                  mock.patch.object(release.package, "prepare", return_value={"cargoPackageVerified": False})):
                with self.assertRaisesRegex(release.ReleaseBlocked, "verification"):
                    release.prepare(output, Path("crate"), Path("source"), Path("sdk"), *pair, self.pins)

    def test_no_publish_option_or_registry_access_in_preflight(self):
        with mock.patch.object(release, "published_archive") as network:
            with self.assertRaises(SystemExit):
                release.main(["--publish"])
            network.assert_not_called()

    def test_workflow_never_invokes_historical_150_publisher(self):
        workflow = (Path(__file__).resolve().parents[3] / ".github/workflows/publish.yml").read_text()
        self.assertNotIn("RUSTY_V8_VERSION: 150", workflow)
        self.assertNotIn("scripts/generate.py --download", workflow)
        self.assertNotIn("scripts/release.py --out", workflow)
        self.assertIn("publish_158.py registry-verify", workflow)
        self.assertIn("needs: v8-release-contracts", workflow)
        self.assertIn("publish_158.py publish --evidence-root", workflow)


if __name__ == "__main__":
    unittest.main()
