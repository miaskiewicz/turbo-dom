import importlib.util
from pathlib import Path
import json
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('compare', Path(__file__).with_name('compare.py'))
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)


def vec(data, size): return len(data).to_bytes(size, 'big') + data
def ext(kind, data): return kind.to_bytes(2, 'big') + vec(data, 2)
def hello(random, key, unknown=b'x', session=b''):
    exts = ext(10, vec(bytes.fromhex('0a0a001d'), 2)) + ext(51, vec(bytes.fromhex('001d') + vec(key, 2), 2)) + ext(100, unknown)
    body = bytes.fromhex('0303') + random * 32 + vec(session, 1) + vec(bytes.fromhex('0a0a1301'), 2) + vec(b'\0', 1) + vec(exts, 2)
    return (b'\1' + len(body).to_bytes(3, 'big') + body).hex()


class CompareTests(unittest.TestCase):
    def test_only_reviewed_random_and_key_material_normalized(self):
        self.assertEqual(c.hello(hello(b'a', b'123')), c.hello(hello(b'b', b'456')))
        self.assertNotEqual(c.hello(hello(b'a', b'123')), c.hello(hello(b'a', b'123', b'y')))
        self.assertNotEqual(c.hello(hello(b'a', b'123')), c.hello(hello(b'a', b'1234')))
        self.assertNotEqual(c.hello(hello(b'a', b'123')), c.hello(hello(b'a', b'123', session=b'x')))
    def test_truncated_bad_and_psk_fail(self):
        with self.assertRaises(ValueError): c.hello('not-hex')
        with self.assertRaises(ValueError): c.hello('01000001')
        with self.assertRaises(ValueError): c.pairs(b'x')
        with self.assertRaises(ValueError): c.read_vector(b'\0\3a', 2)
    def test_certificate_and_observation_differences_fail(self):
        receipt = {'certificate_der_sha256':'a', 'certificate_spki_sha256':'b', 'receiver_sha256':'c'}
        c.compare((receipt, {'a':1}), (dict(receipt), {'a':1}))
        with self.assertRaises(ValueError): c.compare((receipt, {'a':1}), (dict(receipt), {'a':2}))
        with self.assertRaises(ValueError): c.compare((receipt, {'a':1}), ({**receipt, 'certificate_der_sha256':'x'}, {'a':1}))
    def test_receipt_identity_and_redaction_fail_closed(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            receiver = root / 'tools/parity/network/loopback.mjs'
            receiver.parent.mkdir(parents=True); receiver.write_text('receiver')
            adapter = root / 'consumer-adapter'; adapter.write_text('adapter')
            binary = root / 'consumer'; binary.write_text('binary')
            wire_path = root / 'wire.json'; receipt_path = root / 'receipt.json'
            wire = {'schema':1, 'ok':True, 'transport':'loopback-tls-h2',
                    'collector_sha256':c.digest(receiver), 'certificate_spki_sha256':'spki',
                    'certificate_der_sha256':'der', 'client_hello_hex':hello(b'a', b'123'),
                    'h2_frames':[{'type':4,'stream':0,'flags':0,'settings':[[4,65536]]},{'type':1,'stream':1,'flags':5}],
                    'decoded_headers':[[':method','GET'],[':path','/parity'],[':authority','127.0.0.1:1234']]}
            wire_path.write_text(json.dumps(wire))
            receipt = {'schema':1, 'kind':'consumer','scenario':c.SCENARIO,'method':'GET', 'path':'/parity',
                       'host':'127.0.0.1','port':1234,'alpn':'h2','trust':'ca-verified',
                       'source_revision':'a'*40,'timestamp_utc':'2026-11-28T00:00:00Z',
                       'binary_sha256':c.digest(binary),'version':'test',
                       'runtime':{'source_revision':'b'*40,'adapter_source_sha256':c.digest(adapter)},
                       'adapter_sha256':c.digest(adapter),'receiver_sha256':c.digest(receiver),
                       'wire_sha256':c.digest(wire_path),'certificate_spki_sha256':'spki','certificate_der_sha256':'der'}
            receipt_path.write_text(json.dumps(receipt))
            with patch.object(c, 'ROOT', root):
                c.validate(receipt_path, wire_path, binary, adapter, 'consumer', {})
                chrome_adapter = root / 'tools/parity/network/chrome-adapter.mjs'; chrome_adapter.write_text('chrome adapter')
                chrome = dict(receipt, kind='chrome', version='158.0.8127.88', adapter_sha256=c.digest(chrome_adapter),
                              runtime={'product':'Chrome/158.0.8127.88', 'jsVersion':'15.8.62.31'})
                pin = {'channel':'Stable', 'platform':'mac-arm64', 'version':'158.0.8127.88',
                       'v8_version':'15.8.62.31', 'executable_sha256':c.digest(binary)}
                receipt_path.write_text(json.dumps(chrome))
                c.validate(receipt_path, wire_path, binary, chrome_adapter, 'chrome', pin)
                chrome['runtime']['jsVersion'] = '15.7'; receipt_path.write_text(json.dumps(chrome))
                with self.assertRaisesRegex(ValueError, 'runtime mismatch'):
                    c.validate(receipt_path, wire_path, binary, chrome_adapter, 'chrome', pin)
                altered = dict(receipt, binary_sha256='0'*64); receipt_path.write_text(json.dumps(altered))
                with self.assertRaises(ValueError): c.validate(receipt_path, wire_path, binary, adapter, 'consumer', {})
                wire['decoded_headers'].append(['authorization','<redacted>']); wire_path.write_text(json.dumps(wire))
                receipt['wire_sha256'] = c.digest(wire_path); receipt_path.write_text(json.dumps(receipt))
                with self.assertRaisesRegex(ValueError, 'redacted'): c.validate(receipt_path, wire_path, binary, adapter, 'consumer', {})

    def test_missing_evidence_is_rejected(self):
        with self.assertRaises(ValueError): c.require_keys({}, ['wire_sha256'])
        with self.assertRaises(ValueError): c.require_keys(None, ['wire_sha256'])

if __name__ == '__main__': unittest.main()
