#!/usr/bin/env python3
"""Generate the V8 15.8 fork candidate from checksum-pinned upstream source.

The upstream 158 binding source is unpublished. Its GitHub archive contains no
native V8 submodule or SDK. A consumer build must supply the separately built,
matching static archive and generated Rust binding; this script never relabels
an older prebuilt artifact.
"""

import argparse
import hashlib
import json
import re
import shutil
import subprocess
import tarfile
import tempfile
import tomllib
import urllib.request
from pathlib import Path, PurePosixPath
from native_source_identity import require_clean_checkout

ROOT = Path(__file__).resolve().parents[1]
PINS_PATH = ROOT / "pins-158.json"
DOWNLOAD = ROOT / ".download"
OUTPUT = ROOT / "crate"
PATCHES = ("rusty-v8-158.patch", "timezone-override-rusty-v8-158.patch",
           "archive-policy-v8-158.patch")
OWN_TESTS = (
    "interceptor_should_throw", "release_v8_teardown", "weak_teardown",
    "fork_marker", "incumbent_context", "window_proxy", "code_generation",
    "task_callbacks", "timezone_override", "chrome_158_identity",
)
REMOVE = ("Cargo.lock", "rust-toolchain.toml", ".gitmodules")


class GenerationError(Exception):
    pass


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def tree_digest(tree):
    return sha256("".join(f"{name}\0{sha256(data)}\n" for name, data in sorted(tree.items())).encode())


def files(directory):
    result = {}
    for path in sorted(directory.rglob("*")):
        if path.is_symlink():
            raise GenerationError(f"unexpected symlink: {path}")
        if path.is_file():
            result[path.relative_to(directory).as_posix()] = path.read_bytes()
    return result


def source_archive(pins, supplied=None, download=False):
    spec = pins["source"]
    path = supplied or DOWNLOAD / spec["archive"]
    if not path.exists():
        if not download:
            raise GenerationError(f"missing pinned source archive: {path}")
        with urllib.request.urlopen(spec["url"], timeout=120) as response:
            data = response.read(64 * 1024 * 1024 + 1)
        if len(data) > 64 * 1024 * 1024:
            raise GenerationError("source archive exceeds 64 MiB")
        if sha256(data) != spec["sha256"]:
            raise GenerationError("downloaded source archive hash differs")
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    if path.is_symlink() or sha256(path.read_bytes()) != spec["sha256"]:
        raise GenerationError("source archive hash differs")
    return path


def verify_native_patches(pins):
    for field, digest_field in (
        ("deno_patch", "deno_patch_sha256"),
        ("timezone_patch", "timezone_patch_sha256"),
        ("clt_build_patch", "clt_build_patch_sha256"),
    ):
        spec = pins["v8"]
        actual = sha256((ROOT / "patches" / spec[field]).read_bytes())
        if actual != spec[digest_field]:
            raise GenerationError(f"native patch hash differs: {spec[field]}")


def extract(archive, pins):
    spec = pins["source"]
    prefix = spec["prefix"]
    included = set(spec["included_directories"])
    tree = {}
    with tarfile.open(archive, "r:gz") as package:
        for member in package:
            if member.isdir():
                continue
            if not member.isfile():
                raise GenerationError(f"unexpected archive entry: {member.name}")
            path = PurePosixPath(member.name)
            if path.is_absolute() or ".." in path.parts or not path.parts or path.parts[0] != prefix:
                raise GenerationError(f"unsafe archive entry: {member.name}")
            relative = PurePosixPath(*path.parts[1:])
            if not relative.parts or (len(relative.parts) > 1 and relative.parts[0] not in included):
                continue
            tree[str(relative)] = package.extractfile(member).read()
    if tree_digest(tree) != spec["extracted_tree_sha256"] or len(tree) != spec["extracted_files"]:
        raise GenerationError("upstream source tree differs from pins")
    return tree


