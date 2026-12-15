import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment, getParser, setParser } from '../src/runtime/index.mjs';
const X = 'http://www.w3.org/1999/xhtml';
const row = (parent, nodeType, name = '', namespace = null, value = '', attributes = []) => ({parent, nodeType, name, namespace, value, publicId:'', systemId:'', attributes});

test('detached HTML div uses the PI-aware fragment binding', () => {
  const { window, document } = createEnvironment('<html><body></body></html>');
  const original = getParser(); let calls = 0;
  try {
    setParser({...original, parseHtmlPiFragment(source) {
      calls++; if (calls === 2) { assert.equal(source, '<?p?>'); return {nodes:[row(-1,11), row(0,7,'p')]}; }
      assert.equal(source, '<?p a="b"?><template><?t x="1"?></template>');
      return {nodes:[row(-1,11), row(0,7,'p',null,'a="b"'), row(0,1,'template',X), row(2,11), row(3,7,'t',null,'x="1"')]};
    }});
    const div = document.createElement('div');
    div.innerHTML = '<?p a="b"?><template><?t x="1"?></template>';
    assert.equal(calls, 1);
    assert.equal(div.firstChild.nodeType, 7);
    assert.equal(div.firstChild.getAttribute('a'), 'b');
    assert.equal(div.lastChild.content.firstChild.nodeType, 7);
    assert.equal(div.lastChild.content.firstChild.ownerDocument, div.lastChild.content.ownerDocument);
    assert.equal(div.innerHTML, '<?p a="b"?><template><?t x="1"?></template>');
    const attached = document.createElement('div'); document.body.appendChild(attached);
    attached.innerHTML = '<?p?>';
    assert.equal(calls, 2);
    assert.equal(attached.firstChild.nodeType, 7);
  } finally { setParser(original); }
});

test('HTML PI serialization matches pinned Chrome', () => {
  const { document } = createEnvironment('<html><body></body></html>');
  const div = document.createElement('div');
  for (const [data, expected] of [['', '<?p ?>'], ['x', '<?p x?>'], ['a="b"', '<?p a="b"?>']]) {
    div.replaceChildren(document.createProcessingInstruction('p', data));
    assert.equal(div.innerHTML, expected);
  }
});

