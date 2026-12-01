// Install before the capture imports so its intrinsic-integrity guard admits
// this observer. Count predicate visits, not elapsed time or DOM operations.
import assert from 'node:assert/strict';
const originalFind = Array.prototype.find;
let rootVisits = 0;
Array.prototype.find = function (predicate, receiver) {
  const roots = this.length > 0 && Object.hasOwn(this[0], 'parentScope');
  return Reflect.apply(originalFind, this, [function (...args) {
    if (roots) rootVisits++;
    return Reflect.apply(predicate, receiver, args);
  }]);
};
const { createEnvironment } = await import('../../src/runtime/index.mjs');
const { createDefaultCssCapture } = await import('../../src/runtime/css-default-capture.mjs');
const { readCssFactsNavigator } = await import('../../src/runtime/css-facts-navigator.mjs');
const { loadNativeCss } = await import('../opt-in-helpers/native.mjs');
const policy = JSON.parse(loadNativeCss().cssRuntimePolicyV1());
const sizes = [16, 32, 64], counts = [];
for (const size of sizes) {
  const { document } = createEnvironment('<body></body>');
  const hosts = [];
  for (let index = 0; index < size; index++) {
    const host = document.createElement('section');
    document.body.appendChild(host);
    const shadow = host.attachShadow({ mode: 'open' });
    const slot = document.createElement('slot');
    shadow.appendChild(slot);
    const child = document.createElement('span');
    host.appendChild(child);
    hosts.push({host, shadow, slot, child});
  }
  const capture = createDefaultCssCapture();
  rootVisits = 0;
  const snapshot = capture.capture(document, policy.snapshot);
  counts.push(rootVisits);
  const token = capture.selectorFacts(snapshot, policy.selectorFacts);
  const facts = readCssFactsNavigator(token);
  for (const {host, shadow, slot, child} of hosts) {
    assert.equal(facts.property(snapshot.nodeId(shadow), 'host'), snapshot.nodeId(host));
    assert.equal(facts.property(snapshot.nodeId(child), 'assignedSlot'), snapshot.nodeId(slot));
  }
  // Reordering a host must preserve the matching shadow owner and invalidate
  // the admitted selector view rather than reuse a root at its former position.
  document.body.insertBefore(hosts.at(-1).host, hosts[0].host);
  const changed = capture.capture(document, policy.snapshot);
  const changedToken = capture.selectorFacts(changed, policy.selectorFacts);
  assert.notEqual(changedToken, token);
  const changedFacts = readCssFactsNavigator(changedToken);
  for (const {host, shadow} of hosts)
    assert.equal(changedFacts.property(changed.nodeId(shadow), 'host'), changed.nodeId(host));
  const nestedHost = document.createElement('article');
  hosts[0].shadow.appendChild(nestedHost);
  const nestedRoot = nestedHost.attachShadow({mode:'closed'});
  const nested = capture.capture(document, policy.snapshot);
  const nestedToken = capture.selectorFacts(nested, policy.selectorFacts);
  assert.notEqual(nestedToken, changedToken);
  assert.equal(readCssFactsNavigator(nestedToken).property(nested.nodeId(nestedRoot), 'host'), nested.nodeId(nestedHost));
}
console.log(JSON.stringify({sizes, counts}));
assert.ok(counts.every((count, index) => count <= sizes[index] * 3), `shadow root lookup must be linear: ${counts}`);
