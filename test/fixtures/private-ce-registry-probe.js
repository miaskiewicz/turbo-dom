(() => {
  const log = [];
  class XTest extends HTMLElement {
    connectedCallback() { log.push('connected'); }
    disconnectedCallback() { log.push('disconnected'); }
    adoptedCallback() { log.push('adopted'); }
  }
  Object.defineProperty(document, '__ceRegistry', {configurable:true, get() { throw new Error('registry getter'); }, set() { throw new Error('registry setter'); }});
  customElements.define('x-private-test', XTest);
  const el = document.createElement('x-private-test');
  document.body.appendChild(el);
  el.remove();
  const other = new DOMParser().parseFromString('<!doctype html><body></body>', 'text/html');
  Object.defineProperty(other, '__ceRegistry', {configurable:true, get() { throw new Error('other getter'); }, set() { throw new Error('other setter'); }});
  other.adoptNode(el);
  other.body.appendChild(el);
  return log;
})()
