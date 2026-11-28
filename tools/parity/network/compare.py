#!/usr/bin/env python3
"""Fail-closed comparison of separately captured, explicitly identified receipts."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import ssl
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[3]
SCENARIO = 'https-get-parity-v1'


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def u16(data):
    return int.from_bytes(data, 'big')


def grease(value):
    return (value & 0x0f0f) == 0x0a0a and value >> 8 == value & 255


def token(value):
    return 'GREASE' if grease(value) else value


def read_vector(data, prefix):
    if len(data) < prefix:
        raise ValueError('truncated vector')
    length = int.from_bytes(data[:prefix], 'big')
    if len(data) < prefix + length:
        raise ValueError('truncated vector payload')
    return data[prefix:prefix + length], data[prefix + length:]


def pairs(data):
    if len(data) % 2:
        raise ValueError('odd 16-bit vector')
    return [token(u16(data[i:i + 2])) for i in range(0, len(data), 2)]


def hello(hexdata):
    try:
        data = bytes.fromhex(hexdata)
    except (ValueError, TypeError) as error:
        raise ValueError('invalid ClientHello hex') from error
    if len(data) < 38 or data[0] != 1 or int.from_bytes(data[1:4], 'big') != len(data) - 4:
        raise ValueError('invalid ClientHello envelope')
    # Random and legacy session ID contents are per connection. Preserve ID length.
    version, rest = data[4:6].hex(), data[38:]
    session, rest = read_vector(rest, 1)
    ciphers, rest = read_vector(rest, 2)
    compression, rest = read_vector(rest, 1)
    if not ciphers or not compression: raise ValueError('empty cipher or compression list')
    extensions, trailing = read_vector(rest, 2)
    if trailing:
        raise ValueError('trailing ClientHello bytes')
    out = []
    while extensions:
        if len(extensions) < 4:
            raise ValueError('truncated extension')
        kind = u16(extensions[:2]); size = u16(extensions[2:4])
        if len(extensions) < 4 + size:
            raise ValueError('truncated extension payload')
        value, extensions = extensions[4:4 + size], extensions[4 + size:]
        if kind in (10, 13):
            vector, extra = read_vector(value, 2)
            if extra: raise ValueError('trailing list bytes')
            normalized = pairs(vector)
        elif kind == 43:
            vector, extra = read_vector(value, 1)
            if extra: raise ValueError('trailing version bytes')
            normalized = pairs(vector)
        elif kind == 51:
            vector, extra = read_vector(value, 2)
            if extra: raise ValueError('trailing keyshare bytes')
            normalized = []
            while vector:
                if len(vector) < 4: raise ValueError('truncated keyshare')
                group = u16(vector[:2]); key, vector = read_vector(vector[2:], 2)
                normalized.append([token(group), len(key)])
        elif kind == 35 and value:
            raise ValueError('session resumption is not normalized')
        elif kind == 41:
            raise ValueError('PSK/binder material is not normalized')
        else:
            # Unknown extensions remain byte-for-byte; do not silently ignore them.
            normalized = value.hex()
        out.append([token(kind), normalized])
    return {'legacy_version': version, 'session_id_length': len(session), 'ciphers': pairs(ciphers), 'compression': compression.hex(), 'extensions': out}


def require_keys(value, keys):
    if not isinstance(value, dict) or any(key not in value for key in keys):
        raise ValueError('receipt missing required fields')


def validate(receipt_path, wire_path, binary_path, adapter_path, kind, pin):
    receipt, wire = json.loads(Path(receipt_path).read_text()), json.loads(Path(wire_path).read_text())
    require_keys(receipt, ['schema', 'kind', 'scenario', 'method', 'path', 'host', 'port', 'alpn', 'trust', 'source_revision', 'binary_sha256', 'version', 'runtime', 'adapter_sha256', 'receiver_sha256', 'wire_sha256', 'certificate_spki_sha256', 'certificate_der_sha256', 'timestamp_utc'])
    require_keys(wire, ['schema', 'ok', 'transport', 'collector_sha256', 'certificate_spki_sha256', 'certificate_der_sha256', 'client_hello_hex', 'h2_frames', 'decoded_headers'])
    if receipt['schema'] != 1 or wire['schema'] != 1 or receipt['kind'] != kind or wire['ok'] is not True or wire['transport'] != 'loopback-tls-h2': raise ValueError('invalid capture identity')
    if (receipt['scenario'], receipt['method'], receipt['path'], receipt['host'], receipt['alpn']) != (SCENARIO, 'GET', '/parity', '127.0.0.1', 'h2'): raise ValueError('wrong scenario')
    if not isinstance(receipt['port'], int) or not 1 <= receipt['port'] <= 65535 or receipt['trust'] not in ('spki-exception', 'ca-verified'): raise ValueError('invalid port or trust')
    if not isinstance(receipt['source_revision'], str) or not re.fullmatch(r'[0-9a-f]{40}', receipt['source_revision']) or not isinstance(receipt['timestamp_utc'], str) or not receipt['timestamp_utc']: raise ValueError('missing source revision or timestamp')
    if digest(binary_path) != receipt['binary_sha256'] or digest(wire_path) != receipt['wire_sha256'] or digest(adapter_path) != receipt['adapter_sha256']: raise ValueError('binary, adapter or wire hash mismatch')
    if receipt['receiver_sha256'] != wire['collector_sha256'] or wire['collector_sha256'] != digest(ROOT / 'tools/parity/network/loopback.mjs'): raise ValueError('receiver source mismatch')
    if receipt['certificate_spki_sha256'] != wire['certificate_spki_sha256'] or receipt['certificate_der_sha256'] != wire['certificate_der_sha256']: raise ValueError('certificate mismatch')
    if kind == 'chrome':
        if receipt['binary_sha256'] != pin['executable_sha256'] or receipt['version'] != pin['version'] or pin['channel'] != 'Stable' or pin['platform'] != 'mac-arm64': raise ValueError('Chrome pin mismatch')
        if receipt['adapter_sha256'] != digest(ROOT / 'tools/parity/network/chrome-adapter.mjs'): raise ValueError('Chrome adapter source mismatch')
        if receipt['runtime'].get('product') != 'Chrome/' + pin['version'] or receipt['runtime'].get('jsVersion') != pin['v8_version']: raise ValueError('Chrome runtime mismatch')
    else:
        require_keys(receipt['runtime'], ['source_revision', 'adapter_source_sha256'])
        if receipt['adapter_sha256'] != receipt['runtime']['adapter_source_sha256'] or not isinstance(receipt['runtime']['source_revision'], str) or not re.fullmatch(r'[0-9a-f]{40}', receipt['runtime']['source_revision']): raise ValueError('consumer adapter identity mismatch')
    frames = wire['h2_frames']
    if not isinstance(frames, list) or not frames or not isinstance(frames[0], dict) or frames[0].get('type') != 4 or frames[0].get('stream') != 0 or frames[0].get('flags') != 0 or not isinstance(frames[0].get('settings'), list): raise ValueError('missing initial ordered settings')
    if not any(isinstance(f, dict) and f.get('type') == 1 and f.get('stream') == 1 for f in frames): raise ValueError('missing first request HEADERS frame')
    headers = wire['decoded_headers']
    if not isinstance(headers, list) or not headers: raise ValueError('missing headers')
    normalized_headers = []
    for entry in headers:
        if not isinstance(entry, list) or len(entry) != 2 or not all(isinstance(x, str) for x in entry): raise ValueError('bad header row')
        name, value = entry
        if value == '<redacted>': raise ValueError('redacted headers cannot establish parity')
        if name == ':authority':
            if value != f"127.0.0.1:{receipt['port']}": raise ValueError('authority differs from listener')
            value = '127.0.0.1:<port>'
        normalized_headers.append([name, value])
    if [row[0] for row in headers].count(':method') != 1 or [row[0] for row in headers].count(':path') != 1 or [row[0] for row in headers].count(':authority') != 1: raise ValueError('missing or duplicate request pseudo-headers')
    if [v for n, v in headers if n == ':method'] != ['GET'] or [v for n, v in headers if n == ':path'] != ['/parity']: raise ValueError('headers differ from scenario')
    return receipt, {'hello': hello(wire['client_hello_hex']), 'h2_frames': frames, 'decoded_headers': normalized_headers}


def compare(chrome, consumer):
    cr, cv = chrome; ur, uv = consumer
    if cr['certificate_der_sha256'] != ur['certificate_der_sha256'] or cr['certificate_spki_sha256'] != ur['certificate_spki_sha256']: raise ValueError('captures used different certificates')
    if cr['receiver_sha256'] != ur['receiver_sha256']: raise ValueError('captures used different receivers')
    if cv != uv: raise ValueError('observations differ under fixed normalization')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for arg in ('chrome-receipt', 'chrome-wire', 'chrome-binary', 'consumer-receipt', 'consumer-wire', 'consumer-binary', 'consumer-adapter', 'consumer-source', 'cert'):
        p.add_argument('--' + arg, required=True)
    args = p.parse_args(); pin = json.loads((ROOT / 'scripts/agent/chrome-oracle-pin.json').read_text())
    chrome = validate(args.chrome_receipt, args.chrome_wire, args.chrome_binary, ROOT / 'tools/parity/network/chrome-adapter.mjs', 'chrome', pin)
    consumer = validate(args.consumer_receipt, args.consumer_wire, args.consumer_binary, args.consumer_adapter, 'consumer', pin)
    revision = subprocess.check_output(['git', '-C', args.consumer_source, 'rev-parse', 'HEAD'], text=True).strip()
    status = subprocess.check_output(['git', '-C', args.consumer_source, 'status', '--porcelain'], text=True).strip()
    if status or revision != consumer[0]['source_revision'] or revision != consumer[0]['runtime']['source_revision']:
        raise ValueError('consumer source checkout differs from receipt')
    for path, expected in [('tools/parity/network/chrome-adapter.mjs', chrome[0]['adapter_sha256']), ('tools/parity/network/loopback.mjs', chrome[0]['receiver_sha256'])]:
        blob = subprocess.check_output(['git', '-C', str(ROOT), 'show', f"{chrome[0]['source_revision']}:{path}"])
        if hashlib.sha256(blob).hexdigest() != expected: raise ValueError('Chrome capture source revision differs')
    cert_der = ssl.PEM_cert_to_DER_cert(Path(args.cert).read_text())
    if hashlib.sha256(cert_der).hexdigest() != chrome[0]['certificate_der_sha256']:
        raise ValueError('provided certificate differs from capture')
    compare(chrome, consumer)
    print('selected transport observations match; this does not establish full network parity')


if __name__ == '__main__':
    try: main()
    except (ValueError, KeyError, TypeError, OSError, subprocess.CalledProcessError, json.JSONDecodeError) as error:
        print(f'comparison failed: {error}', file=sys.stderr); sys.exit(1)
