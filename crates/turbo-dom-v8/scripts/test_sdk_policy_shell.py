"""POSIX SDK-policy orchestration controls; the Cargo stand-in does not validate SDK bytes."""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name('test_158_sdk_policy.sh')
CARGO = '''#!/usr/bin/env python3
import json, os, sys
with open(os.environ['POLICY_CALLS'], 'a') as log:
    log.write(json.dumps(sys.argv[1:]) + '\\n')
if 'test' in sys.argv:
    raise SystemExit(0)
archive = os.environ.get('RUSTY_V8_ARCHIVE_SHA256')
binding = os.environ.get('RUSTY_V8_SRC_BINDING_SHA256')
if not archive or not binding:
    print('unrelated failure' if os.environ.get('POLICY_BAD_MESSAGE') else 'requires an explicit patched SDK')
elif binding == '0' * 64:
    print('binding SHA-256 mismatch')
elif archive == '0' * 64:
    print('SHA-256 mismatch')
else:
    raise SystemExit(99)
raise SystemExit(1)
'''


@unittest.skipUnless(os.name == 'posix', 'SDK policy shell gate runs on POSIX')
class PolicyShellTests(unittest.TestCase):
    def run_policy(self, bad_message=False):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            script = root / 'repo/crates/turbo-dom-v8/scripts' / SCRIPT.name
            script.parent.mkdir(parents=True)
            shutil.copyfile(SCRIPT, script)
            (script.parent.parent / 'crate').mkdir()
            sdk = root / 'sdk'
            (sdk / 'obj').mkdir(parents=True)
            (sdk / 'obj/librusty_v8.a').write_bytes(b'archive fixture')
            (sdk / 'src_binding.rs').write_bytes(b'binding fixture')
            tools = root / 'bin'
            tools.mkdir()
            (tools / 'python3').symlink_to(sys.executable)
            for name in ('env', 'dirname', 'mkdir', 'grep'):
                location = shutil.which(name)
                self.assertIsNotNone(location)
                (tools / name).symlink_to(location)
            cargo = tools / 'cargo'
            cargo.write_text(CARGO)
            cargo.chmod(0o755)
            calls = root / 'calls.jsonl'
            env = dict(os.environ, PATH=str(tools),
                       CARGO_TARGET_DIR=str(root / 'target'), POLICY_CALLS=str(calls))
            env.pop('POLICY_BAD_MESSAGE', None)
            if bad_message:
                env['POLICY_BAD_MESSAGE'] = '1'
            self.assertIsNone(shutil.which('rg', path=env['PATH']))
            result = subprocess.run(['/bin/bash', str(script), str(sdk)],
                                    env=env, capture_output=True, text=True, check=False)
            return result, calls.read_text().splitlines()

    def test_all_negative_and_valid_controls_run_without_ripgrep(self):
        result, calls = self.run_policy()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(len(calls), 5)
        self.assertIn('policy negative controls and valid SDK passed', result.stdout)

    def test_unrelated_cargo_failure_is_not_accepted_as_sdk_rejection(self):
        result, calls = self.run_policy(bad_message=True)
        self.assertEqual(result.returncode, 12, result.stdout + result.stderr)
        self.assertEqual(len(calls), 1)


if __name__ == '__main__':
    unittest.main()
