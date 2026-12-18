import test from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment, Node, Element} from '../src/runtime/index.mjs';
import {Event, EventTarget, KeyboardEvent, MouseEvent} from '../src/runtime/events.mjs';

test('standalone Node metadata requires a genuine receiver', () => {
  const node = new Node();
  for (const [name, expected] of [['nodeType', 0], ['nodeName', ''], ['nodeValue', null]]) {
    const getter = Object.getOwnPropertyDescriptor(Node.prototype, name).get;
    assert.equal(getter.call(node), expected);
    for (const receiver of [{}, null, Object.create(Node.prototype)]) {
      assert.throws(() => getter.call(receiver), TypeError);
    }
  }
});

test('standalone Element subclasses retain their real document and tree identity', () => {
  const env = createEnvironment('<body></body>', {observable:false});
  class HostElement extends Element {}
  const element = new HostElement(env.document, 'x-host');
  assert.equal(element.ownerDocument, env.document);
  assert.equal(element.localName, 'x-host');
  assert.equal(element instanceof HostElement, true);
  env.document.body.append(element);
  element.textContent = 'host content';
  assert.equal(env.document.querySelector('x-host'), element);
  assert.equal(element.textContent, 'host content');
  env.window.customElements.define('x-host', HostElement);
  const registered = new HostElement();
  assert.equal(registered.ownerDocument, env.document);
  assert.equal(registered.localName, 'x-host');
  assert.equal(registered instanceof HostElement, true);
  assert.equal(env.document.createElement('x-host') instanceof HostElement, true);
  env.reset();
});

test('standalone typed event dictionaries use boolean and string conversion', () => {
  const mouse = new MouseEvent('click', {altKey:'yes', ctrlKey:0});
  assert.equal(mouse.altKey, true);
  assert.equal(mouse.ctrlKey, false);
  let strings = 0;
  const keyboard = new KeyboardEvent('keydown', {
    key:{toString(){strings++;return 'Enter';}}, code:'Enter', repeat:1,
  });
  assert.equal(keyboard.key, 'Enter');
  assert.equal(keyboard.code, 'Enter');
  assert.equal(keyboard.repeat, true);
  assert.equal(strings, 1);
});

test('standalone event listener methods enforce argument counts and receiver brands', () => {
  const target = new EventTarget();
  for (const name of ['addEventListener', 'removeEventListener']) {
    assert.throws(() => target[name]('event'), TypeError);
  }
  for (const name of ['cancelBubble']) {
    const descriptor = Object.getOwnPropertyDescriptor(Event.prototype, name);
    assert.throws(() => descriptor.get.call({}), TypeError);
    assert.throws(() => descriptor.set.call({}, true), TypeError);
  }
  assert.throws(() => Event.prototype.initEvent.call({}, 'event'), TypeError);
});

test('default passive listeners apply to window and root DOM targets', () => {
  const env = createEnvironment('<body><div></div></body>', {domConformance:'spec',observable:false});
  try {
    for (const target of [env.window, env.document, env.document.documentElement, env.document.body]) {
      const callback = event => event.preventDefault();
      target.addEventListener('wheel', callback);
      const event = new env.window.Event('wheel', {cancelable:true});
      assert.equal(target.dispatchEvent(event), true);
      assert.equal(event.defaultPrevented, false);
      target.removeEventListener('wheel', callback);
    }
    const target = env.document.querySelector('div');
    target.addEventListener('wheel', event => event.preventDefault());
    assert.equal(target.dispatchEvent(new env.window.Event('wheel', {cancelable:true})), false);
    const uninitialized = env.document.createEvent('Event');
    assert.throws(() => target.dispatchEvent(uninitialized), {name:'InvalidStateError'});
  } finally {env.reset();}
});
