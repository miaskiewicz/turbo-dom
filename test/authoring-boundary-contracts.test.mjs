import test from 'node:test';
import assert from 'node:assert/strict';
import userEvent from '@testing-library/user-event';
import {createEnvironment, Element} from '../src/runtime/index.mjs';

test('required unnamed radios, submit buttons and option text follow form validation rules', () => {
  const env = createEnvironment(`<form>
    <input id=radio type=radio required>
    <button id=submit required>submit</button><button id=reset type=reset>reset</button><button id=plain type=button>button</button>
    <input id=unknown type=unknown required>
    <select required><option>  A \t B \n </option></select><div></div>
  </form>`, {observable:false});
  try {
    const doc = env.document, radio = doc.getElementById('radio');
    assert.equal(radio.validity.valueMissing, true);
    radio.checked = true;
    assert.equal(radio.validity.valueMissing, false);
    const submit = doc.getElementById('submit');
    assert.equal(submit.willValidate, true);
    assert.equal(submit.validity.valueMissing, false);
    for (const id of ['reset','plain']) assert.equal(doc.getElementById(id).willValidate, false);
    const unknown = doc.getElementById('unknown');
    assert.equal(unknown.type, 'text');
    assert.equal(unknown.validity.valueMissing, true);
    unknown.value = 'present';
    assert.equal(unknown.validity.valueMissing, false);
    assert.equal(doc.querySelector('select').validity.valueMissing, false);
    const div = doc.querySelector('div');
    assert.equal(Object.getOwnPropertyDescriptor(Element.prototype, 'validity').get.call(div), undefined);
    assert.throws(() => Element.prototype.setCustomValidity.call(div, 'invalid'), TypeError);
    assert.throws(() => Element.prototype.checkValidity.call(div), TypeError);
  } finally {env.reset();}
});

test('FormData preserves a file selected through user-event upload', async () => {
  const env = createEnvironment('<form><input type=file name=upload></form>', {observable:false});
  try {
    const file = new env.window.File(['payload'], 'upload.txt', {type:'text/plain'});
    await userEvent.setup({document:env.document}).upload(env.document.querySelector('input'), file);
    const data = new env.window.FormData(env.document.querySelector('form'));
    assert.equal(data.get('upload'), file);
    assert.equal(data.get('upload').name, 'upload.txt');
  } finally {env.reset();}
});

test('CSS supports rejects malformed conditions instead of treating junk as a declaration', () => {
  const env = createEnvironment('', {observable:false});
  try {
    for (const condition of ['(unknown)', '((unknown))', '(display:block) xor (display:grid)', 'not not', 'not']) {
      assert.equal(env.window.CSS.supports(condition), false, condition);
    }
  } finally {env.reset();}
});

test('reportError requires an argument and safely handles authored stack replacements', () => {
  const env = createEnvironment('', {observable:false}), events = [];
  env.window.addEventListener('error', event => {events.push(event);event.preventDefault();});
  try {
    assert.throws(() => env.window.reportError(), TypeError);
    for (const stack of [17, '']) {
      const error = new Error('authored');
      error.stack = stack;
      env.window.reportError(error);
      const event = events.at(-1);
      assert.equal(event.error, error);
      assert.equal(event.filename, '');
      assert.equal(event.lineno, 0);
      assert.equal(event.colno, 0);
    }
    const {proxy, revoke} = Proxy.revocable({}, {});
    revoke();
    env.window.reportError(proxy);
    assert.equal(events.at(-1).error, proxy);
    assert.equal(events.at(-1).lineno, 0);
  } finally {env.reset();}
});

test('DOMTokenList no-op mutations preserve absent attributes and keep expandos separate', () => {
  const env = createEnvironment('<div></div>', {observable:false});
  try {
    const element = env.document.querySelector('div'), tokens = element.classList;
    tokens.remove('absent');
    assert.equal(element.hasAttribute('class'), false);
    assert.equal(tokens.toggle('absent', false), false);
    assert.equal(element.hasAttribute('class'), false);
    assert.throws(() => tokens.add(''), {name:'SyntaxError'});
    assert.throws(() => tokens.add('two tokens'), {name:'InvalidCharacterError'});
    tokens.add('first', 'second');
    assert.equal(Symbol.iterator in tokens, true);
    assert.equal('unknownMember' in tokens, false);
    Object.defineProperty(tokens, 'note', {value:'metadata',enumerable:true,configurable:true});
    assert.deepEqual(Object.keys(tokens), ['0','1','note']);
    assert.deepEqual([...tokens], ['first','second']);
    assert.equal(Object.getOwnPropertyDescriptor(tokens, 'unknownMember'), undefined);
    assert.equal(Object.getOwnPropertyDescriptor(tokens, '999'), undefined);
    assert.equal(element.className, 'first second');
  } finally {env.reset();}
});
