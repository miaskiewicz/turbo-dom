"""Package proof infrastructure fixtures; no Cargo or native code runs."""

import importlib.util
import io
import json
import shutil
from pathlib import Path
import tarfile
import tempfile
import unittest

spec = importlib.util.spec_from_file_location('verify_package', Path(__file__).with_name('verify-package.py'))
v = importlib.util.module_from_spec(spec)
spec.loader.exec_module(v)


class PackageProofTests(unittest.TestCase):
    def test_private_vendor_links_read_only_source_without_modifying_input(self):
        with tempfile.TemporaryDirectory() as temp:
            base = Path(temp)
            source = base / 'input'
            package = source / 'arrayvec-0.7.6'
            package.mkdir(parents=True)
            checksum = package / '.cargo-checksum.json'
            checksum.write_text('{"files":{}}')
            before = checksum.read_bytes()
            destination = base / 'output'
            self.assertEqual(v.mirror_dependencies(source, destination), 1)
            self.assertTrue((destination / package.name).is_symlink())
            self.assertEqual(checksum.read_bytes(), before)
            self.assertEqual(list(source.iterdir()), [package])

    def test_extracted_package_checksum_binds_real_archive_bytes(self):
        with tempfile.TemporaryDirectory() as temp:
            base = Path(temp)
            archive = base / 'owned.crate'
            with tarfile.open(archive, 'w:gz') as package:
                content = b'pub fn marker() {}'
                member = tarfile.TarInfo('turbo-dom-taffy-0.8.3/src/lib.rs')
                member.size = len(content)
                package.addfile(member, io.BytesIO(content))
            extracted = v.extract_package(archive, base / 'vendor', 'turbo-dom-taffy-0.8.3')
            checksum = json.loads((extracted / '.cargo-checksum.json').read_text())
            self.assertEqual(checksum['package'], v.digest(archive))
            self.assertEqual(checksum['files']['src/lib.rs'], v.digest(extracted / 'src/lib.rs'))

    def test_zero_or_ignored_unit_results_never_count_as_pass(self):
        with tempfile.TemporaryDirectory() as temp:
            log = Path(temp) / 'unit.log'
            for row in ('0 passed; 0 failed; 0 ignored;', '8 passed; 0 failed; 1 ignored;'):
                log.write_text('test result: ok. ' + row + ' 0 measured; 0 filtered out;')
                with self.assertRaises(RuntimeError):
                    v.test_result(log, 8)
            log.write_text('test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;')
            v.test_result(log, 8)

    def test_each_empty_harness_row_must_have_zero_failed_and_ignored(self):
        with tempfile.TemporaryDirectory() as temp:
            log = Path(temp) / 'unit.log'
            expected = 'test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;\n'
            for row in ('test result: ok. 0 passed; 0 failed; 1 ignored;',
                        'test result: FAILED. 0 passed; 1 failed; 0 ignored;'):
                log.write_text(expected + row + ' 0 measured; 0 filtered out;')
                with self.assertRaisesRegex(RuntimeError, 'failed/ignored'):
                    v.test_result(log, 8)
            log.write_text(expected + 'test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;')
            v.test_result(log, 8)

    def test_filtered_summaries_and_exact_names_are_checked(self):
        with tempfile.TemporaryDirectory() as temp:
            log = Path(temp) / 'unit.log'
            log.write_text('test genuine ... ok\n'
                           'test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out;')
            with self.assertRaisesRegex(RuntimeError, 'filtered'):
                v.test_result(log, 1, ['genuine'])
            v.test_result(log, 1, ['genuine'], allow_filtered=True)
            with self.assertRaisesRegex(RuntimeError, 'inventory'):
                v.test_result(log, 1, ['other'], allow_filtered=True)
            log.write_text(log.read_text().replace('test genuine ... ok', 'test genuine ... ok\ntest extra ... ignored'))
            with self.assertRaisesRegex(RuntimeError, 'inventory'):
                v.test_result(log, 1, ['genuine'], allow_filtered=True)

    def test_output_under_workspace_is_rejected_without_manifest_edits(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / 'Cargo.toml').write_text('[workspace]\n')
            with self.assertRaisesRegex(RuntimeError, 'outside'):
                v.require_outside_workspace(root / 'nested/proof')
            self.assertEqual((root / 'Cargo.toml').read_text(), '[workspace]\n')

    def test_package_manifest_rejects_dependency_drift(self):
        with tempfile.TemporaryDirectory() as temp:
            base = Path(temp)
            source, extracted = base / 'source', base / 'extracted'
            source.mkdir()
            extracted.mkdir()
            for root in (source, extracted):
                shutil.copyfile(v.ROOT / 'Cargo.toml.ready', root / 'Cargo.toml')
                for name in v.g.NOTICES:
                    (root / name).write_text(f'notice fixture: {name}\n')
            pins = v.g.load_pins()
            v.package_manifest(extracted, source, pins)
            manifest = extracted / 'Cargo.toml'
            text = manifest.read_text()
            self.assertEqual(text.count('version = "0.7"'), 1)
            manifest.write_text(text.replace('version = "0.7"', 'version = "0.6"'))
            with self.assertRaisesRegex(RuntimeError, 'dependencies changed'):
                v.package_manifest(extracted, source, pins)

    def test_consumer_has_only_registry_versions_and_no_path_or_patch(self):
        with tempfile.TemporaryDirectory() as temp:
            base = Path(temp)
            pins = {'package': 'turbo-dom-taffy', 'version': '0.8.3'}
            v.create_consumer(base / 'consumer', pins, base / 'vendor')
            manifest = v.tomllib.loads((base / 'consumer/Cargo.toml').read_text())
            self.assertEqual(manifest['dependencies']['owned'],
                             {'package': 'turbo-dom-taffy', 'version': '=0.8.3'})
            self.assertEqual(manifest['dependencies']['stock'],
                             {'package': 'taffy', 'version': '=0.8.3'})
            self.assertNotIn('patch', manifest)
            self.assertNotIn('css-unit-flex', manifest.get('features', {}).get('default', []))


if __name__ == '__main__':
    unittest.main()
