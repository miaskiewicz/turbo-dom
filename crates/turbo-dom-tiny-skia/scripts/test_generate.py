"""Lightweight offline source-preparation controls; no candidate acceptance claim."""
import copy
import importlib.util
import io
import json
import tarfile
import tempfile
import tomllib
import unittest
from pathlib import Path
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("generate", Path(__file__).with_name("generate.py"))
g = importlib.util.module_from_spec(spec)
spec.loader.exec_module(g)


class GeneratorTests(unittest.TestCase):
    def setUp(self):
        self.pins = g.load_pins()

    def test_pending_review_cannot_generate_or_download(self):
        self.pins["review"]["status"] = "pending"
        with patch.object(g, "load_pins", return_value=self.pins), patch.object(g, "archive_bytes") as archive:
            with self.assertRaisesRegex(g.GenerationError, "review is pending"):
                g.generate(True)
            archive.assert_not_called()

    def test_review_requires_real_patch_and_tree_digests(self):
        self.pins["review"] = {"status": "accepted", "patches": [{"file": "candidate.patch", "sha256": None}]}
        with self.assertRaisesRegex(g.GenerationError, "SHA-256 pins"):
            g.reviewed(self.pins)
        self.pins["generated"]["tree_sha256"] = "a" * 64
        self.pins["review"]["patches"][0]["sha256"] = "b" * 64
        with self.assertRaisesRegex(g.GenerationError, "patch identity"):
            g.reviewed(self.pins)

    def test_derivative_version_is_independent_and_library_stays_tiny_skia(self):
        text = ('[package]\nname = "tiny-skia"\nversion = "0.11.4"\n'
                'description = "A tiny Skia subset ported to Rust."\n'
                'documentation = "https://docs.rs/tiny-skia/"\n'
                'repository = "https://github.com/RazrFalcon/tiny-skia"\n'
                'license = "BSD-3-Clause"\n[features]\ndefault = ["std"]\nstd = []\n')
        manifest = tomllib.loads(g.manifest(text, self.pins))
        self.assertEqual(manifest["package"]["name"], "turbo-dom-tiny-skia")
        self.assertEqual(manifest["package"]["version"], "0.11.4")
        self.assertEqual(manifest["package"]["license"], "BSD-3-Clause")
        self.assertEqual(manifest["lib"]["name"], "tiny_skia")
        self.assertEqual(manifest["features"], {"default": ["std"], "std": []})
        self.assertEqual(manifest["workspace"], {})

    def test_generation_metadata_never_uses_platform_text_newlines(self):
        with tempfile.TemporaryDirectory() as directory:
            root = g.extract(g.archive_bytes(self.pins, False), self.pins, directory)
            with patch.object(Path, "write_text", side_effect=AssertionError("platform text newline translation")):
                g.transform(root, self.pins)
            self.assertEqual(g.tree_sha256(root), self.pins["generated"]["tree_sha256"])
            for name in ("Cargo.toml", "TURBO-DOM-DERIVATIVE.md"):
                self.assertNotIn(b"\r\n", (root / name).read_bytes())

    def test_manifest_drift_fails(self):
        with self.assertRaises(g.GenerationError):
            g.manifest('[package]\nname = "other"\n', self.pins)

    def test_archive_checksum_rejects_other_bytes(self):
        with self.assertRaisesRegex(g.GenerationError, "archive sha256"):
            g.verified(b"not the reviewed upstream", self.pins)

    def test_extraction_rejects_escape_and_links(self):
        for name, kind in [("tiny-skia-0.11.4/../escape", tarfile.REGTYPE),
                           ("tiny-skia-0.11.4/link", tarfile.SYMTYPE),
                           ("other/Cargo.toml", tarfile.REGTYPE)]:
            with self.subTest(name=name), tempfile.TemporaryDirectory() as directory:
                body = io.BytesIO()
                with tarfile.open(fileobj=body, mode="w:gz") as archive:
                    member = tarfile.TarInfo(name)
                    member.type = kind
                    member.linkname = "outside"
                    archive.addfile(member)
                with self.assertRaises(g.GenerationError):
                    g.extract(body.getvalue(), self.pins, directory)

    def test_tree_digest_is_independent_of_host_path_order(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for name in ("LICENSE", "Cargo.toml", "alpha.rs", "Zebra.rs"):
                (root / name).write_bytes(name.encode())
            canonical = g.tree_sha256(root)
            windows_order = lambda left, right: str(left).lower() < str(right).lower()
            with patch.object(Path, "__lt__", windows_order):
                self.assertEqual(g.tree_sha256(root), canonical)

    def test_tree_digest_covers_notices_and_paths(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "LICENSE").write_text("BSD")
            initial = g.tree_sha256(root)
            (root / "LICENSE").write_text("changed")
            self.assertNotEqual(initial, g.tree_sha256(root))
            (root / "LICENSE").write_text("BSD")
            (root / "LICENSE").rename(root / "NOTICE")
            self.assertNotEqual(initial, g.tree_sha256(root))

    def test_installed_source_rejects_missing_tampered_added_or_linked_files(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory) / "installed"
            with self.assertRaisesRegex(g.GenerationError, "missing or linked"):
                g.verify_installed(root, self.pins)
            root.mkdir()
            source = root / "lib.rs"
            source.write_text("reviewed source")
            pins = copy.deepcopy(self.pins)
            pins["generated"]["tree_sha256"] = g.tree_sha256(root)
            g.verify_installed(root, pins)
            for change in ("tamper", "extra", "missing", "symlink"):
                with self.subTest(change=change):
                    source.write_text("reviewed source")
                    if change == "tamper":
                        source.write_text("other source")
                    elif change == "extra":
                        (root / "extra.rs").write_text("extra")
                    elif change == "missing":
                        source.unlink()
                    else:
                        source.unlink()
                        source.symlink_to(Path(directory) / "outside")
                    with self.assertRaises(g.GenerationError):
                        g.verify_installed(root, pins)
                    source.unlink(missing_ok=True)
                    (root / "extra.rs").unlink(missing_ok=True)
            source.write_text("reviewed source")
            (root / "Cargo.lock").write_text("local build lock")
            (root / "target").mkdir()
            (root / "target/object").write_bytes(b"local build")
            g.verify_installed(root, pins)

    def test_check_checks_the_installed_output_after_reproduction(self):
        with tempfile.TemporaryDirectory() as directory:
            work = Path(directory) / "work"
            work.mkdir()
            root = work / "generated"
            root.mkdir()
            (root / "lib.rs").write_text("reviewed")
            pins = copy.deepcopy(self.pins)
            pins["generated"]["tree_sha256"] = g.tree_sha256(root)
            with patch.object(g, "generate", return_value=(pins, work, root)):
                with self.assertRaisesRegex(g.GenerationError, "missing or linked"):
                    g.main(["--check", "--output", str(Path(directory) / "missing")])

    def test_compact_and_filtered_reviewed_files_match_generated_source(self):
        compact = json.loads((g.CRATE / "tests/compact_source/SOURCE-FREEZE.json").read_text())
        filtered = json.loads((g.CRATE / "tests/filtered_source/SOURCE-FREEZE.json").read_text())
        self.assertEqual(self.pins["review"]["patches"][3], {
            "file": "compact-source.patch", "sha256": compact["patchSha256"]})
        self.assertEqual(self.pins["review"]["patches"][4], {
            "file": "filtered-source.patch", "sha256": filtered["patchSha256"]})
        receipt_path = g.CRATE / "tests/filtered_source/FINAL-RECEIPT.json"
        self.assertEqual(g.sha256(receipt_path.read_bytes()),
                         "2e1fb5f41531e40179514bb99a3b2041d3ed8eb172d2cd48da88d255ac3b6ecd")
        for item in json.loads(receipt_path.read_text())["testSources"]:
            path = g.CRATE / "tests/compact_source" / Path(item["path"]).name
            self.assertEqual(g.sha256(path.read_bytes()), item["sha256"], str(path))
        # Prove the unchanged four-patch intermediate as well as the final source.
        with tempfile.TemporaryDirectory() as directory:
            root = g.extract(g.archive_bytes(self.pins, False), self.pins, directory)
            original = copy.deepcopy(self.pins)
            original["review"]["patches"] = original["review"]["patches"][:4]
            g.transform(root, original)
            for item in compact["files"]:
                self.assertEqual(g.sha256((root / item["path"]).read_bytes()), item["sha256"], item["path"])
        # The historical filtered-source receipt describes exactly five patches.
        # Keep proving those bytes, independently of the additive sparse patch.
        with tempfile.TemporaryDirectory() as directory:
            root = g.extract(g.archive_bytes(self.pins, False), self.pins, directory)
            original = copy.deepcopy(self.pins)
            original["review"]["patches"] = original["review"]["patches"][:5]
            g.transform(root, original)
            for item in filtered["files"]:
                self.assertEqual(g.sha256((root / item["path"]).read_bytes()), item["sha256"], item["path"])
        pins, work, root = g.generate(False)
        try:
            self.assertEqual(g.tree_sha256(root), pins["generated"]["tree_sha256"])
        finally:
            __import__("shutil").rmtree(work)

    def test_verified_cached_upstream_manifest_and_notices(self):
        candidates = sorted(g.CARGO_CACHE.glob("*/tiny-skia-0.11.4.crate"))
        if not candidates:
            self.skipTest("pinned archive absent; synthetic controls still ran")
        data = g.verified(candidates[0].read_bytes(), self.pins)
        with tempfile.TemporaryDirectory() as directory:
            root = g.extract(data, self.pins, directory)
            license_bytes = (root / "LICENSE").read_bytes()
            upstream = tomllib.loads((root / "Cargo.toml").read_text())
            candidate = copy.deepcopy(self.pins)
            g.transform(root, candidate)
            output = tomllib.loads((root / "Cargo.toml").read_text())
            self.assertEqual(output["dependencies"], upstream["dependencies"])
            features = dict(output["features"])
            self.assertEqual(features.pop("window-prototype-stats"), [])
            self.assertEqual(features, upstream["features"])
            self.assertEqual(g.tree_sha256(root), candidate["generated"]["tree_sha256"])
            self.assertEqual((root / "LICENSE").read_bytes(), license_bytes)
            self.assertTrue((root / "TURBO-DOM-DERIVATIVE.md").is_file())
            self.assertFalse((root / "Cargo.toml.orig").exists())


if __name__ == "__main__":
    unittest.main()
