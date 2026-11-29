// Actual DOM APIs only: no host-injected mutation, synthetic pending reaction, or private hook.
// Invoked with a live same-origin child realm, in a fresh page. Results are JSON-only.
async (child) => {
  if (!child || child === globalThis || !child.document || child.document === document ||
      child.Element === Element) throw new Error('independent child realm required');
  const cases = {};
  const body = document.body;
  function setup(label) {
    const root = document.createElement('div');
    root.innerHTML = '<input type="checkbox" checked><input type="checkbox">';
    body.append(root);
    const first = root.firstElementChild;
    const second = first.nextElementSibling;
    const foreign = document.implementation.createHTMLDocument('foreign');
    const events = [];
    const observer = new MutationObserver(records => events.push('observer:' + records.length));
    observer.observe(root, { childList: true, subtree: true, attributes: true });
    return {label, root, first, second, foreign, events, observer};
  }
  const settled = async (state) => {
    await Promise.resolve();
    const afterMicrotask = state.events.slice();
    state.observer.disconnect();
    state.root.remove();
    return afterMicrotask;
  };
  {
    const s = setup('mutation-before-query');
    s.events.push('before-mutation');
    s.second.setAttribute('data-x', '1');
    s.events.push('after-mutation');
    const value = s.root.querySelector(':checked');
    s.events.push(value === s.first ? 'query:first' : 'query:other');
    const sync = s.events.slice();
    cases.mutationBeforeQuery = {sync, afterMicrotask: await settled(s)};
  }
  {
    const s = setup('custom-element-synchronous');
    const tag = 'x-pseudo-oracle-reaction';
    customElements.define(tag, class extends HTMLElement {
      connectedCallback() {
        s.events.push('connected:start');
        const value = s.root.querySelector(':checked');
        s.events.push(value === s.first ? 'connected:query-first' : 'connected:query-other');
        s.events.push('connected:end');
      }
    });
    const custom = document.createElement(tag);
    s.events.push('before-append');
    s.root.append(custom);
    s.events.push('after-append');
    const value = s.root.querySelector(':checked');
    s.events.push(value === s.first ? 'outer:query-first' : 'outer:query-other');
    const sync = s.events.slice();
    cases.synchronousReaction = {sync, afterMicrotask: await settled(s)};
  }
  for (const [label, destination] of [['sameRealmDocument', 'same'], ['childRealmDocument', 'child']]) {
    const s = setup(label);
    const target = destination === 'same' ? s.foreign : child.document;
    const originalGetter = Element.prototype.querySelector;
    const coercible = { [Symbol.toPrimitive](hint) {
      s.events.push('coerce:' + hint);
      target.adoptNode(s.root);
      s.events.push(s.root.ownerDocument === target ? 'adopted' : 'adopt-failed');
      return ':checked';
    }};
    s.events.push('before-query');
    const value = originalGetter.call(s.root, coercible);
    s.events.push(value === s.first ? 'query:first' : 'query:other');
    const sync = s.events.slice();
    cases[label] = {sync, ownerChanged: s.root.ownerDocument === target, afterMicrotask: await settled(s)};
  }
  {
    const s = setup('throwing-coercion');
    const sentinel = new Error('selector-coercion-sentinel');
    let same = false;
    s.events.push('before-query');
    try { s.root.querySelector({ [Symbol.toPrimitive]() {
      s.events.push('coerce'); s.foreign.adoptNode(s.root); s.events.push('adopted'); throw sentinel;
    }}); } catch (error) { same = error === sentinel; s.events.push(same ? 'same-sentinel' : 'other-error'); }
    const sync = s.events.slice();
    cases.throwingCoercion = {sync, sameSentinel: same, ownerChanged: s.root.ownerDocument === s.foreign,
      afterMicrotask: await settled(s)};
  }
  {
    const s = setup('invalid-receiver');
    const coercible = { [Symbol.toPrimitive]() { s.events.push('unexpected-coercion'); return ':checked'; } };
    let errorName = null;
    try { Element.prototype.querySelector.call({}, coercible); } catch (error) { errorName = error.name; }
    cases.invalidReceiver = {errorName, sync: s.events.slice(), afterMicrotask: await settled(s)};
  }
  {
    const s = setup('coercion-mutates-state');
    const coercible = { [Symbol.toPrimitive]() {
      s.events.push('coerce'); s.first.checked = false; s.second.checked = true; return ':checked';
    }};
    const value = s.root.querySelector(coercible);
    s.events.push(value === s.second ? 'query:second' : 'query:other');
    const sync = s.events.slice();
    cases.coercionMutatesState = {sync, afterMicrotask: await settled(s)};
  }
  return cases;
}
