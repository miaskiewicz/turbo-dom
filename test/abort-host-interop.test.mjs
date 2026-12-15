import { test } from 'node:test';
import assert from 'node:assert/strict';
import { addAbortListener } from 'node:events';
import { spawnSync } from 'node:child_process';
import { createServer } from 'node:http';
import vm from 'node:vm';
import { createEnvironment } from '../src/runtime/index.mjs';
import { AbortController, AbortSignal } from '../src/runtime/abort.mjs';

test('native Request and fetch accept and follow runtime signals', async () => {
  const {window} = createEnvironment();
  const controller = new window.AbortController();
  controller.signal.onabort = event => event.stopImmediatePropagation();
  const request = new window.Request('https://example.test/', {signal: controller.signal});
  const native = globalThis.AbortSignal.any([controller.signal]);
  assert.equal(await (await window.fetch('data:text/plain,ok', {signal:controller.signal})).text(), 'ok');
  const reason = new Error('cancel'); controller.abort(reason);
  assert.equal(request.signal.aborted, true); assert.equal(request.signal.reason, reason);
  assert.equal(native.aborted, true); assert.equal(native.reason, reason);
  await assert.rejects(window.fetch('data:text/plain,ok', {signal:controller.signal}), error => error === reason);
  assert.equal(Object.getOwnPropertyDescriptor(globalThis.AbortSignal.prototype, 'aborted').get.call(controller.signal), true);
});
test('in-flight native fetch cancels with the exact runtime reason', async () => {
  let received;
  const arrival = new Promise(resolve => received = resolve);
  const server = createServer(() => received());
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  try {
    const controller = new AbortController();
    controller.signal.onabort = event => event.stopImmediatePropagation();
    const fetchResult = fetch(`http://127.0.0.1:${server.address().port}/`, {signal:controller.signal});
    await arrival;
    const reason = new Error('in-flight'); controller.abort(reason);
    await assert.rejects(fetchResult, error => error === reason);
  } finally { server.closeAllConnections(); await new Promise(resolve => server.close(resolve)); }
});
test('native cancellation hooks detach and retain native event semantics', () => {
  const controller = new AbortController(); let calls = 0;
  const detached = addAbortListener(controller.signal, () => calls++);
  detached[Symbol.dispose]();
  addAbortListener(controller.signal, event => { assert.equal(event.isTrusted, true); calls++; });
  controller.abort(); assert.equal(calls, 1);
});
test('runtime signal works when passed through a VM realm', () => {
  const controller = new AbortController();
  const request = vm.runInNewContext('new Request("https://example.test", {signal})', {Request, signal:controller.signal});
  controller.abort('realm'); assert.equal(request.signal.reason, 'realm');
});
test('long timeouts do not keep the Node process alive', () => {
  const module = new URL('../src/runtime/abort.mjs', import.meta.url).href;
  const run = spawnSync(process.execPath, ['--input-type=module','-e', `import {AbortSignal} from ${JSON.stringify(module)}; AbortSignal.timeout(2 ** 32); console.log('done');`], {encoding:'utf8',timeout:3000});
  assert.equal(run.status, 0, String(run.error || run.stderr)); assert.equal(run.stdout.trim(), 'done');
});
test('dependent Request signals abort before runtime source listeners like Chrome 158', async () => {
  const {readFileSync} = await import('node:fs');
  const {createHash} = await import('node:crypto');
  const source = readFileSync(new URL('./fixtures/abort-request-order-control.js', import.meta.url), 'utf8');
  const evidence = JSON.parse(readFileSync(new URL('./fixtures/abort-request-order-chrome158.json', import.meta.url)));
  assert.equal(createHash('sha256').update(source).digest('hex'), evidence.probeSha256);
  assert.deepEqual(new Function('return ' + source)()(AbortSignal, AbortController, Request), evidence.result);
});
test('native-source Request reason visibility matches pinned Chrome 158', async () => {
  const {readFileSync} = await import('node:fs');
  const {createHash} = await import('node:crypto');
  const source = readFileSync(new URL('./fixtures/abort-native-request-reason-control.js', import.meta.url), 'utf8');
  const evidence = JSON.parse(readFileSync(new URL('./fixtures/abort-native-request-reason-chrome158.json', import.meta.url)));
  assert.equal(createHash('sha256').update(source).digest('hex'), evidence.probeSha256);
  assert.deepEqual(new Function('return ' + source)()(AbortSignal, globalThis.AbortController, Request), evidence.result);
});
