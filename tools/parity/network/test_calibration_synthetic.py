"""Synthetic characterization of today's strict comparison, not parity acceptance.

Inputs below are fabricated; no saved ClientHello bytes or private identifiers are copied.
The two known repeat-capture differences stay unequal until independently reviewed.
"""
import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location('network_compare', Path(__file__).with_name('compare.py'))
compare = importlib.util.module_from_spec(spec)
spec.loader.exec_module(compare)


def vector(payload, prefix):
    return len(payload).to_bytes(prefix, 'big') + payload


def extension(kind, payload):
    return kind.to_bytes(2, 'big') + vector(payload, 2)


def hello(*, random=b'a', session=b'', ciphers=bytes.fromhex('0a0a13011302'),
          groups=bytes.fromhex('0a0a001d0017'), key=b'abc', extensions=None):
    if extensions is None:
        extensions = [extension(10, vector(groups, 2)),
                      extension(51, vector(bytes.fromhex('001d') + vector(key, 2), 2)),
                      extension(65037, b'opaque-synthetic-a')]
    body = bytes.fromhex('0303') + random * 32 + vector(session, 1) + vector(ciphers, 2) + vector(b'\0', 1) + vector(b''.join(extensions), 2)
    return (b'\1' + len(body).to_bytes(3, 'big') + body).hex()


class CurrentStrictCalibrationControls(unittest.TestCase):
    def test_existing_explicit_ephemeral_normalizations(self):
        a = hello(random=b'a', session=b'ab', key=b'abc')
        b = hello(random=b'b', session=b'xy', key=b'xyz', ciphers=bytes.fromhex('1a1a13011302'), groups=bytes.fromhex('2a2a001d0017'))
        self.assertEqual(compare.hello(a), compare.hello(b))

    def test_observed_order_and_opaque_payload_are_not_yet_normalized(self):
        first = extension(10, vector(bytes.fromhex('0a0a001d0017'), 2))
        second = extension(51, vector(bytes.fromhex('001d') + vector(b'abc', 2), 2))
        opaque_a, opaque_b = extension(65037, b'opaque-synthetic-a'), extension(65037, b'opaque-synthetic-b')
        base = compare.hello(hello(extensions=[first, second, opaque_a]))
        self.assertNotEqual(base, compare.hello(hello(extensions=[second, first, opaque_a])))
        self.assertNotEqual(base, compare.hello(hello(extensions=[first, second, opaque_b])))

    def test_fingerprint_fields_are_not_silently_ignored(self):
        base = compare.hello(hello())
        self.assertNotEqual(base, compare.hello(hello(ciphers=bytes.fromhex('0a0a13021301'))))
        self.assertNotEqual(base, compare.hello(hello(groups=bytes.fromhex('0a0a0017001d'))))
        self.assertNotEqual(base, compare.hello(hello(key=b'abcd')))
        self.assertNotEqual(base, compare.hello(hello(extensions=[extension(10, vector(bytes.fromhex('0a0a001d0017'), 2))])))
        self.assertNotEqual(base, compare.hello(hello(extensions=[extension(10, vector(bytes.fromhex('0a0a001d0017'), 2)), extension(10, vector(bytes.fromhex('0a0a001d0017'), 2))])))

    def test_protocol_and_certificate_differences_remain_rejected(self):
        receipt = {'certificate_der_sha256': 'a', 'certificate_spki_sha256': 'b', 'receiver_sha256': 'c'}
        a = {'h2_frames': [{'type': 4, 'settings': [[1, 65536], [4, 65535]]}], 'decoded_headers': [['user-agent', 'A']]}
        for modified in ({'h2_frames': [{'type': 4, 'settings': [[4, 65535], [1, 65536]]}], 'decoded_headers': a['decoded_headers']},
                         {'h2_frames': a['h2_frames'], 'decoded_headers': [['user-agent', 'B']]}):
            with self.assertRaises(ValueError): compare.compare((receipt, a), (dict(receipt), modified))
        with self.assertRaises(ValueError): compare.compare((receipt, a), ({**receipt, 'certificate_der_sha256': 'changed'}, a))


if __name__ == '__main__':
    unittest.main()
