#!/usr/bin/env python3
"""Build the reviewed differential proof against generated and stock packages."""
import argparse
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target-dir", type=Path, required=True)
    args = parser.parse_args()
    subprocess.run([sys.executable, str(ROOT / "scripts/generate.py"), "--check"], check=True)
    with tempfile.TemporaryDirectory(prefix="tiny-skia-proof-") as directory:
        stage = Path(directory)
        (stage / "src").mkdir()
        shutil.copyfile(ROOT / "tests/canonical_window.rs", stage / "src/lib.rs")
        shutil.copytree(ROOT / "tests/compact_source", stage / "tests")
        (stage / "Cargo.toml").write_text(
            '[package]\nname = "canonical-window-proof"\nversion = "0.0.0"\nedition = "2021"\n'
            '[workspace]\n[dependencies]\nwindow = { package = "turbo-dom-tiny-skia", '
            'path = ' + __import__("json").dumps(str(ROOT / "crate")) + ', features = ["window-prototype-stats"] }\n'
            'stock = { package = "tiny-skia", version = "=0.11.4" }\n')
        subprocess.run(["cargo", "test", "--release", "--offline", "-j1", "--manifest-path", str(stage / "Cargo.toml"),
                        "--target-dir", str(args.target_dir), "--", "--test-threads=1"], check=True)

if __name__ == "__main__":
    main()
