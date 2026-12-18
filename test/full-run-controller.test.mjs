import {test} from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';

test('full-run controller retains analysis errors and runs remaining commands',()=>{
 const result=spawnSync('python3',[fileURLToPath(new URL('../harness/dom-wpt/test_full_run_commands.py',import.meta.url))],{encoding:'utf8',timeout:15000});
 assert.equal(result.status,0,result.stderr||result.stdout);
 assert.match(result.stderr,/Ran 5 tests/);
});