test('real HTML PI fragment parser matches pinned Chrome controls', {skip:typeof getParser().parseHtmlPiFragment !== 'function'}, async () => {
  const { readFile } = await import('node:fs/promises');
  const controls = JSON.parse(await readFile(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-html-pi-fragment/chrome-control.json', import.meta.url), 'utf8')).result;
  const { window, document } = createEnvironment('<html><body></body></html>');
  class XPi extends window.HTMLElement { constructor() { super(); this.setAttribute('upgraded', 'yes'); } }
  class PButton extends window.HTMLButtonElement { constructor() { super(); this.setAttribute('upgraded', 'yes'); } }
  window.customElements.define('x-pi', XPi);
  window.customElements.define('pi-button', PButton, {extends:'button'});
  for (const expected of controls) {
    const div = document.createElement('div');
    if (expected.attached) document.body.appendChild(div);
    div.innerHTML = expected.html;
    assert.deepEqual({html:expected.html, attached:expected.attached, serialized:div.innerHTML,
      types:Array.from(div.childNodes, node => node.nodeType),
      upgraded:div.querySelector('x-pi,button[is]')?.getAttribute('upgraded') ?? null}, expected);
    div.remove();
  }
});

test('PI parser receives document mode and form ancestry', () => {
  const original = getParser();
  const seen = [];
  try {
    setParser({...original, parseHtmlPiFragment(source, quirks, form) {
      seen.push([quirks, form]); return {nodes:[row(-1,11), row(0,7,'p')]};
    }});
    for (const [markup, form] of [['<!doctype html><html><body></body></html>', false], ['<html><body></body></html>', true]]) {
      const {document} = createEnvironment(markup), div = document.createElement('div');
      const parent = form ? document.createElement('form') : document.body;
      if (form) document.body.appendChild(parent);
      parent.appendChild(div);
      div.innerHTML = '<?p?>';
    }
    assert.deepEqual(seen, [[false, false], [true, true]]);
  } finally { setParser(original); }
});

test('real HTML PI parser keeps form and quirks context', {skip:typeof getParser().parseHtmlPiFragment !== 'function'}, async () => {
  const { readFile } = await import('node:fs/promises');
  const { rows } = JSON.parse(await readFile(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-html-pi-fragment/context-control.json', import.meta.url), 'utf8'));
  for (const expected of rows) {
    const markup = expected.mode === 'CSS1Compat' ? '<!doctype html><html><body></body></html>' : '<html><body></body></html>';
    const {document} = createEnvironment(markup), parent = document.createElement(expected.form ? 'form' : 'section'), div = document.createElement('div');
    document.body.appendChild(parent); parent.appendChild(div);
    div.innerHTML = '<?p?><table><form><input></form><tr><td>x</td></tr></table>';
    assert.deepEqual({mode:document.compatMode, form:expected.form, html:div.innerHTML}, expected);
  }
});

test('PI bridge refuses unpaired UTF-16 and accepts a valid pair', () => {
  const original = getParser(), seen = [];
  try {
    setParser({...original, parseHtmlPiFragment(source) { seen.push(source); return {nodes:[row(-1,11), row(0,7,'p')]}; }});
    const {document} = createEnvironment('<html><body></body></html>');
    for (const source of ['<?p?>\ud800', '<?p \udc00?>', '<?p \ud83d\ude00?>']) {
      document.createElement('div').innerHTML = source;
    }
    assert.deepEqual(seen, ['<?p \ud83d\ude00?>']);
  } finally { setParser(original); }
});

test('PI bridge falls back for untrusted or deep ancestry', () => {
  const original = getParser(); let calls = 0;
  try {
    setParser({...original, parseHtmlPiFragment() { calls++; return {nodes:[row(-1,11)]}; }});
    const {document} = createEnvironment('<html><body></body></html>');
    const form = document.createElement('form'), child = document.createElement('div');
    document.body.appendChild(form); form.appendChild(child);
    Object.defineProperty(form, 'localName', {get() { throw new Error('must not run'); }});
    child.innerHTML = '<?p?>';
    let parent = document.body;
    for (let i = 0; i < 1025; i++) { const next = document.createElement('div'); parent.appendChild(next); parent = next; }
    parent.innerHTML = '<?p?>';
    assert.equal(calls, 0);
  } finally { setParser(original); }
});

test('UTF-16 guard works without String.isWellFormed', async () => {
  const {execFileSync} = await import('node:child_process');
  const code = `
    String.prototype.isWellFormed = undefined;
    const {createEnvironment,getParser,setParser} = await import('./src/runtime/index.mjs');
    const base = getParser(), seen = [];
    setParser({...base,parseHtmlPiFragment(source){ seen.push(source); return {nodes:[{parent:-1,nodeType:11}]}; }});
    const {document} = createEnvironment('<html><body></body></html>');
    for (const source of ['<?p?>\\ud800','<?p?>\\udc00','<?p?>\\ud83d\\ude00']) document.createElement('div').innerHTML = source;
    if (seen.length !== 1 || seen[0] !== '<?p?>\\ud83d\\ude00') process.exit(1);
  `;
  execFileSync(process.execPath, ['--input-type=module', '-e', code], {cwd:new URL('..', import.meta.url)});
});

test('only a whole script without an earlier close bypasses PI parsing', () => {
  const original = getParser(), seen = [];
  try {
    setParser({...original, parseHtmlPiFragment(source) { seen.push(source); return {nodes:[row(-1,11)]}; }});
    const {document} = createEnvironment('<html><body></body></html>');
    const div = document.createElement('div');
    for (const source of ['<script>"<?x?>"</script>', '<script><!--<script><?x?></script>',
      '<script>x</ScRiPt><?p?><script>y</script>', '<script>x</script><?p?>']) div.innerHTML = source;
    assert.deepEqual(seen, ['<script>x</ScRiPt><?p?><script>y</script>', '<script>x</script><?p?>']);
  } finally { setParser(original); }
});

test('PI bridge ignores an accessor parser capability', () => {
  const original = getParser(); let touched = false;
  try {
    const binding = {...original};
    Object.defineProperty(binding, 'parseHtmlPiFragment', {get() { touched = true; throw Error('getter'); }});
    setParser(binding);
    const {document} = createEnvironment('<html><body></body></html>');
    document.createElement('div').innerHTML = '<?p?>';
    assert.equal(touched, false);
  } finally { setParser(original); }
});
