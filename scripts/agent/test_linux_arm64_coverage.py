import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest import mock

spec = importlib.util.spec_from_file_location('runner', Path(__file__).with_name('linux_arm64_coverage.py'))
r = importlib.util.module_from_spec(spec)
spec.loader.exec_module(r)


class Controls(unittest.TestCase):
    def test_fixed_modes_and_isolation(self):
        for mode, (_, _, floor, _) in r.MODES.items():
            _, cmd = r.command(mode, Path('/run'), Path('/tools'), Path('/sdk'), {'archive': 'a', 'binding': 'b'})
            text = ' '.join(cmd)
            for required in ('--network none', '--cpus=1', '--offline', '--locked', '--jobs 1', '--fail-under ' + floor):
                self.assertIn(required, text)
            self.assertNotIn('--rm', cmd)
        self.assertEqual([v[2] for v in r.MODES.values()], ['100', '100', '97.6'])

    def test_manifest_detects_modified_file_and_symlink(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / 'source').mkdir()
            (root / 'source/file').write_text('before')
            original = r.manifest(root / 'source')
            (root / 'source/file').write_text('after')
            self.assertNotEqual(original, r.manifest(root / 'source'))
            (root / 'source/link').symlink_to('file')
            self.assertIn('link', r.manifest(root / 'source'))

    def test_verify_rejects_drift_and_tool_corruption(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            snapshot, tools, sdk = (root / x for x in ('snapshot', 'tools', 'sdk'))
            (snapshot / 'source').mkdir(parents=True)
            (snapshot / 'source/file').write_text('original')
            (snapshot / 'source-manifest.json').write_text(json.dumps(r.manifest(snapshot / 'source')))
            (snapshot / 'source/file').write_text('changed')
            with self.assertRaisesRegex(ValueError, 'manifest'):
                r.verify(snapshot, tools, sdk)
            (snapshot / 'source/file').write_text('original')
            tools.mkdir()
            (tools / 'bad').write_text('tampered')
            with mock.patch.object(r, 'TOOL_HASHES', {'bad': '0' * 64}):
                with self.assertRaisesRegex(ValueError, 'tool hash'):
                    r.verify(snapshot, tools, sdk)

    def test_rejects_unreviewed_sdk_pin(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            snapshot = root / 'snapshot'
            pins = snapshot / 'source/crates/turbo-dom-v8/pins-158.json'
            pins.parent.mkdir(parents=True)
            pins.write_text(json.dumps({'sdk_linux_arm64': {'archive_sha256': 'fake', 'src_binding_sha256': 'fake'}}))
            (snapshot / 'source-manifest.json').write_text(json.dumps(r.manifest(snapshot / 'source')))
            with mock.patch.object(r, 'TOOL_HASHES', {}):
                with self.assertRaisesRegex(ValueError, 'reviewed'):
                    r.verify(snapshot, root / 'tools', root / 'sdk')


if __name__ == '__main__':
    unittest.main()