def manifest(source, pins):
    parsed = tomllib.loads(source)
    package = parsed["package"]
    if package["name"] != "v8" or package["version"] != pins["upstream_version"]:
        raise GenerationError("unexpected upstream Cargo package identity")
    if "links" in package or '  "LICENSE*",\n' not in source:
        raise GenerationError("upstream manifest layout changed")
    if {test["name"] for test in parsed.get("test", [])} != {"build"}:
        raise GenerationError("upstream test target layout changed")
    text = source.replace('  "LICENSE*",\n', "", 1)
    package_start, remainder = text.split("[package]\n", 1)
    body, rest = remainder.split("\n[profile.dev]", 1)
    for field, value in (
        ("name", pins["package"]), ("version", pins["version"]),
        ("description", pins["description"]), ("repository", pins["repository"]),
    ):
        body, count = re.subn(rf'(?m)^{field} = ".*"$', f'{field} = {json.dumps(value)}', body, count=1)
        if count != 1:
            raise GenerationError(f"upstream package field changed: {field}")
    body += f'\nlinks = "rusty_v8"\nrust-version = "{pins["rust_version"]}"\nautotests = false\nautobenches = false\n'
    text = package_start + "[package]\n" + body + "\n[profile.dev]" + rest
    if '[workspace]\nmembers = ["examples/android"]' not in text:
        raise GenerationError("upstream workspace layout changed")
    text = text.replace('[workspace]\nmembers = ["examples/android"]',
                        '[workspace]\nmembers = []', 1)
    for name in ("function", "string_read", "string_encode"):
        bench = f'[[bench]]\nname = "{name}"\npath = "benches/{name}.rs"\nharness = false\n\n'
        if text.count(bench) != 1:
            raise GenerationError(f"upstream bench layout changed: {name}")
        text = text.replace(bench, "", 1)
    text += '\n[lib]\nname = "v8"\npath = "src/lib.rs"\n'
    for name in OWN_TESTS:
        text += f'\n[[test]]\nname = "{name}"\npath = "tests/{name}.rs"\n'
    text += (
        "\n[package.metadata.turbo-dom-v8]\n"
        f'upstream-version = "{pins["upstream_version"]}"\n'
        f'upstream-revision = "{pins["source"]["commit"]}"\n'
        f'chrome-v8-revision = "{pins["v8"]["chrome_revision"]}"\n'
        f'patched-v8-revision = "{pins["v8"]["patched_revision"]}"\n'
    )
    result = tomllib.loads(text)
    if result["package"]["name"] != pins["package"] or result["package"]["links"] != "rusty_v8":
        raise GenerationError("generated manifest identity differs")
    return text


