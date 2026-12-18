import assert from 'node:assert/strict';
import test from 'node:test';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import * as runtime from '../src/runtime/index.mjs';
import {createEnvironment} from '../src/runtime/index.mjs';

test('FormData constructs successful controls and delivers formdata', () => {
  const env = createEnvironment('<form><input name="field" value="one"><input name="off" disabled value="x"><input type="checkbox" name="check" value="yes" checked><input type="checkbox" name="unchecked" value="no"><select name="choice"><option value="a">A</option><option selected value="b">B</option></select><button name="submit" value="go">Go</button></form>');
  try {
    const {window, document} = env, form = document.querySelector('form');
    let events = 0;
    document.body.addEventListener('formdata', e => { events++; e.formData.append('added','event'); });
    const entries = [...new window.FormData(form, form.querySelector('button'))];
    assert.deepEqual(entries, [['field','one'],['check','yes'],['choice','b'],['submit','go'],['added','event']]);
    assert.equal(events, 1);
    assert.throws(() => new window.FormData({}), TypeError);
    assert.throws(() => new window.FormData(form, document.createElement('input')), TypeError);
    assert.throws(() => new window.FormData(form, document.createElement('button')), {name:'NotFoundError'});
  } finally { env.reset(); }
});

test('FormData omits disabled groups and preserves duplicate control order', () => {
  const env = createEnvironment('<form><fieldset disabled><legend><input name="same" value="legend"></legend><input name="off" value="fieldset"></fieldset><input name="same" value="two"><input><datalist><input name="off" value="datalist"></datalist><button name="off">Submit</button><input type="reset" name="off"><output name="off">out</output><select name="opts" multiple><optgroup disabled><option selected value="off">Off</option></optgroup><option selected disabled value="off2">Off</option><option selected value="yes">Yes</option></select><input name="upload" type="file"></form>');
  try {
    const {window, document} = env;
    const data = new window.FormData(document.querySelector('form'));
    assert.deepEqual([...data].slice(0,3), [['same','legend'],['same','two'],['opts','yes']]);
    const file = data.get('upload');
    assert.ok(file instanceof window.File);
    assert.equal(file.name, '');
    assert.equal(file.size, 0);
    assert.equal(file.type, 'application/octet-stream');
  } finally { env.reset(); }
});


test('FormData edges match pinned Chrome 158', () => {
  const source = readFileSync(new URL('./fixtures/npm-formdata-form-probe.js', import.meta.url), 'utf8');
  const control = JSON.parse(readFileSync(new URL('./fixtures/npm-formdata-form-chrome158.json', import.meta.url), 'utf8'));
  assert.equal(control.version, '158.0.8127.88');
  assert.equal(control.chromeExecutableSha256, '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
  assert.equal(createHash('sha256').update(source).digest('hex'), control.probeSha256);
  const env = createEnvironment();
  try { assert.deepEqual(new Function(`return (${source})`)()(env.window), control.result); }
  finally { env.reset(); }
});

test('FormDataEvent validates data and protects event trust and form entry state', () => {
  const env = createEnvironment('<form><input name="field" value="one"></form>');
  try {
    const {window, document} = env, form = document.querySelector('form');
    const data = new window.FormData();
    for (const args of [[], ['x'], ['x', null], ['x', {}], ['x', {formData:{}}]]) assert.throws(() => new window.FormDataEvent(...args), TypeError);
    const event = new window.FormDataEvent('x', {formData:data});
    assert.equal(event.formData, data);
    assert.equal(event.isTrusted, false);
    assert.equal(Object.prototype.toString.call(event), '[object FormDataEvent]');
    assert.throws(() => Object.getOwnPropertyDescriptor(window.FormDataEvent.prototype, 'formData').get.call({}), TypeError);
    assert.equal(runtime.dispatchTrustedEvent, undefined);
    assert.equal(window.dispatchTrustedEvent, undefined);
    let native;
    form.addEventListener('formdata', e => {
      native = e;
      if (e.isTrusted) {
        assert.throws(() => window.EventTarget.prototype.dispatchEvent.call({}, e), TypeError);
        assert.throws(() => form.dispatchEvent(e), {name:'InvalidStateError'});
        assert.equal(e.isTrusted, true);
      }
    });
    new window.FormData(form);
    assert.equal(native.isTrusted, true);
    assert.throws(() => window.EventTarget.prototype.dispatchEvent.call({}, native), TypeError);
    assert.equal(native.isTrusted, true);
    assert.throws(() => { native.isTrusted = true; }, TypeError);
    window.dispatchEvent(native);
    assert.equal(native.isTrusted, false);
    assert.equal(window.EventTarget.prototype.dispatchEvent.call(window, new window.Event('public')), true);
    new window.FormData(form);
    native.initEvent('x');
    assert.equal(native.isTrusted, false);
    new window.FormData(form);
    form.dispatchEvent(native);
    assert.equal(native.isTrusted, false);
    // The guard clears after each completed construction.
    assert.equal(new window.FormData(form).get('field'), 'one');
    const foreign = document.createElementNS('http://www.w3.org/2000/svg', 'button');
    foreign.type = 'submit';
    assert.throws(() => new window.FormData(form, foreign), TypeError);
  } finally { env.reset(); }
});
