"""Black-box inverse controls for the binding's one-time copy review gate."""

import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


REPO = Path(__file__).resolve().parents[1]


@unittest.skipUnless(os.name == "posix", "the review gate is a POSIX shell script")
class VerifyCopiedTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="verify-copied-test-")
        self.addCleanup(self.temporary.cleanup)
        root = Path(self.temporary.name)
        self.source = root / "turbo-test"
        self.destination = root / "turbo-dom"
        for repo in (self.source, self.destination):
            repo.mkdir()
            self.git(repo, "init", "--quiet")
            self.git(repo, "config", "user.name", "Copy gate fixture")
            self.git(repo, "config", "user.email", "copy-gate@example.invalid")
        source = self.source / "src"
        source.mkdir()
        (source / "browser_env.rs").write_text("fn native_entry() {}\n")
        (source / "unchanged.rs").write_text("pub fn untouched() {}\n")
        (source / "lib.rs").write_text("// runner-only, excluded from the move\n")
        source_sha = self.commit(self.source, "fixture upstream")
        scripts = self.destination / "scripts"
        scripts.mkdir()
        verifier = (REPO / "scripts/verify-copied.sh").read_text()
        verifier = verifier.replace(
            "SOURCE_SHA=cb5c64ee7cb678690679e9d9c58960f929178ee0",
            f"SOURCE_SHA={source_sha}",
        )
        (scripts / "verify-copied.sh").write_text(verifier)
        shutil.copyfile(REPO / "scripts/browser-env-rewrite.sh", scripts / "browser-env-rewrite.sh")
        self.binding = self.destination / "crates/turbo-dom-browser-env/src"
        self.binding.mkdir(parents=True)
        for name in ("browser_env.rs", "unchanged.rs"):
            shutil.copyfile(source / name, self.binding / name)
        self.verbatim = self.commit(self.destination, "fixture verbatim move")
        (self.binding / "crate_surface.rs").write_text("pub fn crate_entry() {}\n")
        self.run_command(["sh", str(scripts / "browser-env-rewrite.sh"), str(self.binding)])
        toolchain = os.environ.get("RUSTFMT_TOOLCHAIN", "1.98.0")
        self.run_command(["rustfmt", f"+{toolchain}", "--edition", "2021", str(self.binding / "browser_env.rs")])
        self.current = self.commit(self.destination, "fixture rewritten move")

    @staticmethod
    def run_command(command):
        return subprocess.run(command, check=True, capture_output=True, text=True).stdout.strip()

    def git(self, repo, *arguments):
        return self.run_command(["git", "-C", str(repo), *arguments])

    def commit(self, repo, message):
        self.git(repo, "add", ".")
        self.git(repo, "commit", "--quiet", "-m", message)
        return self.git(repo, "rev-parse", "HEAD")

    def verify(self, mode="current", revision=None):
        return subprocess.run(
            ["sh", str(self.destination / "scripts/verify-copied.sh"),
             "--turbo-test", str(self.source), mode, revision or "HEAD"],
            capture_output=True, text=True,
        )

    def test_original_and_rewritten_moves_pass(self):
        self.assertEqual(self.verify("verbatim", self.verbatim).returncode, 0)
        self.assertEqual(self.verify("current", self.current).returncode, 0)

    def test_owned_nested_modules_are_copied_before_rustfmt(self):
        (self.binding / "crate_surface.rs").write_text(
            '#[path = "host_api_tests.rs"]\nmod host_api_tests;\n'
        )
        (self.binding / "host_api_tests.rs").write_text(
            '#[path = "canvas_guard_tests.rs"]\nmod canvas_guard_tests;\n'
            '#[path = "event_host_contract_tests.rs"]\nmod event_host;\n'
        )
        for name in ("canvas_guard_tests.rs", "event_host_contract_tests.rs"):
            (self.binding / name).write_text("fn owned_nested_test() {}\n")
        self.commit(self.destination, "owned nested modules")
        result = self.verify()
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_missing_owned_nested_module_still_fails_rustfmt(self):
        (self.binding / "crate_surface.rs").write_text(
            '#[path = "host_api_tests.rs"]\nmod host_api_tests;\n'
        )
        (self.binding / "host_api_tests.rs").write_text(
            '#[path = "canvas_guard_tests.rs"]\nmod canvas_guard_tests;\n'
        )
        self.commit(self.destination, "missing owned nested module")
        result = self.verify()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("canvas_guard_tests.rs", result.stderr)

    def test_unreviewed_new_file_is_rejected(self):
        (self.binding / "new_unreviewed_module.rs").write_text("pub fn unexpected() {}\n")
        self.commit(self.destination, "unreviewed addition")
        result = self.verify()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("new_unreviewed_module.rs is neither moved nor listed in OWNED", result.stderr)

    def test_missing_moved_file_is_rejected(self):
        (self.binding / "unchanged.rs").unlink()
        self.commit(self.destination, "missing moved file")
        result = self.verify()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("moved file missing: unchanged.rs", result.stderr)

    def test_unreviewed_semantic_edit_is_rejected(self):
        (self.binding / "unchanged.rs").write_text("pub fn changed() {}\n")
        self.commit(self.destination, "unreviewed semantic edit")
        result = self.verify()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("unchanged.rs differs from rustfmt(rewrite(source))", result.stderr)

    def test_reviewed_semantic_edit_keeps_printed_diff(self):
        with (self.binding / "browser_env.rs").open("a") as output:
            output.write("\nfn reviewed_change() {}\n")
        self.commit(self.destination, "reviewed semantic edit")
        result = self.verify()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("semantic edit (allow-listed): browser_env.rs", result.stdout)
        self.assertIn("+fn reviewed_change() {}", result.stdout)


if __name__ == "__main__":
    unittest.main()
