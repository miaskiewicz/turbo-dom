import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import publish_158 as publish
from test_release_158 import Release158Tests


class Publish158Tests(unittest.TestCase):
    def setUp(self):
        fixture = Release158Tests(); fixture.setUp()
        self.raw = fixture.archive()
        self.pins = fixture.pins | {'generated': {'tree_sha256': 'tree'}}
        self.pin = {'archive_sha256': 'archive', 'src_binding_sha256': 'binding'}

    def fill(self, root):
        for target, variant in publish.sdk.MATRIX:
            folder = root / (target + '-' + variant); folder.mkdir()
            (folder/'candidate.crate').write_bytes(self.raw)
            (folder/'contracts.log').write_text('actual contract output')
            execution = {'target': target, 'variant': variant, 'extractedContractsExecuted': True,
                         'contracts': list(publish.CONTRACTS), 'generatedTreeSha256': 'tree',
                         'archiveSha256': 'archive', 'bindingSha256': 'binding',
                         'logSha256': publish.sdk.digest(folder/'contracts.log'),
                         'packageSha256': publish.sdk.digest(folder/'candidate.crate'),
                         'packagePayloadSha256': 'payload'}
            package = {'cargoPackageVerified': True, 'archiveSha256': execution['packageSha256'],
                       'verifiedTarget': target, 'verifiedVariant': variant, 'generatedTreeSha256': 'tree'}
            (folder/'execution-receipt.json').write_text(json.dumps(execution))
            (folder/'package-receipt.json').write_text(json.dumps(package))

    def test_requires_full_matrix_and_unchanged_logs(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp); self.fill(root)
            with patch.object(publish.sdk, 'sdk_pin', return_value=self.pin), patch.object(publish, 'payload_digest', return_value='payload'):
                self.assertEqual(publish.verify_matrix(root, self.pins), self.raw)
                folder = next(root.iterdir()); (folder/'contracts.log').write_text('changed')
                with self.assertRaisesRegex(ValueError, 'proof mismatch'):
                    publish.verify_matrix(root, self.pins)
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaisesRegex(ValueError, 'all eight'):
                publish.verify_matrix(Path(tmp), self.pins)

    def test_bad_evidence_never_uploads(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(publish.subprocess, 'run') as cargo, patch.object(publish.release, 'published_archive') as registry:
            with self.assertRaises(ValueError):
                publish.publish(Path(tmp), self.pins)
            cargo.assert_not_called(); registry.assert_not_called()
