#!/usr/bin/env python3
"""Lightweight causal native-tool selection controls (no V8 compilation)."""
import importlib.util
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

SPEC = importlib.util.spec_from_file_location("native_linux_158", Path(__file__).with_name("native_linux_158.py"))
SDK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(SDK)
GN = '''stdlib_files = [ "std", "core", "alloc", "compiler_builtins" ]
if (!is_win) { stdlib_files += [ "libc" ] }
if (toolchain_for_rust_host_build_tools) { stdlib_files += [ "proc_macro" ] }
stdlib_files -= removed_rust_stdlib_libs
skip_stdlib_files = [ "rustc_std_workspace_core" ]
stdlib_test_files = [ "test" ]
'''


def elf(path, machine=183):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(b"\x7fELF\x02\x01" + bytes(12) + machine.to_bytes(2, "little"))
    return path


class NativeTools(unittest.TestCase):
    def test_gn_dollar_is_literal(self):
        self.assertEqual(SDK.gn_literal('/tmp/a$b'), '"/tmp/a\\$b"')
        self.assertEqual(SDK.gn_literal(["a$b"]), '["a\\$b"]')

    def test_gn_unicode_and_controls(self):
        self.assertEqual(SDK.gn_literal("/tmp/é"), '"/tmp/é"')
        with self.assertRaisesRegex(ValueError, "control characters"):
            SDK.gn_literal("/tmp/a\n")

    def test_x64_rejected_before_execution(self):
        with tempfile.TemporaryDirectory() as directory:
            tool = elf(Path(directory) / "rustc", 62)
            with patch.object(SDK, "output", return_value=str(tool)) as run:
                with self.assertRaisesRegex(ValueError, "ARM64 ELF"):
                    SDK.configure(Path(directory), Path(directory), Path(directory), Path(directory) / "receipt")
            self.assertEqual(run.call_args_list, [unittest.mock.call("rustup", "which", "rustc")])

    def test_complete_native_gn_and_hashed_receipt(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "source"
            gn = source / "build/rust/std/BUILD.gn"
            gn.parent.mkdir(parents=True)
            gn.write_text(GN)
            sysroot = root / "rust"
            libdir = sysroot / "lib"
            libdir.mkdir(parents=True)
            for name in ("std", "core", "alloc", "compiler_builtins", "libc", "proc_macro", "rustc_std_workspace_core", "test", "gimli"):
                (libdir / f"lib{name}-abc.rlib").write_bytes(name.encode())
            rustc = elf(sysroot / "bin/rustc")
            cargo_rustc = elf(root / "cargo-rust/bin/rustc")
            llvm = root / "llvm"
            elf(llvm / "bin/clang")
            elf(llvm / "lib/libclang.so")
            elf(llvm / "bin/ld.lld")
            elf(llvm / "bin/llvm-ar")
            builtins = llvm / "lib/clang/24/lib/aarch64-unknown-linux-gnu/libclang_rt.builtins.a"
            builtins.parent.mkdir(parents=True)
            builtins.write_bytes(b"!<arch>\n")
            bindings = root / "python-clang"
            bindings.mkdir()
            (bindings / "cindex.py").write_text("# fixture")
            bindgen = root / "bindgen"
            elf(bindgen / "bin/bindgen")
            elf(bindgen / "bin/rustfmt")
            elf(bindgen / "lib/libclang.so")
            def run(*args):
                if args == ("rustup", "which", "rustc"): return str(cargo_rustc)
                if args[0] == str(cargo_rustc): return "rustc 1.98.0\nhost: aarch64-unknown-linux-gnu"
                if args == ("rustup", "which", "--toolchain", "1.99.0", "rustc"): return str(rustc)
                if args[0] == str(rustc):
                    return {("-vV",): "host: aarch64-unknown-linux-gnu", ("--version",): "rustc 1.99.0", ("--print", "sysroot"): str(sysroot), ("--print", "target-libdir"): str(libdir)}[args[1:]]
                if args[0].endswith("/clang"):
                    return "aarch64-unknown-linux-gnu" if args[-1] == "-dumpmachine" else "clang version 24.0.0"
                return "bindgen 0.72.0" if args[0].endswith("/bindgen") else "rustfmt 1.98.0"
            receipt = root / "receipt.json"
            original_path = SDK.Path
            def host_path(value):
                return bindings if str(value) == "/usr/lib/python3/dist-packages/clang" else original_path(value)
            with patch.object(SDK, "output", side_effect=run), patch.object(SDK, "Path", side_effect=host_path), patch.object(SDK, "bindgen_headers", return_value=(llvm / "resource", [], "a" * 64)):
                arguments = SDK.configure(source, bindgen, llvm, receipt)
            recorded = json.loads(receipt.read_text())
            self.assertIn('rustc_version="rustc 1.99.0"', arguments)
            self.assertEqual(recorded["gn_args"]["added_rust_stdlib_libs"], ["gimli"])
            self.assertEqual(recorded["gn_args"]["removed_rust_stdlib_libs"], [])
            self.assertEqual(len(recorded["sha256"]), 20)
            self.assertTrue(all(len(value) == 64 for value in recorded["sha256"].values()))
            (libdir / "libtest-abc.rlib").unlink()
            self.assertEqual(SDK.stdlib_adjustments(source, libdir), (["gimli"], ["test"]))
            (libdir / "libcore-abc.rlib").unlink()
            with self.assertRaisesRegex(ValueError, "incomplete"):
                SDK.stdlib_adjustments(source, libdir)

    def test_bindgen_prefix_requires_the_selected_native_libclang(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            expected = elf(root / "llvm/libclang.so")
            prefix = root / "bindgen"
            with self.assertRaisesRegex(ValueError, "prefix libclang is missing"):
                SDK.bindgen_libclang(prefix, expected)
            staged = elf(prefix / "lib/libclang.so", 62)
            with self.assertRaisesRegex(ValueError, "ARM64 ELF"):
                SDK.bindgen_libclang(prefix, expected)
            elf(staged)
            staged.write_bytes(staged.read_bytes() + b"different")
            with self.assertRaisesRegex(ValueError, "differs from LLVM"):
                SDK.bindgen_libclang(prefix, expected)
            staged.write_bytes(expected.read_bytes())
            self.assertEqual(SDK.bindgen_libclang(prefix, expected), staged)

    def test_header_preflight_pins_resource_and_compiler_before_binding(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            resource = root / "llvm/lib/clang/24"
            (resource / "include").mkdir(parents=True)
            for name in ("stdint.h", "stddef.h", "limits.h"):
                (resource / "include" / name).write_text("// native builtin")
            def generate(command, **kwargs):
                header = Path(command[1]).read_text()
                self.assertIn("sizeof(void*) == 8", header)
                self.assertIn("sizeof(std::uintptr_t) == 8", header)
                self.assertIn("sizeof(std::uint64_t) == 8", header)
                self.assertIn("sizeof(std::size_t) == 8", header)
                self.assertIn("-resource-dir=" + str(resource), command)
                self.assertEqual(command[command.index("--formatter") + 1], "none")
                self.assertIn("--target=aarch64-unknown-linux-gnu", command)
                self.assertIn("-D_LIBCPP_HARDENING_MODE=_LIBCPP_HARDENING_MODE_EXTENSIVE", command)
                self.assertEqual(kwargs["env"]["CLANG_PATH"], str(root / "llvm/bin/clang"))
                self.assertEqual(kwargs["env"]["LIBCLANG_PATH"], str(root / "llvm/lib"))
                return "pub const TURBO_V8_POINTER_BYTES : :: std :: os :: raw :: c_uint = 8 ;\n"
            with patch.object(SDK, "output", return_value=str(resource)), patch.object(SDK.subprocess, "check_output", side_effect=generate):
                selected, headers, fingerprint = SDK.bindgen_headers(root / "source", root / "bindgen", root / "llvm")
            self.assertEqual(selected, resource)
            self.assertEqual(len(headers), 3)
            self.assertEqual(len(fingerprint), 64)
            with patch.object(SDK, "output", return_value=str(resource)), patch.object(SDK.subprocess, "check_output", return_value="pub const TURBO_V8_POINTER_BYTES: u32 = 4;"):
                with self.assertRaisesRegex(ValueError, "pointer width"):
                    SDK.bindgen_headers(root / "source", root / "bindgen", root / "llvm")
            (resource / "include/stdint.h").unlink()
            with patch.object(SDK, "output", return_value=str(resource)), patch.object(SDK.subprocess, "check_output") as generate:
                with self.assertRaisesRegex(ValueError, "incomplete"):
                    SDK.bindgen_headers(root / "source", root / "bindgen", root / "llvm")
                generate.assert_not_called()
            with patch.object(SDK, "output", return_value="relative"):
                with self.assertRaisesRegex(ValueError, "directory"):
                    SDK.bindgen_headers(root / "source", root / "bindgen", root / "llvm")

    def test_gn_drift_fails_closed(self):
        with tempfile.TemporaryDirectory() as directory:
            source = Path(directory)
            gn = source / "build/rust/std/BUILD.gn"
            gn.parent.mkdir(parents=True)
            gn.write_text(GN.replace('stdlib_files += [ "libc" ]', 'stdlib_files += []\nstdlib_files += [ "libc" ]'))
            with self.assertRaisesRegex(ValueError, "unexpected pinned"):
                SDK.stdlib_adjustments(source, source)


if __name__ == "__main__":
    unittest.main()
