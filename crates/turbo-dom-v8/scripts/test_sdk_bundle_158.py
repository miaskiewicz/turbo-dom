"""Offline controls for portable SDK identity; synthetic bytes are never SDK evidence."""
import copy
import hashlib
import json
import tempfile
import unittest
from pathlib import Path

import sdk_bundle_158 as sdk


class BundleTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.archive = self.root / "input.a"
        self.binding = self.root / "input.rs"
        self.archive.write_bytes(b"synthetic archive")
        self.binding.write_bytes(b"synthetic binding")
        self.target = "aarch64-apple-darwin"
        self.pins = {key: {} for key in sdk.IDENTITY}
        self.pins.update(package="turbo-dom-v8", version="158.0.0", v8={"version": "15.8.62.31"})
        self.pins["sdk_mac_arm64"] = {"target": self.target,
            "runtime_version": "15.8.62.31-rusty",
            "archive_sha256": hashlib.sha256(self.archive.read_bytes()).hexdigest(),
            "src_binding_sha256": hashlib.sha256(self.binding.read_bytes()).hexdigest()}
        self.bundle = self.root / "portable"

    def create(self):
        return sdk.create(self.bundle, self.archive, self.binding, self.target, "default", self.pins)

    def test_portable_after_original_inputs_removed(self):
        self.create()
        self.archive.unlink()
        self.binding.unlink()
        env = sdk.verify(self.bundle, self.target, "default", self.pins)
        self.assertEqual(Path(env["RUSTY_V8_ARCHIVE"]).read_bytes(), b"synthetic archive")
        with self.assertRaisesRegex(ValueError, "must not exist"):
            sdk.create(self.bundle, self.bundle / "librusty_v8.a", self.bundle / "src_binding.rs",
                       self.target, "default", self.pins)

    def test_rejects_relabel_tamper_unknown_and_extra(self):
        self.create()
        for target, variant in ((self.target, "simdutf"), ("x86_64-unknown-linux-gnu", "default"),
                                ("wrong", "default")):
            with self.subTest(target=target, variant=variant), self.assertRaises(ValueError):
                sdk.verify(self.bundle, target, variant, self.pins)
        manifest_path = self.bundle / "sdk.json"
        original = manifest_path.read_text()
        for key in ("target", "identity", "archive", "bindingSha256"):
            changed = json.loads(original)
            changed[key] = "wrong"
            manifest_path.write_text(json.dumps(changed))
            with self.subTest(key=key), self.assertRaises(ValueError):
                sdk.verify(self.bundle, self.target, "default", self.pins)
        manifest_path.write_text(original)
        (self.bundle / "extra").write_bytes(b"x")
        with self.assertRaisesRegex(ValueError, "inventory"):
            sdk.verify(self.bundle, self.target, "default", self.pins)
        (self.bundle / "extra").unlink()
        (self.bundle / "librusty_v8.a").write_bytes(b"150 archive")
        with self.assertRaisesRegex(ValueError, "digest"):
            sdk.verify(self.bundle, self.target, "default", self.pins)

    def test_matrix_does_not_claim_incomplete_platforms(self):
        self.create()
        with self.assertRaisesRegex(ValueError, "missing SDK"):
            sdk.check_matrix([self.bundle], self.pins)
        with self.assertRaisesRegex(ValueError, "duplicate"):
            sdk.check_matrix([self.bundle, self.bundle], self.pins)
        wrong = copy.deepcopy(self.pins)
        wrong["sdk_mac_arm64"]["runtime_version"] = "15.0.0-rusty"
        with self.assertRaisesRegex(ValueError, "runtime"):
            sdk.verify(self.bundle, self.target, "default", wrong)

    def test_complete_matrix_requires_each_pair_and_real_files(self):
        pins = copy.deepcopy(self.pins)
        prototype = pins.pop("sdk_mac_arm64")
        bundles = []
        for index, (target, variant) in enumerate(sorted(sdk.MATRIX)):
            pin = dict(prototype, target=target)
            if variant == "simdutf":
                pin["feature"] = variant
            pins["sdk_fixture_" + str(index)] = pin
        for index, (target, variant) in enumerate(sorted(sdk.MATRIX)):
            bundle = self.root / ("bundle-" + str(index))
            sdk.create(bundle, self.archive, self.binding, target, variant, pins)
            bundles.append(bundle)
        sdk.check_matrix(bundles, pins)
        (bundles[-1] / "src_binding.rs").write_bytes(b"wrong bindings")
        with self.assertRaisesRegex(ValueError, "digest"):
            sdk.check_matrix(bundles, pins)

    def test_symlink_or_empty_input_rejected(self):
        self.archive.unlink()
        self.archive.symlink_to(self.binding)
        with self.assertRaisesRegex(ValueError, "regular"):
            self.create()
        self.archive.unlink()
        self.archive.write_bytes(b"")
        with self.assertRaisesRegex(ValueError, "regular"):
            self.create()


if __name__ == "__main__":
    unittest.main()
