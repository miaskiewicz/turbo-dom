import assert from 'node:assert/strict';
import test from 'node:test';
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
