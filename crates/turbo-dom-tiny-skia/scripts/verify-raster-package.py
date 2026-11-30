#!/usr/bin/env python3
"""Verify actual archives in dependency order and a version-only raster consumer.

All sources and registry replacement are isolated under --output. No publication,
path patches in the final consumer, verification bypass, or registry writes.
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

ROOT = Path(__file__).resolve().parents[3]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(command, log, cwd, env):
    with log.open("w") as output:
        subprocess.run(command, cwd=cwd, env=env, stdout=output, stderr=subprocess.STDOUT, check=True)


def extract_package(archive, vendor):
    with tarfile.open(archive) as package:
        prefix = archive.name.removesuffix(".crate")
        for item in package.getmembers():
            if not item.name.startswith(prefix + "/") or ".." in Path(item.name).parts or not (item.isfile() or item.isdir()):
                raise ValueError("unexpected package archive entry")
        package.extractall(vendor, filter="data")
    directory = vendor / prefix
    files = {p.relative_to(directory).as_posix(): sha(p) for p in directory.rglob("*") if p.is_file()}
    (directory / ".cargo-checksum.json").write_text(json.dumps({"files": files, "package": sha(archive)}))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--target-dir", type=Path, required=True)
    args = parser.parse_args()
    subprocess.run([sys.executable, str(ROOT / "crates/turbo-dom-tiny-skia" / "scripts/generate.py"), "--check"], check=True)
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=False)
    source = out / "source"
    (source / "crates").mkdir(parents=True)
    for name in ("turbo-dom", "turbo-dom-layout", "turbo-dom-raster"):
        shutil.copytree(ROOT / "crates" / name, source / "crates" / name)
    fork = source / "crates/turbo-dom-tiny-skia/crate"
    shutil.copytree(ROOT / "crates/turbo-dom-tiny-skia/crate", fork,
                    ignore=shutil.ignore_patterns("target", "Cargo.lock"))
    header = (ROOT / "Cargo.toml").read_text().split("[package]", 1)[0]
    header = header.replace("[workspace]\n", '[workspace]\nresolver = "2"\n')
    header = header.replace('"crates/turbo-dom-browser-env", ', '')
    (source / "Cargo.toml").write_text(header)
    shutil.copyfile(ROOT / "Cargo.lock", source / "Cargo.lock")
    env = dict(os.environ, CARGO_BUILD_JOBS="1", CARGO_TARGET_DIR=str(args.target_dir.resolve()))
    vendor = out / "vendor"
    run(["cargo", "vendor", "--offline", "--versioned-dirs", str(vendor)], out / "vendor.log", source, env)
    (source / ".cargo").mkdir()
    config = '[source.crates-io]\nreplace-with = "verified-local-packages"\n[source.verified-local-packages]\ndirectory = ' + json.dumps(str(vendor)) + '\n'
    (source / ".cargo/config.toml").write_text(config)
    archives = []
    # Every cargo package invocation keeps its built-in verification enabled.
    for name in ("turbo-dom-tiny-skia", "turbo-dom", "turbo-dom-layout", "turbo-dom-raster"):
        location = ["--manifest-path", str(fork / "Cargo.toml")] if name == "turbo-dom-tiny-skia" else ["-p", name]
        run(["cargo", "package", "--offline", "--allow-dirty", "-j1", *location], out / (name + ".log"), source, env)
        manifest = tomllib.loads(((fork if name == "turbo-dom-tiny-skia" else source / "crates" / name) / "Cargo.toml").read_text())
        version = manifest["package"]["version"]
        archive = args.target_dir.resolve() / "package" / f"{name}-{version}.crate"
        retained = out / archive.name
        shutil.copyfile(archive, retained)
        extract_package(retained, vendor)
        archives.append({"name": name, "version": version, "sha256": sha(retained)})
    consumer = out / "consumer"
    (consumer / "src").mkdir(parents=True)
    (consumer / ".cargo").mkdir()
    (consumer / ".cargo/config.toml").write_text(config)
    version = archives[-1]["version"]
    (consumer / "Cargo.toml").write_text(
        '[package]\nname = "packaged-raster-consumer"\nversion = "0.0.0"\nedition = "2021"\n[workspace]\n'
        '[dependencies]\nturbo-dom-raster = "=' + version + '"\n'
        'window = { package = "turbo-dom-tiny-skia", version = "=0.11.4", features = ["window-prototype-stats"] }\n'
        'stock = { package = "tiny-skia", version = "=0.11.4" }\n'
        'image = { version = "0.25", default-features = false, features = ["png"] }\n')
    (consumer / "src/lib.rs").write_text(
        '#[test] fn stock_resvg_rgba_boundary_reaches_fork_raster() {\n'
        ' let html = r#"<style>html,body{margin:0}</style><svg width="16" height="16"><rect width="16" height="16" fill="red"/></svg>"#;\n'
        ' let bytes = turbo_dom_raster::screenshot_png(html, turbo_dom_raster::Viewport { width:32,height:32 }).unwrap();\n'
        ' let png = image::load_from_memory(&bytes).unwrap().to_rgba8();\n'
        ' assert_eq!(png.dimensions(), (32,32)); assert_eq!(png.get_pixel(8,8).0, [255,0,0,255]);\n}\n')
    # Exercise the new typed source through the extracted version-only package too.
    with (consumer / "src/lib.rs").open("a") as output:
        output.write('''
#[test]
fn packaged_compact_source_preserves_pixels_and_refusal() {
    let region = window::IntRect::from_xywh(4, 5, 2, 1).unwrap();
    let pixels = [90u8, 30, 10, 180, 5, 20, 80, 120];
    let mut data = [0u8; 8];
    let mut destination = window::WindowPixmap::new(&mut data, 16, 16, region, window::WindowBudget::new(65536)).unwrap();
    let plan = destination.plan_nearest_layer(4, 5, 2, 1, window::WindowBudget::new(65536)).unwrap().unwrap();
    let source = window::WindowSourceRef::new(&pixels, 2, 1, plan.source_window()).unwrap();
    destination.draw_nearest_layer(&plan, source, 1.0, window::BlendMode::SourceOver).unwrap();
    assert_eq!(data, pixels);
    assert!(window::WindowSourceRef::new(&pixels[..4], 2, 1, plan.source_window()).is_err());
}
''')
    with (consumer / "src/lib.rs").open("a") as output:
        output.write('''
#[test]
fn packaged_region_api_preserves_exact_pixels_and_sparse_sources() {
    let html = "<body style='margin:0'><div style='width:1024px;height:1024px;background-image:linear-gradient(red,blue);background-size:900px 900px'></div></body>";
    let scene = turbo_dom_raster::PreparedScreenshot::new(html,"",turbo_dom_raster::Viewport{width:1024,height:1024},&turbo_dom_raster::ImageAssets::new(),&turbo_dom_raster::ScreenshotOptions::default());
    let rect = turbo_dom_raster::ScreenshotRect{x:895.,y:895.,width:16.,height:16.};
    let expected=scene.region(rect).unwrap().unwrap();
    let painted=scene.paint_region(rect).unwrap().unwrap();
    assert_eq!(painted.region.image,expected.image);
    assert_eq!(painted.allocations.output_bytes,1024);
    assert_eq!(painted.allocations.returned_bytes,1024);
    assert_eq!(painted.allocations.source_requested_pixels,256);
    assert!(painted.allocations.peak_bytes<65536);
}
''')
    (consumer / "tests").mkdir()
    for name in ("filtered.rs", "sparse.rs"):
        shutil.copyfile(ROOT / "crates/turbo-dom-tiny-skia/tests/compact_source" / name, consumer / "tests" / name)
    run(["cargo", "test", "--offline", "-j1", "--", "--test-threads=1"], out / "consumer.log", consumer, env)
    run(["cargo", "tree", "--offline", "--prefix", "none"], out / "consumer-tree.txt", consumer, env)
    lock = tomllib.loads((consumer / "Cargo.lock").read_text())
    own_names = {a["name"] for a in archives}
    own = [p for p in lock["package"] if p["name"] in own_names]
    assert len(own) == len(archives)
    assert all(p["source"].startswith("registry+") for p in own)
    expected = {a["name"]: a["sha256"] for a in archives}
    assert all(p["checksum"] == expected[p["name"]] for p in own)
    assert any(p["name"] == "tiny-skia" for p in lock["package"])
    receipt = {"verified_archives": archives, "version_only_raster_consumer_passed": True,
               "stock_svg_pixel_passed": True, "filtered_source_controls_passed": True,
               "sparse_source_controls_passed": True, "public_region_api_exact_and_bounded_passed": True, "local_registry_source": "isolated directory source, no publication",
               "packages": own, "registry_published": False}
    (out / "RESULT.json").write_text(json.dumps(receipt, indent=2) + "\n")
    print(json.dumps(receipt, indent=2))


if __name__ == "__main__":
    main()
