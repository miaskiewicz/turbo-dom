"""Mocked source bootstrap/publish ordering checks. No Cargo or network."""

import hashlib
import importlib.util
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock, patch

ROOT = Path(__file__).resolve().parent


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, ROOT / file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


prep = load('taffy_prep_delta', 'prepare-generated.py')
publish = load('taffy_publish_delta', 'publish-crates.py')
PAYLOAD = b'checksum-pinned source fixture'


def seed(root):
    folder = root / 'crates/turbo-dom-taffy'
    folder.mkdir(parents=True)
    pins = {'package': 'turbo-dom-taffy', 'version': '0.8.3', 'input': {
        'archive': 'taffy-0.8.3.crate', 'url': 'https://static.crates.io/crates/taffy/taffy-0.8.3.crate',
        'archive_sha256': hashlib.sha256(PAYLOAD).hexdigest()}}
    (folder / 'pins.json').write_text(json.dumps(pins))
    return folder


class IntegrationDeltaTests(unittest.TestCase):
    def test_missing_archive_has_no_implicit_fetch(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            seed(root)
            with patch.object(prep, 'ROOT', root), patch.dict(prep.os.environ, {}, clear=True):
                with patch.object(prep.urllib.request, 'urlopen') as fetch:
                    with self.assertRaisesRegex(RuntimeError, 'missing'):
                        prep.taffy_archive(False)
                    fetch.assert_not_called()

    def test_explicit_download_checks_bytes_before_local_write(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            folder = seed(root)
            with patch.object(prep, 'ROOT', root), patch.dict(prep.os.environ, {}, clear=True):
                with patch.object(prep.urllib.request, 'urlopen', return_value=io.BytesIO(PAYLOAD)) as fetch:
                    actual = prep.taffy_archive(True)
                    self.assertEqual(actual, folder / '.download/taffy-0.8.3.crate')
                    self.assertEqual(actual.read_bytes(), PAYLOAD)
                    self.assertEqual(fetch.call_count, 1)

    def test_bad_fetch_never_writes_archive(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            folder = seed(root)
            with patch.object(prep, 'ROOT', root), patch.dict(prep.os.environ, {}, clear=True):
                with patch.object(prep.urllib.request, 'urlopen', return_value=io.BytesIO(b'wrong')):
                    with self.assertRaisesRegex(RuntimeError, 'checksum'):
                        prep.taffy_archive(True)
            self.assertFalse((folder / '.download').exists())

    def test_explicit_archive_is_read_only_and_missing_override_never_fetched(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            seed(root)
            archive = root / 'explicit.crate'
            archive.write_bytes(PAYLOAD)
            with patch.object(prep, 'ROOT', root), patch.dict(prep.os.environ, {'TAFFY_ARCHIVE': str(archive)}):
                self.assertEqual(prep.taffy_archive(False), archive)
                self.assertEqual(archive.read_bytes(), PAYLOAD)
                archive.unlink()
                with patch.object(prep.urllib.request, 'urlopen') as fetch:
                    with self.assertRaises(RuntimeError):
                        prep.taffy_archive(True)
                    fetch.assert_not_called()

    def test_fresh_generation_then_installed_pin_check(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            folder = seed(root)
            archive = root / 'input.crate'
            archive.write_bytes(PAYLOAD)
            runner = Mock()
            with patch.object(prep, 'ROOT', root), patch.dict(prep.os.environ, {'TAFFY_ARCHIVE': str(archive)}):
                prep.prepare(False, runner)
                commands = [call.args[0] for call in runner.call_args_list]
                self.assertEqual(len(commands), 3)
                self.assertEqual(commands[-1][-1], '--write')
                self.assertIn('--archive', commands[-1])
                self.assertFalse(any('RUSTY_V8' in word for command in commands for word in command))
                (folder / 'crate').mkdir()
                runner.reset_mock()
                prep.prepare_taffy(False, runner)
                self.assertEqual(runner.call_args.args[0][-1], '--check')

    def test_owned_version_comes_from_its_own_pins(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            seed(root)
            with patch.object(publish, 'REPO', root):
                self.assertEqual(publish.workspace_version('turbo-dom-taffy'), '0.8.3')

    def test_real_publish_route_waits_owned_index_before_layout(self):
        calls = []
        with patch.object(publish.subprocess, 'run', side_effect=lambda command, **_: calls.append(command)), \
             patch.object(publish, 'workspace_version', side_effect=lambda name: '0.8.3' if name == 'turbo-dom-taffy' else '0.8.11'), \
             patch.object(publish, 'published', return_value=False), \
             patch.object(publish, 'wait_index', side_effect=lambda name, version: calls.append(['wait', name, version])):
            publish.publish()
        owned = next(i for i, command in enumerate(calls)
                     if 'publish' in command and any('turbo-dom-taffy/crate/Cargo.toml' in part for part in command))
        layout = next(i for i, command in enumerate(calls) if command[:4] == ['cargo', 'publish', '-p', 'turbo-dom-layout'])
        self.assertEqual(calls[owned + 1], ['wait', 'turbo-dom-taffy', '0.8.3'])
        self.assertLess(owned + 1, layout)
        self.assertFalse(any('--no-verify' in command for command in calls))


if __name__ == '__main__':
    unittest.main()
