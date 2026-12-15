import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import vm from 'node:vm';
import {createEnvironment} from '../src/runtime/index.mjs';

for (const name of ['offset', 'input-type', 'value-edit', 'value-matrix', 'value-unicode', 'lifecycle', 'brands']) {
  test(`npm OpaqueRange matches Chrome 158 ${name}`, () => {
    const source = readFileSync(new URL(`./fixtures/opaque-${name}-probe.js`, import.meta.url), 'utf8');
    const chrome = JSON.parse(readFileSync(new URL(`./fixtures/opaque-${name}-chrome158.json`, import.meta.url), 'utf8'));
    assert.equal(chrome.chromeSha256, '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
    assert.equal(createHash('sha256').update(source).digest('hex'), chrome.probeSha256);
    const {document} = createEnvironment('<body></body>');
    const actual = vm.runInNewContext(source + '\nprobe(document)', {document});
    assert.deepEqual(JSON.parse(JSON.stringify(actual)), chrome.result);
  });
}

test('range interfaces brand receivers and reject unsupported connected geometry', () => {
  const {window, document} = createEnvironment('<body><input value=abcd></body>');
  const input = document.querySelector('input'), range = input.createValueRange(1, 3);
  assert.ok(range instanceof window.OpaqueRange);
  assert.ok(range instanceof window.AbstractRange);
  assert.ok(!(range instanceof window.Range));
  assert.equal('createValueRange' in document.createElement('div'), false);
  for (const C of [window.OpaqueRange, window.HTMLInputElement, window.HTMLTextAreaElement, window.DOMRectList]) assert.throws(() => new C(document), TypeError);
  for (const method of ['disconnect', 'getClientRects', 'getBoundingClientRect']) assert.throws(() => window.OpaqueRange.prototype[method].call({}), TypeError);
  for (const method of ['getClientRects', 'getBoundingClientRect']) assert.throws(() => range[method](), {name:'NotSupportedError'});
  const getter = Object.getOwnPropertyDescriptor(window.AbstractRange.prototype, 'startOffset').get;
  assert.equal(getter.call(range), 1);
  assert.throws(() => getter.call({}), TypeError);
  const nodeGetter = Object.getOwnPropertyDescriptor(window.NodeRange.prototype, 'startContainer').get;
  assert.throws(() => nodeGetter.call(range), TypeError);
});

test('range state survives hostile weak-map and wrapper mutations', () => {
  const {document} = createEnvironment('<body><input value=abcd></body>');
  const control = document.querySelector('input'), range = control.createValueRange(1, 3);
  control.getAttributeNS = () => { throw Error('guest method'); };
  Object.defineProperty(control, 'value', {value:'fake'});
  assert.equal(control.createValueRange(0, 4).endOffset, 4);
  Object.defineProperty(control, 'isConnected', {value:false});
  assert.throws(() => range.getClientRects(), {name:'NotSupportedError'});
  const get = WeakMap.prototype.get, set = WeakMap.prototype.set;
  let offsets;
  try {
    WeakMap.prototype.get = WeakMap.prototype.set = () => { throw Error('guest intrinsic'); };
    range.__startOffset = 100;
    range.__endOffset = 100;
    offsets = [range.startOffset, range.endOffset];
    range.disconnect();
    offsets.push(range.startOffset, range.endOffset);
  } finally { WeakMap.prototype.get = get; WeakMap.prototype.set = set; }
  assert.deepEqual(offsets, [1, 3, 0, 0]);
});

test('live runtime ranges keep controls alive until disconnected or collected', async () => {
  const {spawnSync} = await import('node:child_process');
  const {fileURLToPath} = await import('node:url');
  const run = spawnSync(process.execPath, ['--expose-gc', fileURLToPath(new URL('./fixtures/opaque-runtime-gc.mjs', import.meta.url))], {encoding:'utf8', timeout:10000});
  assert.equal(run.status, 0, run.stderr || run.error?.message);
});

test('connected geometry is explicitly unsupported; detached geometry matches Chrome', () => {
  const source = readFileSync(new URL('./fixtures/opaque-geometry-probe.js', import.meta.url), 'utf8');
  const chrome = JSON.parse(readFileSync(new URL('./fixtures/opaque-geometry-chrome158.json', import.meta.url), 'utf8'));
  assert.equal(chrome.chromeSha256, '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
  assert.equal(createHash('sha256').update(source).digest('hex'), chrome.probeSha256);
  const {document} = createEnvironment('<body></body>');
  const result = JSON.parse(JSON.stringify(vm.runInNewContext(source + '\nprobe(document)', {document})));
  assert.deepEqual(result.detached, chrome.result.detached);
  assert.deepEqual(result.disconnected, chrome.result.disconnected);
  assert.deepEqual(chrome.result.connected, [1, true]);
  assert.deepEqual(result.connected, ['NotSupportedError']);
});
