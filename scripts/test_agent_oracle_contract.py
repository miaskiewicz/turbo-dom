"""Offline negative controls for the agent oracle and SDK helpers."""
import hashlib
import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
AGENT = ROOT / "scripts" / "agent"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def reads_explicit_option(source, option):
    if re.search(r"\bvalues\." + re.escape(option) + r"\b|\bargs\[['\"]--" + re.escape(option) + r"['\"]\]", source):
        return True
    # The reviewed collectors also use this exact indexed-argv helper. A call
    # alone is insufficient: an arbitrary helper could ignore the output path.
    helper = re.search(
        r"(?m)^const\s+args\s*=\s*process\.argv\.slice\(\s*2\s*\)\s*"
        r"(?:;\s*const\s+arg|,\s*arg)\s*=\s*\(\s*name\s*\)\s*=>\s*"
        r"args\s*\[\s*args\.indexOf\(\s*name\s*\)\s*\+\s*1\s*\]\s*;",
        source,
    )
    if helper is not None and re.search(
        r"(?<![\w$.])arg\(\s*(['\"])--" + re.escape(option) + r"\1\s*\)",
        source[helper.end():],
    ) is not None:
        return True
    # Reviewed delegation pattern: a per-URL probe may import `runProbe` from
    # the shared oracle helper (`scripts/dom-wpt-shared-oracle.mjs`), which
    # itself reads `--chrome` / `--out`. The probe's own SHA covers both its
    # call site and the shared helper as one reviewed oracle probe (see the
    # pin-identity note in the shared file).
    if re.search(r"\bimport\b[^;]*\bfrom\s+['\"]\./dom-wpt-shared-oracle\.mjs['\"]", source) \
       and re.search(r"\brunProbe\s*\(", source):
        return True
    return False


class AgentOracleContractTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix="oracle contract ")
        self.addCleanup(self.tmp.cleanup)
        self.base = Path(self.tmp.name)
        self.repo = self.base / "repo with spaces"
        self.agent = self.repo / "scripts" / "agent"
        self.agent.mkdir(parents=True)
        for name in ("lib.sh", "record-chrome-control.sh", "test-crate.sh", "coverage-crate.sh"):
            shutil.copy2(AGENT / name, self.agent / name)
        # Source generators have independent offline tests; isolate these SDK/CLI contracts.
        (self.repo / "scripts/prepare-generated.py").write_text("# mocked source preparation\n")
        self.probe = self.repo / "scripts" / "approved-chrome-control.mjs"
        self.probe.write_text("// reviewed probe\n")
        self.manifest = self.agent / "chrome-oracle-probes.json"
        self.manifest.write_text(json.dumps({"scripts/approved-chrome-control.mjs": digest(self.probe)}))
        self.chrome = self.base / "Chrome binary"
        self.chrome.write_text("#!/bin/sh\nprintf 'Google Chrome for Testing 158.0.8127.88\\n'\n")
        self.chrome.chmod(0o755)
        (self.agent / "chrome-oracle-pin.json").write_text(json.dumps({
            "version": "158.0.8127.88", "executable_sha256": digest(self.chrome)
        }))
        self.bin = self.base / "bin"
        self.bin.mkdir()
        self.marker = self.base / "node-called"
        self.cargo_marker = self.base / "cargo-called"
        self.executable("biome", "#!/bin/sh\nexit 0\n")
        self.executable("cargo", '#!/bin/sh\nprintf "%s\\n" "$@" > "$CARGO_MARKER"\n')
        self.executable("cargo-tarpaulin", "#!/bin/sh\nexit 0\n")
        self.executable("node", '''#!/bin/sh
printf '%s\n' "$@" > "$NODE_MARKER"
while [ "$#" -gt 0 ]; do
  if [ "$1" = "--out" ]; then printf 'recorded\n' > "$2"; exit 0; fi
  shift
done
exit 1
''')
        self.env = os.environ.copy()
        for name in ("V8_ARCHIVE", "RUSTY_V8_ARCHIVE", "RUSTY_V8_ARCHIVE_SHA256",
                     "RUSTY_V8_SRC_BINDING_PATH", "RUSTY_V8_SRC_BINDING_SHA256"):
            self.env.pop(name, None)
        self.env.update(PATH=str(self.bin) + os.pathsep + self.env["PATH"],
                        CHROME_EXECUTABLE=str(self.chrome), BIOME_BIN=str(self.bin / "biome"),
                        NODE_MARKER=str(self.marker), CARGO_MARKER=str(self.cargo_marker))

    def executable(self, name, source):
        path = self.bin / name
        path.write_text(source)
        path.chmod(0o755)

    def run_script(self, name, *args, cwd=None):
        return subprocess.run(["bash", str(self.agent / name), *map(str, args)],
                              cwd=cwd or self.repo, env=self.env,
                              capture_output=True, text=True)

    def test_reviewed_manifest_hashes_match_real_argument_aware_probes(self):
        manifest = json.loads((AGENT / "chrome-oracle-probes.json").read_text())
        self.assertGreaterEqual(len(manifest), 5)
        for name, expected in manifest.items():
            path = ROOT / name
            self.assertEqual(digest(path), expected, name)
            source = path.read_text()
            self.assertTrue(reads_explicit_option(source, "chrome"), name)
            self.assertTrue(reads_explicit_option(source, "out"), name)

    def test_option_contract_accepts_reviewed_parsers_and_rejects_missing_flags(self):
        for source in ["use(values.chrome, values.out)", "use(args['--chrome'], args['--out'])", 'use(args["--chrome"], args["--out"])']:
            self.assertTrue(reads_explicit_option(source, "chrome"))
            self.assertTrue(reads_explicit_option(source, "out"))
        for source in ["use(values.browser, values.output)", "use(args['--browser'], args['--output'])"]:
            self.assertFalse(reads_explicit_option(source, "chrome"))
            self.assertFalse(reads_explicit_option(source, "out"))

    def test_indexed_argv_helper_contract_requires_definition_and_consumption(self):
        for declaration in (
            "const args = process.argv.slice(2);\nconst arg = (name) => args[args.indexOf(name) + 1];",
            "const args=process.argv.slice(2), arg=(name)=>args[args.indexOf(name)+1];",
        ):
            source = declaration + "\nlaunch(arg('--chrome')); write(arg(\"--out\"));"
            self.assertTrue(reads_explicit_option(source, "chrome"))
            self.assertTrue(reads_explicit_option(source, "out"))
            self.assertFalse(reads_explicit_option(source, "other"))
        for source in (
            "const arg = (name) => '/hardcoded'; write(arg('--out'));",
            "const args = ['--out', '/hardcoded']; const arg = (name) => args[args.indexOf(name) + 1]; write(arg('--out'));",
            "const args = process.argv.slice(2); const arg = (name) => args[args.indexOf('--out') + 1]; write(arg('--out'));",
            "const args = process.argv.slice(2); const arg = (name) => args[args.indexOf(name)]; write(arg('--out'));",
            "const args = process.argv.slice(2); const arg = (name) => args[args.indexOf(name) + 1]; write('/hardcoded');",
            "const args = process.argv.slice(2); const arg = (name) => args[args.indexOf(name) + 1]; write(other.arg('--out'));",
        ):
            self.assertFalse(reads_explicit_option(source, "out"), source)

    def test_hardcoded_writer_cannot_run_or_touch_historical_fixture(self):
        legacy = self.repo / "scripts" / "window-getters-chrome-control.mjs"
        legacy.write_text("// ignores --out and overwrites a historical fixture\n")
        historical = self.repo / "historical.json"
        historical.write_text("preserve")
        result = self.run_script("record-chrome-control.sh", legacy, self.base / "new.json")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("not approved", result.stderr)
        self.assertEqual(historical.read_text(), "preserve")
        self.assertFalse(self.marker.exists())

    def test_changed_approved_probe_is_rejected_before_node(self):
        self.probe.write_text("// changed to a hardcoded writer\n")
        result = self.run_script("record-chrome-control.sh", self.probe, self.base / "new.json")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("differs from reviewed", result.stderr)
        self.assertFalse(self.marker.exists())

    def test_existing_and_dangling_output_are_rejected(self):
        existing = self.base / "control.json"
        existing.write_text("preserve")
        for output in (existing, self.base / "dangling"):
            if output != existing:
                output.symlink_to(self.base / "missing")
            result = self.run_script("record-chrome-control.sh", self.probe, output)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("refusing to overwrite", result.stderr)
        self.assertEqual(existing.read_text(), "preserve")
        self.assertFalse(self.marker.exists())

    def test_relative_output_is_resolved_before_changing_directory(self):
        cwd = self.base / "caller"
        cwd.mkdir()
        (self.repo / "new.json").write_text("preserve")
        result = self.run_script("record-chrome-control.sh", self.probe, "new.json", cwd=cwd)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((cwd / "new.json").read_text(), "recorded\n")
        self.assertEqual((self.repo / "new.json").read_text(), "preserve")
        args = self.marker.read_text().splitlines()
        self.assertEqual(args[args.index("--out") + 1], str(cwd.resolve() / "new.json"))
        self.assertEqual(args[args.index("--chrome") + 1], str(self.chrome))

    def test_sdk_helpers_reject_missing_and_mismatched_hashes(self):
        archive = self.base / "sdk.a"
        binding = self.base / "binding.rs"
        archive.write_bytes(b"patched sdk")
        binding.write_bytes(b"matched binding")
        self.env.update(RUSTY_V8_ARCHIVE=str(archive), RUSTY_V8_SRC_BINDING_PATH=str(binding),
                        RUSTY_V8_ARCHIVE_SHA256=digest(archive))
        for script in ("test-crate.sh", "coverage-crate.sh"):
            result = self.run_script(script, "turbo-dom-browser-env")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("RUSTY_V8_SRC_BINDING_SHA256", result.stderr)
            self.assertFalse(self.cargo_marker.exists())
            self.env["RUSTY_V8_SRC_BINDING_SHA256"] = "0" * 64
            result = self.run_script(script, "turbo-dom-browser-env")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("SDK SHA-256 mismatch", result.stderr)
            self.assertFalse(self.cargo_marker.exists())
            self.env["RUSTY_V8_SRC_BINDING_SHA256"] = digest(binding)
            result = self.run_script(script, "turbo-dom-browser-env")
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertTrue(self.cargo_marker.exists())
            self.cargo_marker.unlink()
            self.env.pop("RUSTY_V8_SRC_BINDING_SHA256")

    def test_legacy_archive_cache_is_never_selected_implicitly(self):
        cache = self.base / "historical cache"
        legacy = cache / "v8cache" / "librusty_v8_simdutf_release_aarch64-apple-darwin.a.gz"
        legacy.parent.mkdir(parents=True)
        legacy.write_bytes(b"historical v8 150")
        self.env["CACHE_ROOT"] = str(cache)
        result = self.run_script("test-crate.sh", "turbo-dom-browser-env")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("set RUSTY_V8_ARCHIVE", result.stderr)
        self.assertFalse(self.cargo_marker.exists())

    def test_raster_coverage_variants_preserve_ci_timeouts_and_floor(self):
        for variant, timeout in ((None, "600"), ("avif", "4800"), ("jxl", "600")):
            with self.subTest(variant=variant):
                args = ["turbo-dom-raster"] + ([] if variant is None else [variant])
                result = self.run_script("coverage-crate.sh", *args)
                self.assertEqual(result.returncode, 0, result.stderr)
                command = self.cargo_marker.read_text().splitlines()
                self.assertEqual(command[:3], ["tarpaulin", "--engine", "llvm"])
                self.assertEqual(command[command.index("--timeout") + 1], timeout)
                self.assertEqual(command[command.index("--fail-under") + 1], "99.9")
                if variant is None:
                    self.assertNotIn("--features", command)
                else:
                    self.assertEqual(command[command.index("--features") + 1], variant)

    def test_non_v8_crate_does_not_require_sdk(self):
        result = self.run_script("test-crate.sh", "turbo-dom")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(self.cargo_marker.exists())


if __name__ == "__main__":
    unittest.main()
