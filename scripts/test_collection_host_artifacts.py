"""Structural artifact controls. Synthetic Mach-O headers are not execution proof."""
import importlib.util
import json
from pathlib import Path
import shutil
import struct
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('collection_artifacts', ROOT / 'scripts/collection-host-artifacts.py')
a = importlib.util.module_from_spec(spec)
spec.loader.exec_module(a)


class CollectionArtifacts(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name) / 'package'
        for path in a.SOURCES.values():
            target = self.root / path
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / path, target)
        self.input = Path(self.temp.name) / 'artifacts'
        self.input.mkdir()
        data = bytearray(128)
        struct.pack_into('<IIIIII', data, 0, 0xFEEDFACF, 0x0100000C, 0, 8, 1, 24)
        struct.pack_into('<IIIIII', data, 32, 0x32, 24, 1, (13 << 16) | (5 << 8), 0, 0)
        self.binary = self.input / a.STEM
        self.binary.write_bytes(data + b'NOT AN EXECUTABLE NATIVE ADDON - STRUCTURAL TEST ONLY')
        self.receipt = self.input / (a.STEM + '.json')
        self.good = {'scope': a.SCOPE, 'available': True, 'apiVersion': 2, 'node': 'v26.11.0', 'v8': '14.6.202.34-node.37',
                     'nodeAbi': '147', 'target': 'darwin-arm64', 'pointerCompression': 0, 'sandbox': 0, 'macosDeploymentTarget': '13.5',
                     'nodeExecutableSha256': '0' * 64, 'binarySha256': a.digest(self.binary), 'compilerVersion': 'structural fixture',
                     'command': ['/usr/bin/clang++', '-isysroot', '/sdk', '-mmacosx-version-min=13.5'], 'sdkPath': '/sdk',
                     'headerSha256': {name: '0' * 64 for name in a.HEADERS},
                     'controls': {'immutableExports': True, 'actualNativeWrapper': True, 'ordinaryObjectRejected': True},
                     **{key: a.digest(self.root / path) for key, path in a.SOURCES.items()}}
        self.receipt.write_text(json.dumps(self.good))

    def test_exact_qualified_inventory_copies_no_other_package_payload(self):
        sentinel = self.root / 'native-css/existing.node'
        sentinel.parent.mkdir()
        sentinel.write_bytes(b'untouched')
        self.assertEqual(a.bundle(self.input, self.root)['scope'], 'complete qualified inventory; darwin-arm64 only')
        self.assertEqual(sentinel.read_bytes(), b'untouched')
        self.assertEqual(set(a.artifact_map(self.root / 'native-collections')), a.NAMES)
        with self.assertRaisesRegex(ValueError, 'refusing replacement'):
            a.bundle(self.input, self.root)

    def test_missing_extra_duplicate_and_wrong_target_refuse_before_copy(self):
        self.receipt.unlink()
        with self.assertRaisesRegex(ValueError, 'inventory mismatch'):
            a.bundle(self.input, self.root)
        self.receipt.write_text(json.dumps(self.good))
        extra = self.input / 'collection-host.node-v147.linux-x64-gnu.node'
        extra.write_bytes(b'foreign')
        with self.assertRaisesRegex(ValueError, 'inventory mismatch'):
            a.bundle(self.input, self.root)
        extra.unlink()
        nested = self.input / 'duplicate'
        nested.mkdir()
        shutil.copyfile(self.receipt, nested / self.receipt.name)
        with self.assertRaisesRegex(ValueError, 'duplicate'):
            a.bundle(self.input, self.root)
        self.assertFalse(any((self.root / 'native-collections').glob('*.node')))

    def test_metadata_sources_controls_and_build_inputs_are_required(self):
        mutations = {'scope': 'unbounded', 'available': False, 'apiVersion': True, 'node': 'v22.0.0', 'nodeAbi': '127',
                     'v8': 'wrong', 'target': 'linux-x64-gnu', 'pointerCompression': False, 'sandbox': True,
                     'nodeExecutableSha256': 'bad', 'binarySha256': '0' * 64, 'compilerVersion': '', 'command': [],
                     'sdkPath': '/other', 'macosDeploymentTarget': '27.2', 'headerSha256': {}, 'controls': {'immutableExports': True},
                     **{key: '0' * 64 for key in a.SOURCES}}
        for key, value in mutations.items():
            with self.subTest(key=key):
                self.receipt.write_text(json.dumps({**self.good, key: value}))
                with self.assertRaises(ValueError):
                    a.bundle(self.input, self.root)
        self.receipt.write_text(json.dumps({**self.good, 'extra': True}))
        with self.assertRaisesRegex(ValueError, 'fields mismatch'):
            a.bundle(self.input, self.root)

    def test_binary_header_and_content_are_independently_checked(self):
        self.binary.write_bytes(b'wrong binary')
        self.receipt.write_text(json.dumps({**self.good, 'binarySha256': a.digest(self.binary)}))
        with self.assertRaisesRegex(ValueError, 'machine mismatch'):
            a.bundle(self.input, self.root)

    def test_actual_deployment_command_cannot_be_forged_by_receipt(self):
        original = self.binary.read_bytes()
        for mutate in [lambda data: struct.pack_into('<I', data, 44, (27 << 16) | (2 << 8)),
                       lambda data: struct.pack_into('<I', data, 16, 0),
                       lambda data: struct.pack_into('<I', data, 36, 0),
                       lambda data: struct.pack_into('<I', data, 40, 2)]:
            data = bytearray(original)
            mutate(data)
            self.binary.write_bytes(data)
            self.receipt.write_text(json.dumps({**self.good, 'binarySha256': a.digest(self.binary)}))
            with self.assertRaises(ValueError):
                a.bundle(self.input, self.root)

    def test_inventory_cannot_expand_scope_or_abi(self):
        path = self.root / a.PLAN
        original = json.loads(path.read_text())
        for change in [{'apiVersion': True}, {'nodeAbi': '127'}, {'targets': ['darwin-arm64', 'linux-x64-gnu']}, {'sandbox': False}]:
            path.write_text(json.dumps({**original, **change}))
            with self.assertRaises(ValueError):
                a.read_plan(self.root)

    def test_json_and_symlink_boundaries_fail_closed(self):
        for body in ['{"x":1,"x":2}', '{"x":NaN}', '']:
            self.receipt.write_text(body)
            with self.assertRaises(ValueError):
                a.bundle(self.input, self.root)
        self.receipt.write_text(json.dumps(self.good))
        link = self.input / 'linked.node'
        link.symlink_to(self.binary)
        with self.assertRaisesRegex(ValueError, 'symlink'):
            a.bundle(self.input, self.root)
        link.unlink()
        destination = self.root / 'native-collections'
        backup = self.root / 'real-collections'
        destination.rename(backup)
        destination.symlink_to(backup, target_is_directory=True)
        with self.assertRaisesRegex(ValueError, 'symlink'):
            a.bundle(self.input, self.root)


if __name__ == '__main__':
    unittest.main()
