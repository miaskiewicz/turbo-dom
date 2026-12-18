#!/usr/bin/env python3
"""Install the audited LLVM mapper correction without changing coverage floors."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import time
from urllib.error import HTTPError, URLError
from urllib.request import urlopen

VERSION = "0.37.5"
SOURCE_COMMIT = "94f7cf7662e4b010009a660a03c4c5bd4a5e3b95"
SOURCE_URL = f"https://codeload.github.com/xd009642/tarpaulin/tar.gz/{SOURCE_COMMIT}"
SOURCE_SHA256 = "580544da47d6d791567bde456a9d121e70c25d6f5384ffb3b8c17382e06da14e"
PATCH_SHA256 = "bce247e98db95cec86ee890db6db71039dddeacc5a64d5ab98626c7010980327"
PATCH = Path(__file__).resolve().parents[1] / ".github/patches/tarpaulin-0.37.5-bound-struct.patch"


def digest(path):
    with Path(path).open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def verify(path, expected):
    if digest(path) != expected:
        raise RuntimeError(f"Checksum mismatch: {path}")


def download(path, url=SOURCE_URL, expected=SOURCE_SHA256, attempts=4):
    """Retry transient transport failures; never accept an unpinned archive."""
    path = Path(path)
    if path.exists():
        verify(path, expected)
        return
    temporary = path.with_suffix(path.suffix + ".part")
    for attempt in range(attempts):
        try:
            with urlopen(url, timeout=60) as response, temporary.open("wb") as output:
                shutil.copyfileobj(response, output)
            verify(temporary, expected)
            temporary.replace(path)
            return
        except (HTTPError, URLError, TimeoutError, ConnectionError) as error:
            if isinstance(error, HTTPError) and error.code not in (429, 500, 502, 503, 504):
                raise
            if attempt + 1 == attempts:
                raise
            time.sleep(2 ** attempt)
        finally:
            temporary.unlink(missing_ok=True)


def cached(install, identity):
    binary = install / "bin/cargo-tarpaulin"
    try:
        metadata = json.loads((install / "manifest.json").read_text())
        return (all(metadata.get(key) == value for key, value in identity.items())
                and metadata.get("source_analysis_tests") == "passed"
                and metadata.get("compiler_input_controls") == "passed"
                and metadata.get("unreachable_guard_controls") == "passed"
                and metadata.get("inline_cfg_controls") == "passed"
                and metadata.get("nested_cfg_controls") == "passed"
                and metadata.get("error_guard_controls") == "passed"
                and metadata.get("binary_sha256") == digest(binary))
    except (OSError, ValueError):
        return False


def tool_environment(jobs, target):
    environment = os.environ.copy()
    # Product warning/instrumentation flags must not alter this external tool.
    for key in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTDOCFLAGS", "CARGO_ENCODED_RUSTDOCFLAGS", "PYTHONOPTIMIZE"):
        environment.pop(key, None)
    environment.update(CARGO_BUILD_JOBS=str(jobs), CARGO_INCREMENTAL="0",
                       CARGO_TARGET_DIR=str(target))
    return environment


def install(args):
    verify(PATCH, PATCH_SHA256)
    target = Path(args.install_dir).resolve()
    target.mkdir(parents=True, exist_ok=True)
    rustc = subprocess.check_output(["rustc", f"+{args.toolchain}", "-vV"], text=True)
    identity = dict(version=VERSION, source_commit=SOURCE_COMMIT,
                    source_sha256=SOURCE_SHA256, patch_sha256=PATCH_SHA256,
                    installer_sha256=digest(__file__), rustc=rustc)
    if not cached(target, identity):
        with tempfile.TemporaryDirectory(prefix="tarpaulin-ci-") as temporary:
            temporary = Path(temporary)
            archive = Path(args.source_archive) if args.source_archive else temporary / "source.tar.gz"
            if args.source_archive:
                verify(archive, SOURCE_SHA256)
            else:
                download(archive)
            with tarfile.open(archive, "r:gz") as source:
                source.extractall(temporary, filter="data")
            checkout = temporary / f"tarpaulin-{SOURCE_COMMIT}"
            subprocess.run(["git", "apply", "--check", str(PATCH)], cwd=checkout, check=True)
            subprocess.run(["git", "apply", str(PATCH)], cwd=checkout, check=True)
            environment = tool_environment(args.jobs, temporary / "target")
            cargo = ["cargo", f"+{args.toolchain}"]
            # The pinned archive has no .git metadata for upstream coveralls Git tests.
            # Run both relevant suites; actual Cargo/LLVM behavior is checked below.
            for suite in ("source_analysis", "cargo::dep_info"):
                subprocess.run(cargo + ["test", "--locked", "--no-default-features",
                               "--features", "coveralls", "--lib", suite],
                               cwd=checkout, env=environment, check=True)
            subprocess.run(cargo + ["build", "--release", "--locked", "--no-default-features"],
                           cwd=checkout, env=environment, check=True)
            output = target / "bin/cargo-tarpaulin"
            output.parent.mkdir(exist_ok=True)
            shutil.copy2(temporary / "target/release/cargo-tarpaulin", output)
            controls = temporary / "compiler-input-controls"
            subprocess.run(["python3", "tests/cfg_input_controls/run_all.py", "--binary", str(output),
                            "--root", str(controls), "--out", str(controls / "evidence")],
                           cwd=checkout, env=environment, check=True)
            control_summary = json.loads((controls / "evidence/summary.json").read_text())
            if control_summary.get("binary_sha256") != digest(output) or len(control_summary.get("results", [])) != 17 or any(
                    result.get("exit_code") != result.get("expected_exit")
                    for result in control_summary.get("results", [])):
                raise RuntimeError("Compiler input controls did not qualify the installed binary")
            (target / "compiler-input-controls.json").write_text(json.dumps(control_summary, indent=2) + "\n")
            guards = temporary / "unreachable-guard-controls"
            subprocess.run(["python3", "tests/unreachable_guard_controls.py", "--binary", str(output),
                            "--root", str(guards), "--out", str(guards / "evidence")],
                           cwd=checkout, env=environment, check=True)
            guard_summary = json.loads((guards / "evidence/summary.json").read_text())
            if guard_summary.get("binary_sha256") != digest(output) or len(guard_summary.get("results", [])) != 4 or any(
                    result.get("exit_code") != result.get("expected_exit")
                    for result in guard_summary.get("results", [])):
                raise RuntimeError("Exact guard controls did not qualify the installed binary")
            for result in guard_summary["results"]:
                report = json.loads((guards / "evidence" / result["name"] / "tarpaulin-report.json").read_text())
                result["covered"] = report["covered"]
                result["coverable"] = report["coverable"]
                result["records"] = [dict(path=file["path"], **trace) for file in report["files"] for trace in file["traces"]]
            (target / "unreachable-guard-controls.json").write_text(json.dumps(guard_summary, indent=2) + "\n")
            inline = temporary / "inline-cfg-controls"
            subprocess.run(["python3", "tests/inline_cfg_controls.py", "--binary", str(output),
                            "--root", str(inline), "--out", str(inline / "evidence")],
                           cwd=checkout, env=environment, check=True)
            inline_summary = json.loads((inline / "evidence/summary.json").read_text())
            if inline_summary.get("binary_sha256") != digest(output) or len(inline_summary.get("results", [])) != 12 or any(
                    result.get("exit_code") != result.get("expected_exit")
                    for result in inline_summary.get("results", [])):
                raise RuntimeError("Inline cfg controls did not qualify the installed binary")
            (target / "inline-cfg-controls.json").write_text(json.dumps(inline_summary, indent=2) + "\n")
            nested = temporary / "nested-cfg-controls"
            subprocess.run(["python3", "tests/nested_cfg_controls.py", "--binary", str(output),
                            "--root", str(nested), "--out", str(nested / "evidence")],
                           cwd=checkout, env=environment, check=True)
            nested_summary = json.loads((nested / "evidence/summary.json").read_text())
            if nested_summary.get("binary_sha256") != digest(output) or len(nested_summary.get("results", [])) != 14 or any(
                    result.get("exit_code") != result.get("expected_exit")
                    for result in nested_summary.get("results", [])):
                raise RuntimeError("Nested cfg controls did not qualify the installed binary")
            (target / "nested-cfg-controls.json").write_text(json.dumps(nested_summary, indent=2) + "\n")
            errors = temporary / "error-guard-controls"
            subprocess.run(["python3", "tests/unreachable_error_installed_controls.py", "--binary", str(output),
                            "--root", str(errors), "--out", str(errors / "evidence")],
                           cwd=checkout, env=environment, check=True)
            error_summary = json.loads((errors / "evidence/summary.json").read_text())
            if error_summary.get("binary_sha256") != digest(output) or len(error_summary.get("results", [])) != 10 or any(
                    result.get("exit_code") != result.get("expected_exit")
                    for result in error_summary.get("results", [])):
                raise RuntimeError("Error guard controls did not qualify the installed binary")
            (target / "error-guard-controls.json").write_text(json.dumps(error_summary, indent=2) + "\n")
            metadata = dict(identity, source_analysis_tests="passed", compiler_input_controls="passed",
                            compiler_input_control_count=17, compiler_input_control_toolchain="1.98.0",
                            inline_cfg_controls="passed", inline_cfg_control_count=12,
                            nested_cfg_controls="passed", nested_cfg_control_count=14,
                            error_guard_controls="passed", error_guard_control_count=10,
                            unreachable_guard_controls="passed", unreachable_guard_control_count=4,
                            binary_sha256=digest(output))
            manifest = target / "manifest.json.part"
            manifest.write_text(json.dumps(metadata, indent=2) + "\n")
            manifest.replace(target / "manifest.json")
    binary = target / "bin/cargo-tarpaulin"
    version = subprocess.check_output([str(binary), "--version"], text=True).strip()
    if version != f"tarpaulin {VERSION}":
        raise RuntimeError(f"Unexpected tool version: {version}")
    if os.environ.get("GITHUB_PATH"):
        with open(os.environ["GITHUB_PATH"], "a") as output:
            output.write(str(binary.parent) + "\n")
    print(f"Installed {version}; source {SOURCE_COMMIT}; mapper patch {PATCH_SHA256}")
    print(f"Binary provenance: {target / 'manifest.json'}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--install-dir", required=True)
    parser.add_argument("--toolchain", default="1.98.0")
    parser.add_argument("--source-archive", help="Offline source archive; same checksum required")
    parser.add_argument("--jobs", type=int, default=2)
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("--jobs must be positive")
    install(args)


if __name__ == "__main__":
    main()
