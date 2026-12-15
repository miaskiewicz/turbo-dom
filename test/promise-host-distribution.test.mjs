import test from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {readFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';

test('Promise artifact structural guards reject incomplete, mislabeled and changed inventories',()=>{
  const result=spawnSync(process.platform==='win32'?'python':'python3',[fileURLToPath(new URL('../scripts/test_promise_host_artifacts.py',import.meta.url))],{encoding:'utf8'});
  assert.equal(result.status,0,result.stdout+result.stderr);assert.match(result.stderr,/Ran 7 tests/);
});

test('optional ABI distribution stays separate from the existing parser CSS artifact family',()=>{
  const read=path=>readFileSync(new URL('../'+path,import.meta.url),'utf8');
  const plan=JSON.parse(read('native-promise/inventory.json')),ci=read('.github/workflows/ci.yml');
  assert.deepEqual(plan.targets,['linux-x64-gnu','linux-arm64-gnu','darwin-arm64','win32-x64-msvc']);
  assert.deepEqual(plan.unsupportedTargets,['linux-x64-musl','darwin-x64']);
  const job=ci.slice(ci.indexOf('  promise-host:'),ci.indexOf('  # ---- base: turbo-dom + turbo-dom-parser tests'));
  assert.ok(job.includes('node-version: '+plan.nodeVersion));assert.ok(job.includes('TURBO_DOM_PROMISE_HOST_REQUIRED:'));
  for(const target of plan.targets)assert.ok(job.includes('"target":"'+target+'"'));
  assert.ok(job.includes('node --test test/promise-host-native.test.mjs'));assert.ok(job.includes('check --target ${{ matrix.target }}'));
  assert.ok(job.includes('name: promise-host-node147-${{ matrix.target }}'));assert.ok(job.indexOf('Require actual native semantics')<job.indexOf('actions/upload-artifact'));
  for(const path of ['.github/workflows/publish.yml','.github/workflows/publish-resume.yml']){
    const source=read(path);assert.ok(source.includes('pattern: bindings-*'));assert.ok(source.includes('pattern: promise-host-node147-*'));
    assert.ok(source.includes('python scripts/css-artifacts.py bundle --artifacts artifacts'));
    assert.ok(source.includes('python scripts/promise-host-artifacts.py bundle --artifacts promise-artifacts'));
  }
  assert.ok(read('.github/workflows/publish-resume.yml').includes("hashFiles('native-promise/inventory.json') != ''"));
  const packageJson=JSON.parse(read('package.json'));assert.ok(packageJson.files.includes('native-promise/*.json'));
  assert.equal(packageJson.scripts['check:artifacts'],'python3 scripts/css-artifacts.py check && python3 scripts/promise-host-artifacts.py check');
});
