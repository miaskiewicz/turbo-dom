#!/usr/bin/env python3
"""Resolve native Linux ARM64 GN tools; never execute Chromium's x64 SDK."""
import argparse
import hashlib
import json
import os
import re
import subprocess
import tempfile
from pathlib import Path


def output(*args):
    return subprocess.check_output(args, text=True).strip()


def stdlib_adjustments(source, libdir):
    text = (source / "build/rust/std/BUILD.gn").read_text()
    # Read only the pinned file's literal lists, before GN applies adjustments.
    initial = text.split("stdlib_files -= removed_rust_stdlib_libs", 1)[0]
    lists = re.findall(r"stdlib_files \+?= \[(.*?)\]", initial, re.S)
    if len(lists) != 3:
        raise ValueError("unexpected pinned Linux stdlib GN declarations")
    for name in ("skip_stdlib_files", "stdlib_test_files"):
        match = re.search(rf"{name} = \[(.*?)\]", text, re.S)
        if not match:
            raise ValueError(f"missing pinned {name}")
        lists.append(match.group(1))
    expected = set(re.findall(r'"([a-z0-9_]+)"', "\n".join(lists)))
    actual = set()
    for path in libdir.glob("lib*.rlib"):
        match = re.fullmatch(r"lib(.+)-[0-9a-f]+\.rlib", path.name)
        if not match:
            raise ValueError(f"unexpected native stdlib archive: {path.name}")
        actual.add(match.group(1))
    if not {"std", "core", "alloc", "compiler_builtins"} <= actual:
        raise ValueError("native Rust standard library is incomplete")
    return sorted(actual - expected), sorted(expected - actual)


def require_arm64_elf(path):
    # Validate ELF e_machine before invoking any downloaded or selected tool.
    with Path(path).open("rb") as stream:
        header = stream.read(20)
    if len(header) != 20 or header[:6] != b"\x7fELF\x02\x01" or header[18:20] != b"\xb7\x00":
        raise ValueError(f"not a native little-endian ARM64 ELF tool: {path}")


def digest(path):
    with Path(path).open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def gn_literal(value):
    # GN interpolates $ even within quoted strings; JSON quoting alone is not
    # sufficient for paths/version text obtained from host tools.
    if isinstance(value, str):
        if any(ord(char) < 32 for char in value):
            raise ValueError("control characters are not supported in GN arguments")
        return json.dumps(value, ensure_ascii=False).replace("$", "\\$")
    if isinstance(value, list):
        return "[" + ", ".join(gn_literal(item) for item in value) + "]"
    raise ValueError("unexpected GN argument type")


def bindgen_libclang(bindgen_root, expected):
    staged = bindgen_root / "lib/libclang.so"
    if not staged.is_file():
        raise ValueError("native bindgen prefix libclang is missing")
    require_arm64_elf(staged)
    if digest(staged) != digest(expected):
        raise ValueError("native bindgen prefix libclang differs from LLVM")
    return staged



def bindgen_headers(source, bindgen_root, llvm_root, target="aarch64-unknown-linux-gnu"):
    """Validate the same native libclang/header selection used by Cargo bindgen."""
    clang = llvm_root / "bin/clang"
    resource = Path(output(str(clang), "-print-resource-dir"))
    if not resource.is_absolute() or not resource.is_dir():
        raise ValueError("native Clang resource directory is missing")
    headers = [resource / "include" / name for name in ("stdint.h", "stddef.h", "limits.h")]
    if any(not path.is_file() for path in headers):
        raise ValueError("native Clang builtin headers are incomplete")
    env = dict(os.environ, CLANG_PATH=str(clang), LIBCLANG_PATH=str(llvm_root / "lib"))
    with tempfile.TemporaryDirectory(prefix="v8-native-bindgen-") as temporary:
        header = Path(temporary) / "integer-types.hpp"
        header.write_text("#include <cstdint>\n#include <cstddef>\n"
                          "static_assert(sizeof(void*) == 8);\n"
                          "static_assert(sizeof(std::uintptr_t) == 8);\n"
                          "static_assert(sizeof(std::uint64_t) == 8);\n"
                          "static_assert(sizeof(std::size_t) == 8);\n"
                          "constexpr unsigned TURBO_V8_POINTER_BYTES = sizeof(void*);\n")
        command = [str(bindgen_root / "bin/bindgen"), str(header),
                   "--allowlist-var", "TURBO_V8_POINTER_BYTES", "--no-layout-tests", "--formatter", "none", "--",
                   "-x", "c++", "-std=c++20", "--target=" + target, "-nostdinc++",
                   # Chromium's __config_site deliberately leaves this to GN.
                   # Match its existing default, not an unhardened header mode.
                   "-D_LIBCPP_HARDENING_MODE=_LIBCPP_HARDENING_MODE_EXTENSIVE",
                   "-isystem" + str(source / "buildtools/third_party/libc++"),
                   "-isystem" + str(source / "third_party/libc++/src/include"),
                   "-isystem" + str(source / "third_party/libc++abi/src/include"),
                   "-resource-dir=" + str(resource)]
        smoke = subprocess.check_output(command, env=env, text=True)
    # Clang must actually consume the header, not merely report its version.
    if not re.search(r"\bpub\s+const\s+TURBO_V8_POINTER_BYTES\s*:\s*[^;=]+\s*=\s*8\s*;", smoke):
        raise ValueError("native bindgen header smoke did not establish the native pointer width: " + repr(smoke[:2000]))
    return resource, headers, hashlib.sha256(smoke.encode()).hexdigest()

