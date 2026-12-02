#!/usr/bin/env python3
"""Actually package/verify the derivative and test an isolated version-only consumer.

No upload, registry writes, or patches. An isolated Cargo directory source contains
exact extracted package bytes and offline upstream dependencies. This proves the
package route locally; it does not claim registry availability or publication.
"""
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tarfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(command, output, cwd, env):
    with output.open("w") as log:
        subprocess.run(command, cwd=cwd, env=env, stdout=log, stderr=subprocess.STDOUT, check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True, help="new persistent evidence directory")
    parser.add_argument("--target-dir", type=Path, required=True)
    args = parser.parse_args()
    subprocess.run([sys.executable, str(ROOT / "scripts/generate.py"), "--check"], check=True)
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=False)
    env = dict(os.environ, CARGO_BUILD_JOBS="1", CARGO_TARGET_DIR=str(args.target_dir.resolve()))
    source = out / "source"
    shutil.copytree(ROOT / "crate", source, ignore=shutil.ignore_patterns("target", "Cargo.lock"))
    run(["cargo", "package", "--offline", "--allow-dirty", "-j1"], out / "package.log", source, env)
    archive = args.target_dir.resolve() / "package/turbo-dom-tiny-skia-0.11.4.crate"
    shutil.copyfile(archive, out / archive.name)
    vendor = out / "vendor"
    seed = out / "vendor-seed"
    (seed / "src").mkdir(parents=True)
    (seed / "src/lib.rs").write_text("")
    (seed / "Cargo.toml").write_text(
        '[package]\nname = "package-vendor-seed"\nversion = "0.0.0"\nedition = "2021"\n[workspace]\n'
        '[dependencies]\nwindow = { package = "turbo-dom-tiny-skia", path = ' + json.dumps(str(source)) + ' }\n'
        'stock = { package = "tiny-skia", version = "=0.11.4" }\n')
    run(["cargo", "vendor", "--offline", "--versioned-dirs", str(vendor)], out / "vendor.log", seed, env)
    # Cargo generated this archive; reject nonregular/path-escaping members anyway.
    with tarfile.open(archive) as package:
        for item in package.getmembers():
            if not item.name.startswith("turbo-dom-tiny-skia-0.11.4/") or ".." in Path(item.name).parts or not (item.isfile() or item.isdir()):
                raise ValueError("unexpected package member")
        package.extractall(vendor, filter="data")
    extracted = vendor / "turbo-dom-tiny-skia-0.11.4"
    manifest = tomllib.loads((extracted / "Cargo.toml").read_text())
    assert manifest["package"]["name"] == "turbo-dom-tiny-skia"
    assert manifest["package"]["license"] == "BSD-3-Clause"
    assert manifest["lib"]["name"] == "tiny_skia"
    assert digest(extracted / "LICENSE") == digest(source / "LICENSE")
    assert digest(extracted / "TURBO-DOM-DERIVATIVE.md") == digest(source / "TURBO-DOM-DERIVATIVE.md")
    checksums = {p.relative_to(extracted).as_posix(): digest(p) for p in extracted.rglob("*") if p.is_file()}
    (extracted / ".cargo-checksum.json").write_text(json.dumps({"files": checksums, "package": digest(archive)}))
    consumer = out / "consumer"
    (consumer / "src").mkdir(parents=True)
    (consumer / ".cargo").mkdir()
    (consumer / ".cargo/config.toml").write_text(
        '[source.crates-io]\nreplace-with = "isolated-packages"\n[source.isolated-packages]\ndirectory = '
        + json.dumps(str(vendor)) + '\n')
    (consumer / "Cargo.toml").write_text(
        '[package]\nname = "tiny-skia-packaged-consumer"\nversion = "0.0.0"\nedition = "2021"\n'
        '[workspace]\n[dependencies]\nwindow = { package = "turbo-dom-tiny-skia", version = "=0.11.4", features = ["window-prototype-stats"] }\n'
        'stock = { package = "tiny-skia", version = "=0.11.4" }\n')
    (consumer / "src/lib.rs").write_text('#[test]\nfn packaged_window_mask_and_stock_byte_boundary() {\n    let mut data = vec![0u8; 16];\n    let rect = window::IntRect::from_xywh(10, 20, 2, 2).unwrap();\n    let budget = window::WindowBudget::new(4096);\n    let mut mask = window::WindowMask::new(32, 32, rect, budget).unwrap();\n    mask.data_mut().fill(128);\n    let mut paint = window::Paint::default();\n    paint.set_color_rgba8(100, 40, 80, 255);\n    {\n        let mut view = window::WindowPixmap::new(&mut data, 32, 32, rect, budget).unwrap();\n        view.fill_rect(window::Rect::from_xywh(10.0, 20.0, 2.0, 2.0).unwrap(), &paint, window::Transform::identity(), None);\n        view.apply_window_mask(&mask).unwrap();\n    }\n    let mut full = stock::Pixmap::new(32, 32).unwrap();\n    let mut stock_paint = stock::Paint::default();\n    stock_paint.set_color_rgba8(100, 40, 80, 255);\n    let mut stock_mask = stock::Mask::new(32, 32).unwrap();\n    stock_mask.data_mut().fill(128);\n    full.fill_rect(stock::Rect::from_xywh(10.0, 20.0, 2.0, 2.0).unwrap(), &stock_paint, stock::Transform::identity(), None);\n    full.apply_mask(&stock_mask);\n    let mut crop = Vec::new();\n    for row in 20..22 {\n        crop.extend_from_slice(&full.data()[(row * 32 + 10) * 4..(row * 32 + 12) * 4]);\n    }\n    assert_eq!(data, crop);\n    assert!(window::Pixmap::new(2, 2).unwrap().encode_png().unwrap().starts_with(b"\\x89PNG"));\n    assert!(matches!(window::WindowMask::new(32, 32, rect, window::WindowBudget::new(0)), Err(window::WindowError::BudgetExceeded { .. })));\n}\n')
    shutil.copytree(ROOT / "tests/compact_source", consumer / "tests")
    run(["cargo", "test", "--offline", "-j1", "--", "--test-threads=1"], out / "consumer.log", consumer, env)
    no_std = out / "no-std-source"
    shutil.copytree(extracted, no_std)
    run(["cargo", "check", "--offline", "-j1", "--no-default-features", "--features", "no-std-float"],
        out / "no-std.log", no_std, env)
    lock = tomllib.loads((consumer / "Cargo.lock").read_text())
    package = next(p for p in lock["package"] if p["name"] == "turbo-dom-tiny-skia")
    assert package["version"] == "0.11.4" and package["source"].startswith("registry+")
    assert package["checksum"] == digest(archive)
    receipt = {"package": package, "archive_sha256": digest(archive),
               "license_sha256": digest(extracted / "LICENSE"), "packaged_file_count": len(checksums),
               "cargo_package_verified": True, "version_only_extracted_package_consumer_passed": True, "compact_source_controls_passed": True, "filtered_source_controls_passed": True,
               "no_std_package_check_passed": True, "registry_published": False, "limitation": "isolated directory source; not registry availability or raster acceptance"}
    (out / "RESULT.json").write_text(json.dumps(receipt, indent=2) + "\n")
    print(json.dumps(receipt, indent=2))


if __name__ == "__main__":
    main()
