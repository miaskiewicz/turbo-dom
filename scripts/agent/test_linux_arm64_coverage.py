import importlib.util
import hashlib
import json
from pathlib import Path
import tempfile
import sys
import types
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

    def test_cargo_uses_rustup_proxy_and_checks_exact_toolchain(self):
        _, cmd = r.command('turbo-dom', Path('/run'), Path('/tools'), Path('/sdk'), {'archive': 'a', 'binding': 'b'})
        text = ' '.join(cmd)
        self.assertIn('PATH=/usr/local/cargo/bin:/coverage-tools:/usr/bin:/bin', text)
        self.assertIn('RUSTUP_TOOLCHAIN=1.98.0', text)
        self.assertIn('cargo +1.98.0 --version', text)
        self.assertIn('cargo 1[.]98[.]0', text)
        self.assertNotIn('/toolchains/1.98.0-aarch64-unknown-linux-gnu/bin:', text)


    def test_manifest_detects_modified_file_and_symlink(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            (root / 'source').mkdir()
            (root / 'source/file').write_text('before')
            original = r.manifest(root / 'source')
            (root / 'source/file').write_text('after')
            self.assertNotEqual(original, r.manifest(root / 'source'))
            (root / 'source/link').symlink_to('file')
            self.assertIn('link', r.manifest(root / 'source'))

    def test_verify_rejects_drift_and_tool_corruption(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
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

    def test_cache_rejects_missing_and_corrupt_locked_archive(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            lock = root / 'Cargo.lock'
            checksum = hashlib.sha256(b'correct').hexdigest()
            lock.write_text('[[package]]\nname = "example"\nversion = "1.0.0"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\nchecksum = "' + checksum + '"\n')
            directory = root / 'cache/registry/cache/index.crates.io-1949cf8c6b5b557f'
            directory.mkdir(parents=True)
            with self.assertRaises(FileNotFoundError):
                r.verify_cache(lock, root / 'cache')
            (directory / 'example-1.0.0.crate').write_bytes(b'wrong')
            with self.assertRaisesRegex(ValueError, 'cache checksum'):
                r.verify_cache(lock, root / 'cache')
            (directory / 'example-1.0.0.crate').write_bytes(b'correct')
            r.verify_cache(lock, root / 'cache')

    def test_manifest_ignores_only_root_target_outputs(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            (root / 'file').write_text('original')
            before = r.manifest(root)
            (root / 'target').mkdir()
            (root / 'target/profraw').write_text('output')
            self.assertEqual(before, r.manifest(root, ignore_target=True))
            (root / 'file').write_text('changed')
            self.assertNotEqual(before, r.manifest(root, ignore_target=True))

    def test_target_must_be_real_directory(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            (root / 'target').symlink_to(root, target_is_directory=True)
            with self.assertRaisesRegex(ValueError, 'real directory'):
                r.require_real_target(root)
            (root / 'target').unlink()
            (root / 'target').mkdir()
            r.require_real_target(root)

    def test_rejects_snapshot_manifest_changed_during_run(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            snapshot = root / 'snapshot'
            source = snapshot / 'source'
            source.mkdir(parents=True)
            (source / 'Cargo.lock').write_text('lock')
            manifest = snapshot / 'source-manifest.json'
            manifest.write_text(json.dumps(r.manifest(source)))
            (snapshot / 'source-commit.txt').write_text('commit')
            cache, tools, sdk = (root / n for n in ('cache', 'tools', 'sdk'))
            for p in (cache, tools, sdk):
                p.mkdir()
            def fake_cache(lock, source, destination):
                destination.mkdir()
                return {}
            def fake_run(*args, **kwargs):
                manifest.write_text('{}')
                return types.SimpleNamespace(returncode=0)
            args = ['runner', '--mode', 'turbo-dom', '--snapshot', str(snapshot), '--cache', str(cache), '--tools', str(tools), '--sdk', str(sdk), '--out', str(root / 'out')]
            with mock.patch.object(sys, 'argv', args), mock.patch.object(r, 'verify', return_value={'archive': 'a', 'binding': 'b'}), mock.patch.object(r, 'verify_cache'), mock.patch.object(r, 'make_cache', side_effect=fake_cache), mock.patch.object(r.subprocess, 'check_output', return_value='linux/arm64'), mock.patch.object(r.subprocess, 'run', side_effect=fake_run):
                with self.assertRaisesRegex(ValueError, 'manifest changed during run'):
                    r.main()

    def test_rejects_existing_target_in_frozen_source(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            snapshot = root / 'snapshot'
            (snapshot / 'source/target').mkdir(parents=True)
            (snapshot / 'source/file').write_text('source')
            (snapshot / 'source-manifest.json').write_text(json.dumps(r.manifest(snapshot / 'source')))
            args = ['runner', '--mode', 'turbo-dom', '--snapshot', str(snapshot), '--cache', str(root / 'cache'), '--tools', str(root / 'tools'), '--sdk', str(root / 'sdk'), '--out', str(root / 'out')]
            with mock.patch.object(sys, 'argv', args):
                with self.assertRaisesRegex(ValueError, 'must not contain root target'):
                    r.main()

    def test_fresh_cache_excludes_untrusted_extractions(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            cache = root / 'input'
            registry = cache / 'registry/cache' / r.REGISTRY_DIR
            registry.mkdir(parents=True)
            data = b'archive'
            checksum = hashlib.sha256(data).hexdigest()
            (registry / 'example-1.0.0.crate').write_bytes(data)
            index = cache / 'registry/index' / r.REGISTRY_DIR
            index.mkdir(parents=True)
            (index / 'config.json').write_text('{}')
            source = cache / 'registry/src/untrusted'
            source.mkdir(parents=True)
            (source / 'poison').write_text('poison')
            lock = root / 'Cargo.lock'
            lock.write_text('[[package]]\nname = "example"\nversion = "1.0.0"\nsource = "' + r.REGISTRY_SOURCE + '"\nchecksum = "' + checksum + '"\n')
            output = root / 'output'
            expected = r.make_cache(lock, cache, output)
            self.assertEqual(expected, r.safe_index_manifest(output / 'registry/index' / r.REGISTRY_DIR))
            self.assertFalse((output / 'registry/src').exists())
            self.assertEqual((output / 'registry/cache' / r.REGISTRY_DIR / 'example-1.0.0.crate').read_bytes(), data)
            (index / 'link').symlink_to('config.json')
            with self.assertRaisesRegex(ValueError, 'unsupported registry index entry'):
                r.make_cache(lock, cache, root / 'bad')
            (index / 'link').unlink()
            (cache / 'config.toml').write_text('')
            with self.assertRaisesRegex(ValueError, 'configuration'):
                r.verify_cache(lock, cache)
            (cache / 'config.toml').unlink()
            lock.write_text('[[package]]\nname = "example"\nversion = "1.0.0"\nsource = "git+https://example.test/repo#abc"\n')
            with self.assertRaisesRegex(ValueError, 'unsupported lockfile source'):
                r.verify_cache(lock, cache)


    def test_rejects_unreviewed_sdk_pin(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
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