def configure(source, bindgen_root, llvm_root, receipt):
    cargo_rustc = output("rustup", "which", "rustc")
    require_arm64_elf(cargo_rustc)
    cargo_rust_identity = output(cargo_rustc, "-vV")
    if "host: aarch64-unknown-linux-gnu" not in cargo_rust_identity:
        raise ValueError("Cargo compiler is not native ARM64")
    rustc = output("rustup", "which", "--toolchain", "1.99.0", "rustc")
    require_arm64_elf(rustc)
    identity = output(rustc, "-vV")
    if "host: aarch64-unknown-linux-gnu" not in identity:
        raise ValueError("Linux ARM64 SDK requires a native ARM64 Rust compiler")
    version = output(rustc, "--version")
    sysroot = output(rustc, "--print", "sysroot")
    libdir = Path(output(rustc, "--print", "target-libdir"))
    added, removed = stdlib_adjustments(source, libdir)
    clang = str(llvm_root / "bin/clang")
    require_arm64_elf(clang)
    require_arm64_elf(bindgen_root / "bin/bindgen")
    require_arm64_elf(bindgen_root / "bin/rustfmt")
    if "clang version 24." not in output(clang, "--version"):
        raise ValueError("Chrome 158 ARM64 source recipe requires native LLVM 24")
    if "aarch64" not in output(clang, "-dumpmachine"):
        raise ValueError("LLVM compiler is not native ARM64")
    if output(str(bindgen_root / "bin/bindgen"), "--version") != "bindgen 0.72.0":
        raise ValueError("native GN bindgen must be 0.72.0")
    output(str(bindgen_root / "bin/rustfmt"), "--version")
    libclang = llvm_root / "lib/libclang.so"
    if not libclang.is_file():
        raise ValueError("native LLVM libclang is missing")
    require_arm64_elf(libclang)
    staged_libclang = bindgen_libclang(bindgen_root, libclang)
    resource, builtin_headers, header_smoke = bindgen_headers(source, bindgen_root, llvm_root)
    values = {
        "clang_version": "24", "rust_sysroot_absolute": sysroot,
        # A real nonempty revision avoids an empty --rustc-revision argument.
        "rustc_version": version, "rust_bindgen_root": str(bindgen_root),
        "added_rust_stdlib_libs": added, "removed_rust_stdlib_libs": removed,
        "v8_metagen_libclang_so": str(libclang),
        "v8_metagen_libclang_bindings_dir": "/usr/lib/python3/dist-packages",
    }
    artifacts = [Path(cargo_rustc), Path(rustc), Path(clang), libclang, staged_libclang,
                 bindgen_root / "bin/bindgen", bindgen_root / "bin/rustfmt"]
    for tool in ("ld.lld", "llvm-ar"):
        path = llvm_root / "bin" / tool
        require_arm64_elf(path)
        artifacts.append(path)
    builtins = llvm_root / "lib/clang/24/lib/aarch64-unknown-linux-gnu/libclang_rt.builtins.a"
    if not builtins.is_file():
        raise ValueError("native compiler-rt builtins archive is missing")
    artifacts.append(builtins)
    # These pure Python modules are loaded by the V8 metagen process.
    bindings = Path("/usr/lib/python3/dist-packages/clang")
    modules = sorted(bindings.glob("*.py"))
    if not (bindings / "cindex.py").is_file():
        raise ValueError("native libclang Python bindings are missing")
    artifacts.extend(modules)
    artifacts.extend(builtin_headers)
    artifacts.extend(sorted(libdir.glob("lib*.rlib")))
    receipt.parent.mkdir(parents=True, exist_ok=True)
    receipt.write_text(json.dumps({
        "rust_identity": identity, "cargo_rust_identity": cargo_rust_identity, "rust_sysroot": sysroot,
        "clang_identity": output(clang, "--version"),
        "bindgen_identity": output(str(bindgen_root / "bin/bindgen"), "--version"),
        "gn_args": values,
        "bindgen_resource_dir": str(resource),
        "bindgen_header_smoke_sha256": header_smoke,
        "inherited_gn_args": os.environ.get("GN_ARGS", ""),
        "sha256": {str(path): digest(path) for path in artifacts},
    }, indent=2) + "\n")
    return " ".join(f"{key}={gn_literal(value)}" for key, value in values.items())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--receipt", type=Path, required=True)
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--bindgen-root", type=Path, required=True)
    parser.add_argument("--llvm-root", type=Path, default=Path("/usr/lib/llvm-24"))
    args = parser.parse_args()
    print(configure(args.source.resolve(), args.bindgen_root.resolve(), args.llvm_root.resolve(), args.receipt.resolve()))


if __name__ == "__main__":
    main()
