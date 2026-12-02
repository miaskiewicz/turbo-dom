"""Guards for the Ubuntu 22.04 x64 SDK recovery, independent of host tools."""
import importlib.util
import tempfile
import unittest
from pathlib import Path

SPEC = importlib.util.spec_from_file_location("linux_abi", Path(__file__).with_name("linux_abi_158.py"))


class LinuxAbi(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.abi = importlib.util.module_from_spec(SPEC)
        SPEC.loader.exec_module(cls.abi)

    def test_require_exact_build_baseline(self):
        self.abi.require_baseline({'ID': 'ubuntu', 'VERSION_ID': '22.04'}, 'x86_64', 'glibc 2.35')
        for release, arch, libc in [
            ({'ID': 'ubuntu', 'VERSION_ID': '24.04'}, 'x86_64', 'glibc 2.39'),
            ({'ID': 'ubuntu', 'VERSION_ID': '22.04'}, 'aarch64', 'glibc 2.35'),
            ({'ID': 'ubuntu', 'VERSION_ID': '22.04'}, 'x86_64', 'glibc 2.38'),
            ({'ID': 'debian', 'VERSION_ID': '22.04'}, 'x86_64', 'glibc 2.35'),
            ({'ID': 'ubuntu', 'VERSION_ID': '22.04'}, 'x86_64', 'unknown'),
        ]:
            with self.subTest(release=release, arch=arch, libc=libc), self.assertRaises(ValueError):
                self.abi.require_baseline(release, arch, libc)

    def test_effective_gn_args_use_host_headers(self):
        self.abi.require_gn_args('target_cpu = "x64"\nuse_sysroot = false\n')
        for text in ['', 'use_sysroot = true', 'use_sysroot = false\nuse_sysroot = true',
                     'use_sysroot = false\nsysroot = "/other/headers"',
                     '# use_sysroot = false\n', 'use_sysroot = false\ntarget_cpu = "arm64"']:
            with self.subTest(text=text), self.assertRaises(ValueError):
                self.abi.require_gn_args(text)

    def test_archive_undefined_symbols_fail_closed(self):
        self.abi.require_symbols('file.o:\nstrtol U\nmemcpy U\n')
        for text in ['', 'file.o:\n', '__isoc23_strtol U', '__isoc23_strtoll U',
                     '__isoc23_strtoull U', '__isoc23_sscanf U', 'strtol U\n__isoc23_strtol U']:
            with self.subTest(text=text), self.assertRaises(ValueError):
                self.abi.require_symbols(text)

    def test_reject_missing_symlink_empty_archive(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            archive = root / 'librusty_v8.a'
            for path in [archive, root]:
                with self.assertRaises(ValueError):
                    self.abi.require_archive(path)
            archive.write_bytes(b'')
            with self.assertRaises(ValueError):
                self.abi.require_archive(archive)
            archive.write_bytes(b'!<arch>\n')
            self.abi.require_archive(archive)
            link = root / 'link.a'
            link.symlink_to(archive)
            with self.assertRaises(ValueError):
                self.abi.require_archive(link)


if __name__ == '__main__':
    unittest.main()
