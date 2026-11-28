"""Offline safety controls for the Linux browser-env orchestration utility."""
import hashlib
import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "agent/linux-arm64-browser-env.sh"


class LinuxArm64BrowserEnvTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.run_dir = self.root / "run"
        self.source = self.run_dir / "source"
        self.pins = self.source / "crates/turbo-dom-v8/pins-158.json"
        self.pins.parent.mkdir(parents=True)
        self.tools = self.root / "tools"
        sdk = self.tools / "cargo-target/release/gn_out"
        (sdk / "obj").mkdir(parents=True)
        (sdk / "obj/librusty_v8.a").write_bytes(b"actual archive")
        (sdk / "src_binding.rs").write_bytes(b"actual binding")
        self.pins.write_text(json.dumps({"sdk_linux_arm64": {
            "archive_sha256": hashlib.sha256(b"different archive").hexdigest(),
            "src_binding_sha256": hashlib.sha256(b"actual binding").hexdigest(),
        }}))
        manifest = {"crates/turbo-dom-v8/pins-158.json": {
            "sha256": hashlib.sha256(self.pins.read_bytes()).hexdigest(), "executable": False,
        }}
        (self.run_dir / "source-manifest.json").write_text(json.dumps(manifest, sort_keys=True, indent=2) + "\n")
        (self.run_dir / "image-id.txt").write_text("fake-image\n")
        (self.run_dir / "tools-path.txt").write_text(str(self.tools) + "\n")
        self.marker = self.root / "docker-called"
        docker = self.root / "docker"
        docker.write_text('#!/bin/sh\ntouch "$DOCKER_MARKER"\nexit 99\n')
        docker.chmod(0o755)
        self.env = dict(os.environ, PATH=str(self.root) + os.pathsep + os.environ["PATH"],
                        DOCKER_MARKER=str(self.marker))

    def run_gate(self, mode):
        return subprocess.run([str(SCRIPT), "--mode", mode, "--resume", str(self.run_dir)],
                              env=self.env, capture_output=True, text=True, check=False)

    def test_bad_sdk_hash_never_launches_a_container(self):
        result = self.run_gate("focused")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("archive hash differs", result.stderr)
        self.assertFalse(self.marker.exists())
        self.assertFalse((self.run_dir / "focused-container.txt").exists())

    def test_changed_snapshot_never_launches_a_container(self):
        self.pins.write_text(self.pins.read_text() + " ")
        result = self.run_gate("full")
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(self.marker.exists())
        self.assertFalse((self.run_dir / "full-container.txt").exists())

    def test_existing_attempt_is_not_overwritten(self):
        log = self.run_dir / "focused.log"
        log.write_text("preserve")
        result = self.run_gate("focused")
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(log.read_text(), "preserve")
        self.assertFalse(self.marker.exists())


if __name__ == "__main__":
    unittest.main()
