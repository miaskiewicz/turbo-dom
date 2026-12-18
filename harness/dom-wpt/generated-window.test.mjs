import { test } from 'node:test';
import assert from 'node:assert/strict';
import { generatedWindow, gitBlobHash, UnsupportedGeneratedTest } from './generated-window.mjs';

test('generated window resolves META scripts before the test source', () => {
  const result = generatedWindow('dom/abort/event.any.js', '/dom/abort/event.any.html', '// META: global=window,dedicatedworker\n// META: script=../resources/helper.js\ntest(()=>{}, "a");');
  assert.deepEqual(result.resources, ['/resources/testharness.js', '/resources/testharnessreport.js', '/dom/resources/helper.js', '/dom/abort/event.any.js']);
  assert.deepEqual(result.globals, ['window', 'dedicatedworker']);
  assert.ok(result.html.includes('self.GLOBAL='));
  assert.ok(result.html.includes('<div id="log"></div>'));
  assert.ok(result.html.indexOf('/dom/resources/helper.js') < result.html.indexOf('/dom/abort/event.any.js'));
});

test('generated window rejects unsupported capabilities explicitly', () => {
  const cases = [
    ['dom/events/x.any.js', '/dom/events/x.any.worker.html', 'test(()=>{}, "x")'],
    ['dom/events/x.sub.window.js', '/dom/events/x.sub.window.html', 'test(()=>{}, "x")'],
    ['dom/events/x.any.js', '/dom/events/x.any.html?x=1', 'test(()=>{}, "x")'],
    ['dom/events/x.any.js', '/dom/events/x.any.html', '// META: global=worker\ntest(()=>{}, "x")'],
    ['dom/events/x.any.js', '/dom/events/x.any.html', '// META: script=https://outside.invalid/x.js\ntest(()=>{}, "x")'],
    ['dom/events/x.any.js', '/dom/events/x.any.html', '// META: variant=?x\ntest(()=>{}, "x")'],
    ['dom/events/x.any.js', '/dom/events/x.any.html', 'promise_test(async () => {});'],
    ['dom/events/x.any.js', '/dom/events/x.any.html', 'async_test(() => {});'],
    ['dom/events/x.any.js', '/dom/events/x.any.html', 'test_driver.click(x);'],
  ];
  for (const args of cases) assert.throws(() => generatedWindow(...args), UnsupportedGeneratedTest, args.join(' '));
});

test('only exact reviewed blobs can use async WPT APIs', () => {
  const file = 'dom/abort/synthetic.any.js';
  const variant = '/dom/abort/synthetic.any.html';
  const source = 'async_test(t => setTimeout(() => t.done(), 1), "timer");';
  assert.throws(() => generatedWindow(file, variant, source), UnsupportedGeneratedTest);
  assert.equal(generatedWindow(file, variant, source, { [file]: gitBlobHash(source) }).allowAsync, true);
  assert.throws(() => generatedWindow(file, variant, `${source} `, { [file]: gitBlobHash(source) }), UnsupportedGeneratedTest);
  const network = 'async_test(t => fetch("/x"));';
  assert.throws(() => generatedWindow(file, variant, network, { [file]: gitBlobHash(network) }), UnsupportedGeneratedTest);
  assert.throws(() => generatedWindow(file, '/dom/abort/synthetic.any.worker.html', source, { [file]: gitBlobHash(source) }), UnsupportedGeneratedTest);
});

test('generated adapter executes a synthetic synchronous file in Chrome', { skip: !process.env.WPT_CHROME || !process.env.WPT_PLAYWRIGHT }, async () => {
  const { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } = await import('node:fs');
  const { tmpdir } = await import('node:os');
  const { join } = await import('node:path');
  const { spawnSync } = await import('node:child_process');
  const { fileURLToPath } = await import('node:url');
  const root = mkdtempSync(join(tmpdir(), 'wpt-generated-'));
  try {
    mkdirSync(join(root, 'resources'));
    mkdirSync(join(root, 'dom', 'events'), { recursive: true });
    writeFileSync(join(root, 'resources', 'testharness.js'), `
      let onResult, onComplete;
      function add_result_callback(fn) { onResult = fn; }
      function add_completion_callback(fn) { onComplete = fn; }
      function test(fn, name) { try { fn(); onResult({name, status: 0}); }
        catch (e) { onResult({name, status: 1, message: e.message}); } }
      window.addEventListener('load', () => onComplete([], {status: 0}));
    `);
    writeFileSync(join(root, 'resources', 'testharnessreport.js'), '');
    writeFileSync(join(root, 'dom', 'events', 'synthetic.any.js'), `// META: global=window,dedicatedworker\ntest(() => {}, 'pass'); test(() => { throw Error('bad'); }, 'fail');`);
    const worker = fileURLToPath(new URL('./generated-chrome-worker.mjs', import.meta.url));
    const {createHash}=await import('node:crypto');
    const expected=Object.fromEntries(['dom/events/synthetic.any.js','resources/testharness.js','resources/testharnessreport.js'].map(name=>[name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')]));
    const run = spawnSync(process.execPath, [worker, root, 'dom/events/synthetic.any.js', '/dom/events/synthetic.any.html', process.env.WPT_CHROME, process.env.WPT_PLAYWRIGHT, JSON.stringify(expected)], { encoding: 'utf8', timeout: 15000 });
    assert.equal(run.status, 0, run.stderr);
    const result = JSON.parse(run.stdout);
    assert.deepEqual(result.results.map(({name, status}) => [name, status]), [['pass', 0], ['fail', 1]]);
    assert.equal(result.complete.status, 0);
    assert.ok(result.resources['dom/events/synthetic.any.js']);
  } finally { rmSync(root, { recursive: true, force: true }); }
});

test('generated Chrome rejects changed resources before launch', async () => {
  const {createHash}=await import('node:crypto');
  const {mkdtempSync,mkdirSync,rmSync,writeFileSync}=await import('node:fs');
  const {join,dirname}=await import('node:path');
  const {tmpdir}=await import('node:os');
  const {spawnSync}=await import('node:child_process');
  const root=mkdtempSync(join(tmpdir(),'wpt-generated-chrome-input-'));
  try {
    const file='dom/events/synthetic.any.js';
    const inputs={[file]:'// META: script=/resources/helper.js\ntest(()=>{},"x")','resources/testharness.js':'','resources/testharnessreport.js':'','resources/helper.js':''};
    for(const [name,value] of Object.entries(inputs)){mkdirSync(dirname(join(root,name)),{recursive:true});writeFileSync(join(root,name),value)}
    const expected=Object.fromEntries(Object.entries(inputs).map(([name,value])=>[name,createHash('sha256').update(value).digest('hex')]));
    const worker=new URL('./generated-chrome-worker.mjs',import.meta.url);
    for(const name of Object.keys(inputs)){
      writeFileSync(join(root,name),inputs[name]+' ');
      const run=spawnSync(process.execPath,[worker.pathname,root,file,'/dom/events/synthetic.any.html','unused','/unused',JSON.stringify(expected)],{encoding:'utf8',timeout:3000});
      assert.equal(run.status,0,run.stderr);
      const result=JSON.parse(run.stdout);assert.equal(result.resourceMismatch,true,name);assert.deepEqual(result.results,[]);
      writeFileSync(join(root,name),inputs[name]);
    }
  } finally {rmSync(root,{recursive:true,force:true});}
});
