// HTMLInstallElement members (the <install> element; Chrome 158 install surface,
// miaskiewicz/turbo-dom#600). `manifest` / `manifestId` are URL-reflecting content attributes;
// `isValid` / `invalidReason` are the honest unverified state — no native install service
// validates a manifest, so the element is never valid and carries no reason (an install service
// and navigator.install belong to the embedder, turbo-surf#556). `onvalidationstatuschange` is
// the element's own event-handler IDL attribute (not a GlobalEventHandler; `oninstallresult`
// is). The interface object and its prototype chain to HTMLElement are built in browser_env.js;
// this runs after html_reflections.js so the member order is manifestId, manifest, isValid,
// invalidReason, onvalidationstatuschange, constructor (Chrome's order).
(function () {
  'use strict';
  const g = globalThis, ns = __tsNs, make = ns.makeNativeFunction;
  const proto = g.HTMLInstallElement && g.HTMLInstallElement.prototype;
  if (!proto) return;
  const define = Object.defineProperty, apply = Reflect.apply, StringValue = String, ErrorType = TypeError;
  const check = ns.domAccessor('nodeType', false, 'HTML:install');
  const brand = (receiver) => apply(check, receiver, []);
  const E = g.Element.prototype, getAttribute = E.getAttribute, setAttribute = E.setAttribute;
  const resolve = ns.resolveDocumentURL;
  const setString = (value, name) => { if (typeof value === 'symbol') throw new ErrorType("Failed to set the '" + name + "' property on 'HTMLInstallElement': Cannot convert a Symbol value to a string"); return StringValue(value); };
  const accessor = (name, get, set) => define(proto, name, { enumerable: true, configurable: true, get: make(get, 'get ' + name, 0), set: set ? make(set, 'set ' + name, 1) : undefined });

  // URL-reflecting DOMString: the content attribute resolved against the document base, "" when
  // absent. The setter is lenient (Chrome runs it with no argument as `undefined`).
  const urlMember = (name, attribute) => accessor(name,
    function () { brand(this); const value = apply(getAttribute, this, [attribute]); return value === null ? '' : resolve(this, value); },
    function (value) { brand(this); apply(setAttribute, this, [attribute, setString(value, name)]); });
  urlMember('manifestId', 'manifestid');
  urlMember('manifest', 'manifest');
  // Readonly validation state (get-only).
  accessor('isValid', function () { brand(this); return false; });
  accessor('invalidReason', function () { brand(this); return ''; });

  // onvalidationstatuschange: an event-handler IDL attribute specific to the install element.
  const add = g.EventTarget.prototype.addEventListener, remove = g.EventTarget.prototype.removeEventListener;
  const handlers = new WeakMap(), wmGet = WeakMap.prototype.get, wmSet = WeakMap.prototype.set;
  accessor('onvalidationstatuschange',
    function () { brand(this); const entry = apply(wmGet, handlers, [this]); return entry && entry.value || null; },
    function (value) {
      brand(this);
      value = typeof value === 'function' ? value : null;
      let entry = apply(wmGet, handlers, [this]);
      if (!entry) { entry = { value: null, callback: make(function (event) { const current = apply(wmGet, handlers, [this]); if (current && current.value && apply(current.value, this, [event]) === false) event.preventDefault(); }, 'onvalidationstatuschange', 1) }; apply(wmSet, handlers, [this, entry]); }
      if (value && !entry.value) apply(add, this, ['validationstatuschange', entry.callback]);
      if (!value && entry.value) apply(remove, this, ['validationstatuschange', entry.callback]);
      entry.value = value;
    });

  // Chrome lists the interface members before constructor and @@toStringTag.
  for (const key of ['constructor', Symbol.toStringTag]) { const descriptor = Object.getOwnPropertyDescriptor(proto, key); if (descriptor) { delete proto[key]; define(proto, key, descriptor); } }
})();
