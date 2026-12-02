"""Offline guards for the Stable window getter recorder; no browser is launched."""
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts/window-getters-stable-chrome-control.mjs"


class WindowGetterRecorderTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix="window getter control ")
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        (self.root / "scripts/agent").mkdir(parents=True)
        (self.root / "crates/turbo-dom-browser-env/src").mkdir(parents=True)
        self.script = self.root / "scripts" / SCRIPT.name
        shutil.copy2(SCRIPT, self.script)
        self.probe = self.root / "crates/turbo-dom-browser-env/src/window_getter_receivers_probe.js"
        self.probe.write_text("// deterministic fake probe\n")
        self.chrome = self.root / "chrome"
        self.chrome.write_bytes(b"fake pinned binary")
        self.pin = {
            "channel": "Stable", "platform": "mac-arm64", "version": "158.0.8127.88",
            "v8_version": "15.8.62.31", "executable_sha256": hashlib.sha256(self.chrome.read_bytes()).hexdigest(),
        }
        (self.root / "scripts/agent/chrome-oracle-pin.json").write_text(json.dumps(self.pin))
        self.driver = self.root / "playwright-core"
        self.driver.mkdir()
        (self.driver / "package.json").write_text('{"version":"test-driver","main":"index.js"}')
        (self.driver / "index.js").write_text('''
module.exports = { chromium: { launch: async (options) => {
  if (!options.headless || options.args !== undefined) throw Error("launch environment changed");
  return {
    version: () => "158.0.8127.88",
    newBrowserCDPSession: async () => ({send: async () => ({
      product: "Chrome/158.0.8127.88", jsVersion: process.env.FAKE_V8 || "15.8.62.31"
    })}),
    newPage: async () => ({evaluate: async () => ({live: [{id: "a"}], removed: []})}),
    close: async () => {}
  };
}}};
''')
        self.env = dict(os.environ, PLAYWRIGHT_CORE=str(self.driver))
        self.out = self.root / "new.json"

    def run_script(self, *args):
        return subprocess.run([shutil.which("node"), str(self.script), *map(str, args)],
                              env=self.env, capture_output=True, text=True)

    def test_pinned_runtime_writes_only_explicit_new_output(self):
        result = self.run_script("--chrome", self.chrome, "--out", self.out)
        self.assertEqual(result.returncode, 0, result.stderr)
        data = json.loads(self.out.read_text())
        self.assertEqual(data["version"], self.pin["version"])
        self.assertEqual(data["runtime"]["jsVersion"], self.pin["v8_version"])
        self.assertEqual(data["probeSha256"], hashlib.sha256(self.probe.read_bytes()).hexdigest())
        self.assertEqual(data["collectorSha256"], hashlib.sha256(self.script.read_bytes()).hexdigest())
        self.assertEqual(data["result"], {"live": [{"id": "a"}], "removed": []})
        self.assertEqual(data["launch"], {"headless": True, "flags": []})
        self.assertFalse((self.probe.parent / "window_getter_receivers_chrome158.json").exists())

    def test_existing_and_dangling_destinations_are_never_overwritten(self):
        self.out.write_text("preserve")
        result = self.run_script("--chrome", self.chrome, "--out", self.out)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.out.read_text(), "preserve")
        dangling = self.root / "dangling"
        dangling.symlink_to(self.root / "missing")
        result = self.run_script("--chrome", self.chrome, "--out", dangling)
        self.assertNotEqual(result.returncode, 0)
        self.assertTrue(dangling.is_symlink())

    def test_wrong_binary_and_runtime_do_not_write(self):
        self.chrome.write_bytes(b"not the pinned browser")
        result = self.run_script("--chrome", self.chrome, "--out", self.out)
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(self.out.exists())
        self.chrome.write_bytes(b"fake pinned binary")
        self.env["FAKE_V8"] = "15.9.0"
        result = self.run_script("--chrome", self.chrome, "--out", self.out)
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(self.out.exists())

    def test_missing_arguments_fail(self):
        result = self.run_script("--chrome", self.chrome)
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(self.out.exists())


if __name__ == "__main__":
    unittest.main()
