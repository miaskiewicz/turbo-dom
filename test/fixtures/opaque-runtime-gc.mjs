import assert from 'node:assert/strict';
import {createEnvironment} from '../../src/runtime/index.mjs';
const tick = () => new Promise(resolve => setTimeout(resolve, 5));
function makeRange() {
  const {document} = createEnvironment('<body></body>');
  const control = document.createElement('textarea'); control.value = 'abcdef';
  const range = control.createValueRange(1, 4);
  return {range, ref:new WeakRef(control)};
}
async function gone(ref) {
  for (let i = 0; i < 200; i++) {
    await tick(); global.gc(); await tick();
    if (!ref.deref()) return;
  }
  assert.fail('control retained');
}
let item = makeRange();
for (let i = 0; i < 5; i++) { await tick(); global.gc(); }
assert.ok(item.ref.deref());
assert.equal(item.range.endOffset, 4);
item.range.disconnect();
await gone(item.ref);
assert.equal(item.range.endOffset, 0);
item = makeRange(); const ref = item.ref; item = null;
await gone(ref);
