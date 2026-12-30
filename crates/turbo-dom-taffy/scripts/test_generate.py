"""Offline source/package integrity fixtures. No Cargo or native acceptance."""

import copy
import importlib.util
import io
import json
import os
from pathlib import Path
import tarfile
import tempfile
import tomllib
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('generate', Path(__file__).with_name('generate.py'))
g = importlib.util.module_from_spec(spec)
spec.loader.exec_module(g)
ARCHIVE = Path(os.environ.get('TAFFY_ARCHIVE', g.ROOT / '.download/taffy-0.8.3.crate'))


def archive_bytes(entries):
    body = io.BytesIO()
    with tarfile.open(fileobj=body, mode='w:gz') as archive:
        for name, kind, value in entries:
            member = tarfile.TarInfo(name)
            member.type = kind
            member.size = len(value) if kind == tarfile.REGTYPE else 0
            member.linkname = 'outside'
            archive.addfile(member, io.BytesIO(value))
    return body.getvalue()


class GeneratorTests(unittest.TestCase):
    def setUp(self):
        self.pins = json.loads((g.ROOT / 'pins.json').read_text())

    def test_archive_sha_mismatch_is_rejected(self):
        with tempfile.TemporaryDirectory() as temp:
            archive = Path(temp) / 'wrong.crate'
            archive.write_bytes(b'wrong input')
            with self.assertRaisesRegex(g.GenerationError, 'archive SHA256'):
                g.checked_archive(archive, self.pins)

    def test_extract_rejects_escape_special_link_and_windows_paths(self):
        bad = [('taffy-0.8.3/../escape', tarfile.REGTYPE),
               ('/taffy-0.8.3/absolute', tarfile.REGTYPE),
               ('other/a', tarfile.REGTYPE), ('taffy-0.8.3/a', tarfile.SYMTYPE),
               ('taffy-0.8.3/a', tarfile.LNKTYPE), ('taffy-0.8.3/a', tarfile.FIFOTYPE),
               ('taffy-0.8.3/a\\b', tarfile.REGTYPE), ('taffy-0.8.3/a:b', tarfile.REGTYPE)]
        for name, kind in bad:
            with self.subTest(name=name, kind=kind), tempfile.TemporaryDirectory() as temp:
                with self.assertRaises(g.GenerationError):
                    g.extract(archive_bytes([(name, kind, b'file')]), self.pins, Path(temp))
                self.assertEqual(list(Path(temp).iterdir()), [])

    def test_extract_preflights_duplicate_collision_and_file_ancestors(self):
        for names in [('a', 'a'), ('a', 'A'), ('a', 'a/child')]:
            entries = [('taffy-0.8.3/' + n, tarfile.REGTYPE, b'file') for n in names]
            with self.subTest(names=names), tempfile.TemporaryDirectory() as temp:
                with self.assertRaises(g.GenerationError):
                    g.extract(archive_bytes(entries), self.pins, Path(temp))
                self.assertEqual(list(Path(temp).iterdir()), [])

    def test_extract_bounds_and_regular_source(self):
        data = archive_bytes([('taffy-0.8.3/src/lib.rs', tarfile.REGTYPE, b'pub fn a() {}')])
        with tempfile.TemporaryDirectory() as temp:
            with patch.object(g, 'MAX_BYTES', 2):
                with self.assertRaisesRegex(g.GenerationError, 'source bounds'):
                    g.extract(data, self.pins, Path(temp))
            root = g.extract(data, self.pins, Path(temp))
            self.assertEqual((root / 'src/lib.rs').read_bytes(), b'pub fn a() {}')

    def test_patch_hash_and_basename_guard(self):
        pins = copy.deepcopy(self.pins)
        pins['review']['patches'][0]['sha256'] = '0' * 64
        with self.assertRaisesRegex(g.GenerationError, 'patch SHA256'):
            list(g.checked_patches(pins))
        pins['review']['patches'][0]['file'] = '../other.patch'
        with self.assertRaisesRegex(g.GenerationError, 'basename'):
            list(g.checked_patches(pins))

    def test_manifest_rejects_path_git_and_workspace_dependencies(self):
        for key in ('path', 'git', 'workspace'):
            with self.subTest(key=key), self.assertRaisesRegex(g.GenerationError, 'nonpublishable'):
                g.check_dependencies({'dependencies': {'bad': {key: 'outside'}}})

    def test_manifest_identity_is_exact(self):
        with self.assertRaisesRegex(g.GenerationError, 'not unique'):
            g.normalized_manifest('[package]\nname="other"', self.pins)

    def test_reproduced_source_keeps_dependencies_default_features_and_licenses(self):
        with tempfile.TemporaryDirectory() as temp:
            root = g.assemble(ARCHIVE, self.pins, Path(temp))
            actual = tomllib.loads((root / 'Cargo.toml').read_text())
            g.check_manifest(actual, self.pins)
            with tarfile.open(ARCHIVE) as archive:
                base = tomllib.loads(archive.extractfile('taffy-0.8.3/Cargo.toml').read().decode())
            g.check_preserved_manifest(base, actual)
            self.assertEqual(actual['package']['name'], 'turbo-dom-taffy')
            self.assertEqual(actual['workspace'], {})
            self.assertNotIn('css-unit-flex', actual['features']['default'])
            for name in g.NOTICES:
                self.assertTrue((root / name).is_file(), name)
            for item in self.pins['review']['files']:
                if item['path'] != 'Cargo.toml':
                    self.assertEqual(g.digest((root / item['path']).read_bytes()), item['proposedSha256'])
            self.assertEqual(g.tree_sha256(root), self.pins['generated']['tree_sha256'])

    def test_tree_pin_detects_source_notice_and_added_file_changes(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            source = root / 'source.rs'
            source.write_bytes(b'source')
            pins = copy.deepcopy(self.pins)
            pins['generated']['tree_sha256'] = g.tree_sha256(root)
            g.verify_installed(root, pins)
            source.write_bytes(b'changed')
            with self.assertRaisesRegex(g.GenerationError, 'tree SHA256'):
                g.verify_installed(root, pins)
            source.write_bytes(b'source')
            (root / 'NOTICE').write_bytes(b'new')
            with self.assertRaises(g.GenerationError):
                g.verify_installed(root, pins)

    def test_tree_pin_rejects_symlink_and_ignores_only_build_products(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / 'source.rs').write_bytes(b'source')
            pins = copy.deepcopy(self.pins)
            pins['generated']['tree_sha256'] = g.tree_sha256(root)
            (root / 'Cargo.lock').write_text('build lock')
            (root / 'target').mkdir()
            (root / 'target/object').write_bytes(b'object')
            g.verify_installed(root, pins)
            (root / 'linked').symlink_to(root / 'source.rs')
            with self.assertRaisesRegex(g.GenerationError, 'symlink'):
                g.verify_installed(root, pins)

    def test_pending_review_fails_closed(self):
        pins = copy.deepcopy(self.pins)
        pins['review']['status'] = 'pending'
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / 'pins.json').write_text(json.dumps(pins))
            with patch.object(g, 'ROOT', root):
                with self.assertRaisesRegex(g.GenerationError, 'review is pending'):
                    g.load_pins()

    def test_manifest_guard_rejects_default_feature_opt_in(self):
        document = tomllib.loads((g.ROOT / 'Cargo.toml.ready').read_text())
        document['features']['default'].append('css-unit-flex')
        with self.assertRaisesRegex(g.GenerationError, 'default capability'):
            g.check_manifest(document, self.pins)

    def test_main_never_overwrites_existing_output(self):
        with tempfile.TemporaryDirectory() as temp, self.assertRaisesRegex(g.GenerationError, 'fresh'):
            g.main(['--archive', str(ARCHIVE), '--output', temp, '--write'])


if __name__ == '__main__':
    unittest.main()
