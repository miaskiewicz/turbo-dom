"""Git Bash source-path transport controls, not native Windows execution proof."""
from pathlib import Path
import shutil
import subprocess
import unittest


@unittest.skipUnless(shutil.which("bash") and shutil.which("tr"), "POSIX/Git Bash tools required")
class PackagePathTransport(unittest.TestCase):
    def test_native_windows_crlf_stdout_becomes_one_exact_path_argument(self):
        path = r"C:\sdk with spaces\rusty_v8-158.tar.gz"
        template = 'captured=$(printf "%s\\r\\n" "$1"{filter}); printf "%s" "$captured"'
        old = subprocess.check_output(["bash", "-c", template.format(filter=""), "probe", path])
        self.assertEqual(old, path.encode() + b"\r")
        fixed = subprocess.check_output(["bash", "-c", template.format(filter=" | tr -d '\\r'"), "probe", path])
        self.assertEqual(fixed, path.encode())
        workflow = (Path(__file__).resolve().parents[3] / ".github/workflows/ci.yml").read_text()
        captured = next(line for line in workflow.splitlines() if "source_archive=$(python -c" in line)
        self.assertIn("| tr -d '\\r'", captured)
        self.assertIn('--archive "$source_archive"', workflow)


if __name__ == "__main__":
    unittest.main()
