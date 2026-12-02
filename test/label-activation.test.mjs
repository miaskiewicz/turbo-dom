import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

function setup(html = '<label id=l><input id=c type=checkbox><span id=t><b id=n>text</b></span></label>') {
  const { document, window } = createEnvironment(html);
  return { document, window, get: id => document.getElementById(id), click: (id, init = {}) =>
    document.getElementById(id).dispatchEvent(new window.MouseEvent('click', { bubbles: true, cancelable: true, ...init })) };
}

for (const [name, html, target] of [
  ['wrapping label', undefined, 't'],
  ['nested label text', undefined, 'n'],
  ['explicit label', '<label id=l for=c><span id=t>text</span></label><input id=c type=checkbox>', 't'],
  ['label itself', undefined, 'l'],
]) test(`click dispatch activates ${name}`, () => {
  const { get, click } = setup(html);
  const log = [];
  for (const type of ['click', 'input', 'change']) get('c').addEventListener(type, () => log.push(type));
  assert.equal(click(target), true);
  assert.equal(get('c').checked, true);
  assert.deepEqual(log, ['click', 'input', 'change']);
});

test('label activation follows listeners and respects cancellation at target or ancestor', () => {
  for (const id of ['t', 'l']) {
    const { get, click } = setup();
    const log = [];
    get('t').addEventListener('click', () => log.push(['target', get('c').checked]));
    get('l').addEventListener('click', () => log.push(['label', get('c').checked]));
    get(id).addEventListener('click', event => event.preventDefault());
    assert.equal(click('t'), false);
    assert.equal(get('c').checked, false);
    assert.deepEqual(log, [['target', false], ['label', false]]);
  }
});

test('control activation happens once and canceled forwarded clicks restore checked', () => {
  const { get, click } = setup();
  const log = [];
  get('c').addEventListener('click', event => { log.push(get('c').checked); event.preventDefault(); });
  click('t');
  assert.equal(get('c').checked, false);
  assert.deepEqual(log, [true]);
  log.length = 0;
  click('c');
  assert.deepEqual(log, [true]);
  assert.equal(get('c').checked, false);
});

test('nonbubbling child clicks and generic Events do not activate an ancestor label', () => {
  const { get, click, window } = setup();
  click('t', { bubbles: false });
  get('t').dispatchEvent(new window.Event('click', { bubbles: true }));
  assert.equal(get('c').checked, false);
  click('l', { bubbles: false });
  assert.equal(get('c').checked, true);
});

for (const html of [
  '<input id=c type=checkbox disabled>',
  '<fieldset disabled><input id=c type=checkbox></fieldset>',
]) test(`label does not forward to disabled control: ${html}`, () => {
  const { get, click } = setup(`<label id=l for=c><span id=t>text</span></label>${html}`);
  let clicks = 0;
  get('c').addEventListener('click', () => clicks++);
  click('t');
  assert.equal(get('c').checked, false);
  assert.equal(clicks, 0);
});

for (const [tag, attrs] of [['a', 'href="#"'], ['button', 'type=button'], ['select', ''], ['textarea', ''], ['video', 'controls'], ['img', 'usemap="#m"'], ['details', '']]) {
  test(`interactive ${tag} descendant blocks label forwarding`, () => {
    const { get, click } = setup(`<label id=l for=c><${tag} id=t ${attrs}><span id=n>text</span></${tag}></label><input id=c type=checkbox>`);
    click('t');
    assert.equal(get('c').checked, false);
    if (get('n') && get('t').contains(get('n'))) { click('n'); assert.equal(get('c').checked, false); }
  });
}

test('nearest activation element prevents running every ancestor default', () => {
  const { get, click } = setup('<form id=f><label id=l for=c><button id=b><span id=t>text</span></button></label><input id=c type=checkbox></form>');
  let calls = 0;
  get('f').addEventListener('submit', event => { calls++; event.preventDefault(); });
  click('t');
  assert.equal(calls, 1);
  assert.equal(get('c').checked, false);
});

test('activation target is captured before a listener removes the clicked text', () => {
  const { get, click } = setup();
  get('t').addEventListener('click', () => get('t').remove());
  click('t');
  assert.equal(get('c').checked, true);
});

test('label resolves its control after listeners and nested click() stays bounded', () => {
  const { get, click } = setup('<label id=l for=c><span id=t>text</span></label><input id=c type=checkbox><input id=d type=checkbox>');
  get('t').addEventListener('click', () => { get('l').htmlFor = 'd'; });
  let calls = 0;
  get('d').addEventListener('click', () => { calls++; get('l').click(); });
  click('t');
  assert.equal(get('c').checked, false);
  assert.equal(get('d').checked, true);
  assert.equal(calls, 1);
});

test('label activation boundaries match the recorded Chrome Stable control', async () => {
  const { readFileSync } = await import('node:fs');
  const { runInNewContext } = await import('node:vm');
  const { createHash } = await import('node:crypto');
  const base = new URL('../crates/turbo-dom-browser-env/tests/oracles/label-activation-592/', import.meta.url);
  const source = readFileSync(new URL('probe.js', base), 'utf8');
  const control = JSON.parse(readFileSync(new URL('chrome158.json', base), 'utf8'));
  for (const [file, hash] of Object.entries(control.sources)) {
    assert.equal(createHash('sha256').update(readFileSync(new URL(file, base))).digest('hex'), hash, file);
  }
  for (const [name, expected] of Object.entries(control.result.cases)) {
    const { document, window } = createEnvironment('<body>');
    const actual = runInNewContext(`(${source})(${JSON.stringify(name)})`, { document, Event: window.Event, MouseEvent: window.MouseEvent });
    assert.deepEqual(JSON.parse(JSON.stringify(actual)), expected, name);
  }
});

test('text-node and PointerEvent targets use the nearest label activation', () => {
  const { get, window } = setup();
  get('n').firstChild.dispatchEvent(new window.MouseEvent('click', { bubbles: true }));
  assert.equal(get('c').checked, true);
  get('t').dispatchEvent(new window.PointerEvent('click', { bubbles: true }));
  assert.equal(get('c').checked, false);
});

test('programmatically nested labels select only the nearest label', () => {
  const { document, get, click } = setup('<label id=l for=c></label><input id=c type=checkbox><input id=d type=checkbox>');
  const inner = document.createElement('label');
  inner.htmlFor = 'd';
  inner.innerHTML = '<span id=t>text</span>';
  get('l').appendChild(inner);
  click('t');
  assert.equal(get('c').checked, false);
  assert.equal(get('d').checked, true);
});

test('nonactivating hidden inputs and standalone summaries allow label forwarding (Chrome 158)', async () => {
  const { readFileSync } = await import('node:fs');
  const { runInNewContext } = await import('node:vm');
  const { createHash } = await import('node:crypto');
  const root = new URL('./fixtures/label-round4/', import.meta.url);
  const source = readFileSync(new URL('probe.js', root), 'utf8');
  const expected = JSON.parse(readFileSync(new URL('chrome158-reviewed.json', root), 'utf8'));
  assert.equal(createHash('sha256').update(source).digest('hex'), expected.probeSha256);
  const { document, window } = createEnvironment();
  const actual = runInNewContext(source, { document, MouseEvent: window.MouseEvent });
  assert.deepEqual(JSON.parse(JSON.stringify(actual)), expected.rows);
});

test('only the first HTML summary of a details element owns its activation', () => {
  const { get, click } = setup('<label for=c><details id=d><div></div><summary id=t>first</summary><summary id=s>second</summary></details></label><input id=c type=checkbox>');
  click('t');
  click('s');
  assert.equal(get('c').checked, false);
});
