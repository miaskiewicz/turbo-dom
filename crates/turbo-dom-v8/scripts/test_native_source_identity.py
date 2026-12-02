"""Source identity must cover checkout contents, not just the HEAD tree."""
import subprocess
import tempfile
import unittest
from pathlib import Path

from native_source_identity import require_clean_checkout


class NativeSourceIdentityTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.repo = Path(self.temp.name)
        self.git("init", "-q")
        self.git("config", "user.email", "test@example.invalid")
        self.git("config", "user.name", "Test")
        (self.repo / "engine.cc").write_text("original\n")
        (self.repo / ".gitignore").write_text("ignored.h\n")
        self.git("add", "engine.cc", ".gitignore")
        self.git("commit", "-qm", "baseline")

    def git(self, *args):
        subprocess.run(["git", "-C", str(self.repo), *args], check=True)

    def test_rejects_all_checkout_drift(self):
        require_clean_checkout(self.repo, "V8")
        (self.repo / "engine.cc").write_text("modified\n")
        with self.assertRaisesRegex(ValueError, "unstaged"):
            require_clean_checkout(self.repo, "V8")
        self.git("add", "engine.cc")
        with self.assertRaisesRegex(ValueError, "staged"):
            require_clean_checkout(self.repo, "ICU")
        self.git("reset", "--hard", "-q", "HEAD")
        (self.repo / "new.h").write_text("untracked\n")
        with self.assertRaisesRegex(ValueError, "untracked or ignored"):
            require_clean_checkout(self.repo, "V8")
        (self.repo / "new.h").unlink()
        (self.repo / "ignored.h").write_text("ignored but readable\n")
        with self.assertRaisesRegex(ValueError, "untracked or ignored"):
            require_clean_checkout(self.repo, "ICU")
        (self.repo / "ignored.h").unlink()
        require_clean_checkout(self.repo, "ICU")


if __name__ == "__main__":
    unittest.main()
