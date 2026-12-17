import test from 'node:test';
import assert from 'node:assert/strict';

// A transparent host tracer can retain targets before Web IDL wraps them.
const HostProxy = globalThis.Proxy;
const originals = new Map();
globalThis.Proxy = new HostProxy(HostProxy, {
  construct(target, args, newTarget) {
    const result = Reflect.construct(target, args, newTarget);
    if (typeof args[0] === 'function' && typeof args[1]?.apply === 'function') originals.set(result, args[0]);
    return result;
  },
});
let runtime;
try { runtime = await import('../src/runtime/index.mjs'); }
finally { globalThis.Proxy = HostProxy; }
const CharacterData = Object.getPrototypeOf(runtime.Text);
const {Range} = await import('../src/runtime/dom.mjs');

const methods = new Set([
  'appendChild','insertBefore','removeChild','replaceChild','isEqualNode','isSameNode','contains',
  'getRootNode','lookupNamespaceURI','lookupPrefix','isDefaultNamespace','cloneNode',
  'substringData','appendData','insertData','deleteData','replaceData',
  'getAttribute','hasAttribute','hasAttributes','setAttribute','removeAttribute','toggleAttribute',
  'getAttributeNS','hasAttributeNS','setAttributeNS','removeAttributeNS',
  'getAttributeNode','getAttributeNodeNS','setAttributeNode','setAttributeNodeNS','removeAttributeNode',
  'append','prepend','before','after','replaceWith','replaceChildren','moveBefore','remove',
  'matches','webkitMatchesSelector','closest','querySelector','querySelectorAll',
  'getElementsByTagNameNS','insertAdjacentElement','insertAdjacentText','checkVisibility','attachShadow',
  'setCustomValidity','checkValidity','reportValidity',
  'createAttribute','createCDATASection','createProcessingInstruction','createNSResolver','adoptNode',
  'getElementById','setStart','setEnd','collapse','selectNode','selectNodeContents','cloneContents','extractContents','deleteContents',
]);
const accessors = new Set([
  'childNodes','isConnected',
  'data','prefix','namespaceURI','attributes','style','classList','specified',
  'validity','willValidate','validationMessage',
  'implementation','clonable',
]);

test('preload-retained DOM members still reject non-node receivers', () => {
  assert.equal(globalThis.Proxy, HostProxy);
  const seen = new Set();
  for (const Type of [runtime.Node, runtime.Element, CharacterData, runtime.Text,
    runtime.Comment, runtime.ProcessingInstruction, runtime.Attr, runtime.Document,
    runtime.DocumentFragment, runtime.DocumentType, runtime.ShadowRoot, Range]) {
    for (const name of Object.getOwnPropertyNames(Type.prototype)) {
      const metadata = Type === runtime.Node && ['nodeType','nodeName','nodeValue'].includes(name)
        || Type === runtime.Attr && name === 'nodeType';
      if (!methods.has(name) && !accessors.has(name) && !metadata) continue;
      const descriptor = Object.getOwnPropertyDescriptor(Type.prototype, name);
      for (const slot of ['get', 'set', 'value']) {
        const original = originals.get(descriptor[slot]);
        if (!original) continue;
        if (metadata && slot === 'set') continue;
        seen.add(name);
        for (const receiver of [{}, null, () => {}]) {
          assert.throws(() => Reflect.apply(original, receiver, ['example', null]), TypeError, `${Type.name}.${name}`);
        }
      }
    }
  }
  for (const name of ['appendChild','getAttribute','data','style','isConnected','setCustomValidity']) {
    assert.equal(seen.has(name), true, `actual wrapped member ${name} was retained`);
  }
});

test('later selector adapters cannot expose preload-retained operations to invalid receivers', () => {
  const selectors = new Set(['matches','webkitMatchesSelector','closest','querySelector','querySelectorAll']);
  let retained = 0;
  for (const original of new Set(originals.values())) {
    if (!selectors.has(original.name)) continue;
    retained++;
    assert.throws(() => Reflect.apply(original, {}, ['div']), TypeError);
  }
  assert.ok(retained >= 7, 'actual Element, Document and Fragment selector members retained');
});

test('MutationObserver methods cannot borrow another receiver', () => {
  for (const name of ['observe','takeRecords']) {
    assert.throws(() => runtime.MutationObserver.prototype[name].call({}, {}), TypeError);
  }
});

test('ordinary DOM construction and dispatch still work after transparent preload tracing', () => {
  const env = runtime.createEnvironment('<body><button>press</button></body>', {observable:false});
  try {
    const button = env.document.querySelector('button');
    let clicks = 0;
    button.addEventListener('click', () => clicks++);
    button.click();
    assert.equal(clicks, 1);
    assert.equal(button.textContent, 'press');
    const text = env.document.createTextNode('text');
    text.appendData(' value');
    assert.equal(text.data, 'text value');
  } finally {env.reset();}
});
