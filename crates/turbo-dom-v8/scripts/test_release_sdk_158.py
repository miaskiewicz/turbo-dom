import io
import json
from pathlib import Path
import tarfile
import tempfile
import unittest
from unittest.mock import patch

import release_sdk_158 as release
import sdk_bundle_158 as sdk


class ReleaseSdkTests(unittest.TestCase):
    def test_map_binds_all_pairs_and_source(self):
        pins = json.loads(release.generator.PINS_PATH.read_text())
        manifest = json.loads(release.MANIFEST.read_text())
        self.assertEqual(manifest['sourceIdentity'], sdk.identity(pins))
        self.assertEqual({(r['target'], r['variant']) for r in manifest['assets']}, sdk.MATRIX)
        self.assertEqual(len(manifest['assets']), 8)
        for row in manifest['assets']:
            pin = sdk.sdk_pin(pins, row['target'], row['variant'])
            self.assertEqual(row['archiveSha256'], pin['archive_sha256'])
            self.assertEqual(row['bindingSha256'], pin['src_binding_sha256'])

    def test_tar_rejects_traversal_links_and_duplicate_members(self):
        for names in [('sdk.json', 'src_binding.rs', '../librusty_v8.a'),
                      ('sdk.json', 'sdk.json', 'librusty_v8.a')]:
            with self.subTest(names=names), tempfile.TemporaryDirectory() as tmp:
                path = Path(tmp) / 'sdk.tar.gz'
                with tarfile.open(path, 'w:gz') as archive:
                    for name in names:
                        entry = tarfile.TarInfo(name); entry.size = 1
                        archive.addfile(entry, io.BytesIO(b'x'))
                with self.assertRaises(ValueError):
                    release.unpack(path, Path(tmp) / 'out', 'aarch64-apple-darwin')
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'sdk.tar.gz'
            with tarfile.open(path, 'w:gz') as archive:
                for name in ('sdk.json', 'src_binding.rs', 'librusty_v8.a'):
                    entry = tarfile.TarInfo(name); entry.type = tarfile.SYMTYPE; entry.linkname = 'outside'
                    archive.addfile(entry)
            with self.assertRaises(ValueError):
                release.unpack(path, Path(tmp) / 'out', 'aarch64-apple-darwin')

    def test_asset_hash_failure_stops_before_unpack(self):
        with tempfile.TemporaryDirectory() as tmp:
            response = io.BytesIO(b'corrupt')
            with patch.object(release.urllib.request, 'urlopen', return_value=response):
                with self.assertRaisesRegex(ValueError, 'size or SHA-256'):
                    release.restore(Path(tmp) / 'out', 'aarch64-apple-darwin', 'default')
            self.assertFalse((Path(tmp) / 'out').exists())

    def test_existing_bundle_is_verified_not_blindly_reused(self):
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaises(FileNotFoundError):
                release.restore(Path(tmp), 'aarch64-apple-darwin', 'default')


class DeliveryRevisionTests(unittest.TestCase):
    def test_revision_has_new_immutable_url_without_changing_crate(self):
        pins = {'version': '158.0.0'}
        legacy = {'version': '158.0.0'}
        self.assertEqual(release.asset_base(legacy, pins),
                         'https://github.com/miaskiewicz/turbo-dom/releases/download/turbo-dom-v8-158.0.0/')
        revised = dict(legacy, deliveryRevision=1)
        self.assertEqual(release.asset_base(revised, pins),
                         'https://github.com/miaskiewicz/turbo-dom/releases/download/turbo-dom-v8-158.0.0-sdk.1/')
        self.assertEqual(pins, {'version': '158.0.0'})
        for revision in [0, -1, True, '1', '../other']:
            with self.subTest(revision=revision), self.assertRaises(ValueError):
                release.asset_base(dict(legacy, deliveryRevision=revision), pins)
        with self.assertRaises(ValueError):
            release.asset_base({'version': '158.0.1'}, pins)

    def test_restore_downloads_from_revision_and_still_checks_payload(self):
        manifest = json.loads(release.MANIFEST.read_text())
        manifest['deliveryRevision'] = 1
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'map.json'
            path.write_text(json.dumps(manifest))
            with patch.object(release, 'MANIFEST', path), patch.object(
                    release.urllib.request, 'urlopen', return_value=io.BytesIO(b'corrupt')) as fetch:
                with self.assertRaisesRegex(ValueError, 'size or SHA-256'):
                    release.restore(Path(tmp) / 'out', 'x86_64-unknown-linux-gnu', 'default')
            self.assertIn('/turbo-dom-v8-158.0.0-sdk.1/', fetch.call_args.args[0].full_url)
            self.assertFalse((Path(tmp) / 'out').exists())