def generate(archive, pins, destination, update=False):
    tree = extract(archive, pins)
    for name, data in tree.items():
        path = destination / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    for name in REMOVE:
        (destination / name).unlink(missing_ok=True)
    for name in PATCHES:
        patch = ROOT / "patches" / name
        digest = sha256(patch.read_bytes())
        if not update and digest != pins["patches"][name]:
            raise GenerationError(f"patch hash differs: {name}")
        subprocess.run(["git", "apply", str(patch)], cwd=destination, check=True)
    cargo = destination / "Cargo.toml"
    # Text-mode writes translate LF to CRLF on Windows and change the pinned tree.
    cargo.write_bytes(manifest(cargo.read_bytes().decode("utf-8"), pins).encode("utf-8"))
    for name in OWN_TESTS:
        shutil.copyfile(ROOT / "tests" / f"{name}.rs", destination / "tests" / f"{name}.rs")
    shutil.copyfile(ROOT / "README-158.md", destination / "README.md")
    shutil.copyfile(ROOT / "rustfmt.toml", destination / "rustfmt.toml")
    result = files(destination)
    record = {"files": len(result), "tree_sha256": tree_digest(result),
              "key_files": {name: sha256(result[name]) for name in pins["generated"]["key_files"]}}
    if update:
        pins["patches"] = {name: sha256((ROOT / "patches" / name).read_bytes()) for name in PATCHES}
        pins["generated"] = record
    elif record != pins["generated"]:
        raise GenerationError("generated crate differs from pins")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", type=Path)
    parser.add_argument("--download", action="store_true")
    parser.add_argument("--output", type=Path, default=OUTPUT)
    parser.add_argument("--native-source", type=Path,
                        help="verify the source-build checkout uses the generated C++ binding")
    parser.add_argument("--mac-sdk", type=Path,
                        help="verify the matching macOS arm64 GN output archive and binding")
    parser.add_argument("--mac-sdk-variant", choices=("default", "simdutf"),
                        default="default", help="select the recorded macOS SDK variant")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--write", action="store_true")
    mode.add_argument("--check", action="store_true")
    parser.add_argument("--update-pins", action="store_true")
    args = parser.parse_args()
    if args.update_pins and not args.write:
        parser.error("--update-pins requires --write")
    pins = json.loads(PINS_PATH.read_text())
    verify_native_patches(pins)
    archive = source_archive(pins, args.archive, args.download)
    with tempfile.TemporaryDirectory(prefix="turbo-dom-v8-158-") as temporary:
        generated = generate(archive, pins, Path(temporary), args.update_pins)
        if args.native_source:
            native_binding = args.native_source / "src" / "binding.cc"
            if sha256(native_binding.read_bytes()) != sha256(generated["src/binding.cc"]):
                raise GenerationError("native source C++ binding differs from generated crate")
            revision = subprocess.check_output(
                ["git", "-C", str(args.native_source / "v8"), "rev-parse", "HEAD^{tree}"],
                text=True,
            ).strip()
            if revision != pins["v8"]["patched_tree"]:
                raise GenerationError("native source V8 tree differs from pins")
            require_clean_checkout(args.native_source / "v8", "V8")
            icu_revision = subprocess.check_output(
                ["git", "-C", str(args.native_source / "third_party" / "icu"),
                 "rev-parse", "HEAD"], text=True,
            ).strip()
            if icu_revision != pins["v8"]["icu_v8_deps_revision"]:
                raise GenerationError("native source ICU revision differs from V8 DEPS pin")
            require_clean_checkout(args.native_source / "third_party" / "icu", "ICU")
        if args.mac_sdk:
            sdk = pins["sdk_mac_arm64_simdutf" if args.mac_sdk_variant == "simdutf"
                       else "sdk_mac_arm64"]
            archive = args.mac_sdk / "obj" / "librusty_v8.a"
            binding = args.mac_sdk / "src_binding.rs"
            if sha256(archive.read_bytes()) != sdk["archive_sha256"]:
                raise GenerationError("macOS arm64 SDK archive hash differs")
            if sha256(binding.read_bytes()) != sdk["src_binding_sha256"]:
                raise GenerationError("macOS arm64 SDK Rust binding hash differs")
            symbols = subprocess.check_output(["nm", "-g", str(archive)], text=True)
            if "_v8__Isolate__SetTimeZoneOverride" not in symbols:
                raise GenerationError("timezone override C++ shim absent from SDK")
        if args.write:
            args.output.mkdir(parents=True, exist_ok=True)
            for path in args.output.iterdir():
                if path.name not in {"Cargo.lock", "target"}:
                    shutil.rmtree(path) if path.is_dir() else path.unlink()
            for name, data in generated.items():
                path = args.output / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data)
            if args.update_pins:
                PINS_PATH.write_text(json.dumps(pins, indent=2) + "\n")
        else:
            if not args.output.is_dir():
                raise GenerationError("generated output directory is missing")
            actual = files(args.output)
            actual.pop("Cargo.lock", None)
            if actual != generated:
                raise GenerationError("generated output directory differs")
    print(f"Verified turbo-dom-v8 {pins['version']} from {pins['source']['commit']}")


if __name__ == "__main__":
    main()
