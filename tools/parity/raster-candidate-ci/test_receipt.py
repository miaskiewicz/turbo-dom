import importlib.util
import os
from pathlib import Path
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('candidate_receipt', Path(__file__).with_name('receipt.py'))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class Receipt(unittest.TestCase):
    def call(self, *, source='frozen', dirty=''):
        def command(*args):
            if args[:3] == ('git', 'rev-parse', 'HEAD'):
                return source
            if args[:2] == ('git', 'status'):
                return dirty
            if args[:2] == ('git', 'ls-tree'):
                return '100644 blob object\tCargo.lock'
            return 'exact tool ' + ' '.join(args)
        with patch.dict(os.environ, {'EXPECTED_SOURCE_SHA': 'frozen', 'COVERAGE_SCOPE': 'turbo-dom-raster-avif'}), patch.object(module, 'command', side_effect=command):
            return module.receipt()

    def test_matching_source_keeps_partial_identity_and_tool_receipts(self):
        result = self.call()
        self.assertEqual(result['sourceCommit'], 'frozen')
        self.assertEqual(result['coverageScope'], 'turbo-dom-raster-avif')
        self.assertFalse(result['fullCiAcceptanceEstablished'])
        self.assertFalse(result['published'])
        self.assertEqual(len(result['sourceTreeInventorySha256']), 64)
        self.assertEqual(result['tarpaulin'], 'exact tool cargo tarpaulin --version')

    def test_changed_checkout_fails_before_compiler_receipts(self):
        with self.assertRaisesRegex(ValueError, 'dispatched source SHA'):
            self.call(source='other')

    def test_dirty_tracked_source_fails(self):
        with self.assertRaisesRegex(ValueError, 'tracked source differs'):
            self.call(dirty=' M crates/turbo-dom-raster/src/lib.rs')


if __name__ == '__main__':
    unittest.main()
