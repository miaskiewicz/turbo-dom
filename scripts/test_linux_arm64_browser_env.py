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

    def run_gate(self, mode, *args):
        return subprocess.run([str(SCRIPT), "--mode", mode, "--resume", str(self.run_dir), *args],
                              env=self.env, capture_output=True, text=True, check=False)

    def allow_fake_container(self, test_count):
        pins = json.loads(self.pins.read_text())
        pins["sdk_linux_arm64"]["archive_sha256"] = hashlib.sha256(b"actual archive").hexdigest()
        self.pins.write_text(json.dumps(pins))
        manifest = {"crates/turbo-dom-v8/pins-158.json": {
            "sha256": hashlib.sha256(self.pins.read_bytes()).hexdigest(), "executable": False,
        }}
        (self.run_dir / "source-manifest.json").write_text(json.dumps(manifest, sort_keys=True, indent=2) + "\n")
        docker = self.root / "docker"
        docker.write_text('''#!/bin/sh
case "$1" in
  image) echo linux/arm64 ;;
  run) touch "$DOCKER_MARKER"; printf '%s\\n' "$@" > "$DOCKER_ARGS"; echo "running $TEST_COUNT tests" ;;
  inspect) echo 'exited 0' ;;
  *) exit 99 ;;
esac
''')
        self.env.update(DOCKER_ARGS=str(self.root / "docker-args"), TEST_COUNT=str(test_count))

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

    def test_focused_filter_is_literal_and_recorded(self):
        self.allow_fake_container(3)
        result = self.run_gate("focused", "--filter", "collection_record")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.run_dir / "focused-filter.txt").read_text(), "collection_record\n")
        self.assertEqual((self.run_dir / "focused-filter-match.txt").read_text(), "matched\n")
        command = (self.root / "docker-args").read_text()
        self.assertIn("-j 1 collection_record -- --test-threads=1", command)
        self.assertNotIn("fast-api-profile", command)

    def test_default_filter_remains_node_type(self):
        self.allow_fake_container(1)
        result = self.run_gate("focused")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.run_dir / "focused-filter.txt").read_text(), "node_type\n")

    def test_invalid_or_nonfocused_filters_never_launch(self):
        for mode, value in (("focused", ""), ("focused", "--help"),
                            ("focused", "x;touch /tmp/unsafe"),
                            ("focused", "a" * 129), ("full", "collection"),
                            ("prepare", "collection")):
            with self.subTest(mode=mode, value=value):
                result = self.run_gate(mode, "--filter", value)
                self.assertNotEqual(result.returncode, 0)
                self.assertFalse(self.marker.exists())

    def test_zero_match_is_not_a_focused_pass(self):
        self.allow_fake_container(0)
        result = self.run_gate("focused", "--filter", "no_matching_test")
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual((self.run_dir / "focused-exit-code.txt").read_text(), "0\n")
        self.assertIn("no tests", (self.run_dir / "focused-filter-match.txt").read_text())


if __name__ == "__main__":
    unittest.main()
