"""Offline real-Git controls for the Windows source bootstrap."""
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import native_windows_158 as windows


def git(path, *args):
    return subprocess.check_output(["git", "-C", str(path), *args], text=True).strip()


def init(path):
    path.mkdir()
    git(path, "init", "-q")
    git(path, "config", "user.name", "test")
    git(path, "config", "user.email", "test@example.invalid")
    git(path, "config", "core.autocrlf", "false")


def commit(path):
    git(path, "add", ".")
    git(path, "commit", "-qm", "fixture")
    return git(path, "rev-parse", "HEAD")


class WindowsSourceTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        root = Path(self.temp.name)
        self.remote = root / "remote"
        init(self.remote)
        (self.remote / "source.txt").write_bytes(b"pinned\n")
        self.revision = commit(self.remote)
        self.source = root / "parent"
        init(self.source)
        (self.source / ".gitmodules").write_text(
            '[submodule "tools/win"]\npath = tools/win\n'
            f'url = {self.remote.as_posix()}\nupdate = none\n'
        )
        git(self.source, "add", ".gitmodules")
        git(self.source, "update-index", "--add", "--cacheinfo",
            f"160000,{self.revision},tools/win")
        git(self.source, "commit", "-qm", "fixture")
        parent = git(self.source, "rev-parse", "HEAD")
        self.addCleanup(patch.stopall)
        patch.object(windows, "PINS", {"source": {"commit": parent}}).start()
        patch.object(windows, "TOOLS_URL", str(self.remote)).start()
        patch.dict(os.environ, {"GIT_ALLOW_PROTOCOL": "file"}).start()
        self.tools = self.source / "tools/win"

    def test_checkout_overrides_update_none_and_verifies_exact_gitlink(self):
        windows.prepare(self.source)
        self.assertEqual(git(self.tools, "rev-parse", "HEAD"), self.revision)
        self.assertEqual((self.tools / "source.txt").read_bytes(), b"pinned\n")
        windows.verify(self.source)
        windows.prepare(self.source)

    def test_rejects_wrong_parent_and_index_before_checkout(self):
        with patch.object(windows, "PINS", {"source": {"commit": "0" * 40}}):
            with self.assertRaisesRegex(ValueError, "source commit"):
                windows.prepare(self.source)
        git(self.source, "update-index", "--cacheinfo", f"160000,{'1' * 40},tools/win")
        with self.assertRaisesRegex(ValueError, "index differs"):
            windows.prepare(self.source)
        self.assertFalse(self.tools.exists())

    def test_rejects_uninitialized_directory(self):
        self.tools.mkdir(parents=True)
        with self.assertRaisesRegex(ValueError, "not an initialized"):
            windows.verify(self.source)

    def test_rejects_wrong_tools_commit(self):
        windows.prepare(self.source)
        (self.remote / "source.txt").write_text("different\n")
        other = commit(self.remote)
        git(self.tools, "fetch", "-q", "origin")
        git(self.tools, "checkout", "-q", "--detach", other)
        with self.assertRaisesRegex(ValueError, "tools commit differs"):
            windows.verify(self.source)

    def test_rejects_unstaged_staged_untracked_and_ignored_source(self):
        windows.prepare(self.source)
        (self.tools / "source.txt").write_text("modified\n")
        with self.assertRaisesRegex(ValueError, "unstaged"):
            windows.verify(self.source)
        git(self.tools, "add", "source.txt")
        with self.assertRaisesRegex(ValueError, "staged"):
            windows.verify(self.source)
        git(self.tools, "reset", "--hard", "HEAD")
        (self.tools / "extra.h").write_text("extra")
        with self.assertRaisesRegex(ValueError, "untracked or ignored"):
            windows.verify(self.source)
        git_dir = Path(git(self.tools, "rev-parse", "--absolute-git-dir"))
        (git_dir / "info/exclude").write_text("extra.h\n")
        with self.assertRaisesRegex(ValueError, "untracked or ignored"):
            windows.verify(self.source)

    def test_unavailable_exact_object_fails_closed(self):
        git(self.source, "update-index", "--cacheinfo", f"160000,{'1' * 40},tools/win")
        git(self.source, "commit", "-qm", "unavailable fixture")
        with patch.object(windows, "PINS", {"source": {"commit": git(self.source, "rev-parse", "HEAD")}}):
            with self.assertRaises(subprocess.CalledProcessError):
                windows.prepare(self.source)


if __name__ == "__main__":
    unittest.main()
