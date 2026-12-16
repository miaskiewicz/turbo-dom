"""Run release prep in a scratch repo with build tools stubbed. Nothing publishes."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]


class ReleasePrep(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.repo = Path(self.temp.name)
        (self.repo / 'scripts/agent').mkdir(parents=True)
        for name in ['release-prep.sh', 'lib.sh']:
            shutil.copyfile(ROOT / 'scripts/agent' / name, self.repo / 'scripts/agent' / name)
        (self.repo / 'package.json').write_text('{"name":"scratch-only","version":"0.8.10"}')
        for path in ['Cargo.toml', *['crates/' + name + '/Cargo.toml' for name in ['turbo-dom', 'turbo-dom-layout', 'turbo-dom-raster', 'turbo-dom-browser-env']]]:
            p = self.repo / path
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text('[package]\nname="scratch-only"\nversion="0.8.10"\n')
        self.bin = self.repo / 'bin'
        self.bin.mkdir()
        npm = '''import json,os,pathlib,sys
r=pathlib.Path.cwd();args=sys.argv[1:]
with (r/'calls.jsonl').open('a')as f:f.write(json.dumps(['npm',*args])+'\\n')
if args[:1]==['run']:
 stage=args[1]
 if os.environ.get('FAIL_BUILD')==stage:sys.exit(7)
 paths={'build:wasm:pkg':'pkg','build:wasm:web':'pkg-web','build:css:wasm:pkg':'pkg-css','build:css:wasm:web':'pkg-css-web'}
 if stage in paths:
  directory=paths[stage];p=r/directory;p.mkdir(exist_ok=True)
  version='0.8.10' if os.environ.get('WRONG_MANIFEST')==directory else json.loads((r/'package.json').read_text())['version']
  (p/'package.json').write_text(json.dumps({'version':version}))
'''
        self.tool('npm', npm)
        self.tool('cargo', "import json,pathlib,sys\nwith pathlib.Path('calls.jsonl').open('a')as f:f.write(json.dumps(['cargo',*sys.argv[1:]])+'\\n')\n")
        for name in ['prepare-generated.py', 'check-versions.py']:
            (self.repo / 'scripts' / name).write_text("import json,pathlib,sys\nwith pathlib.Path('calls.jsonl').open('a')as f:f.write(json.dumps([" + repr(name) + ",*sys.argv[1:]])+'\\n')\n")
        (self.repo / 'scripts/check-no-selector-dual.sh').write_text('exit 0\n')

    def tool(self, name, body):
        path = self.bin / name
        path.write_text('#!' + sys.executable + '\n' + body)
        path.chmod(0o755)

    def run_prep(self, **overrides):
        env = os.environ | {'PATH': str(self.bin) + os.pathsep + os.environ['PATH']} | overrides
        result = subprocess.run(['bash', 'scripts/agent/release-prep.sh', '0.8.11'], cwd=self.repo, env=env, text=True, capture_output=True)
        calls = [json.loads(line) for line in (self.repo / 'calls.jsonl').read_text().splitlines()]
        return result, calls

    def test_builds_all_distributable_wasm_packages_before_final_guards(self):
        result, calls = self.run_prep()
        self.assertEqual(result.returncode, 0, result.stderr)
        stages = [row[2] for row in calls if row[:2] == ['npm', 'run']]
        self.assertEqual(stages, ['build:wasm:pkg', 'build:wasm:web', 'build:css:wasm:pkg', 'build:css:wasm:web', 'assemble:css'])
        self.assertEqual(calls[-1], ['check-versions.py'])
        for directory in ['pkg', 'pkg-web', 'pkg-css', 'pkg-css-web']:
            self.assertEqual(json.loads((self.repo / directory / 'package.json').read_text())['version'], '0.8.11')
        self.assertFalse(any('publish' in value or 'push' in value for row in calls for value in row))

    def test_stale_generated_manifest_refuses_success(self):
        result, calls = self.run_prep(WRONG_MANIFEST='pkg-css-web')
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('pkg-css-web/package.json: version 0.8.10, expected 0.8.11', result.stderr)
        self.assertNotIn(['check-versions.py'], calls)

    def test_build_failure_stops_later_stages(self):
        result, calls = self.run_prep(FAIL_BUILD='build:wasm:web')
        self.assertEqual(result.returncode, 7)
        self.assertNotIn(['npm', 'run', 'assemble:css'], calls)
        self.assertNotIn(['check-versions.py'], calls)


if __name__ == '__main__':
    unittest.main()
