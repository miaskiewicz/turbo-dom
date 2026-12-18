import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {createEnvironment} from '../src/runtime/index.mjs';

test('HTML fragment contexts match pinned Chrome', async () => {
  const {rows} = JSON.parse(await readFile(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-html-pi-context/chrome-control.json',import.meta.url),'utf8'));
  const {document} = createEnvironment('<!doctype html><html><body></body></html>');
  for (const expected of rows) {
    const el = document.createElement(expected.tag), form=document.createElement('form');
    if (expected.attached) { document.body.appendChild(form); form.appendChild(el); }
    el.innerHTML = '<?p a="b"?><b>x</b>';
    const parent = expected.tag === 'template' ? el.content : el;
    assert.deepEqual({tag:expected.tag,attached:expected.attached,html:el.innerHTML,nodes:Array.from(parent.childNodes,n=>[n.nodeType,n.nodeName,n.nodeValue])},expected);
    form.remove();
  }
});

test('HTML PI context selection rejects poisoned namespace records', async () => {
  const {getParser,setParser} = await import('../src/runtime/index.mjs');
  const original = getParser(); let calls = 0;
  try {
    setParser({...original,parseHtmlPiFragment(){ calls++; return {nodes:[{parent:-1,nodeType:11}]}; }});
    const {document} = createEnvironment('<html><body></body></html>');
    const svg = document.createElementNS('http://www.w3.org/2000/svg','svg'); svg.__ns = '';
    svg.innerHTML = '<?p?>';
    const form=document.createElement('form'), child=document.createElement('section');
    document.body.appendChild(form); form.appendChild(child); form.__ns = 'svg';
    child.innerHTML = '<?p?>';
    assert.equal(calls,0);
  } finally {setParser(original);}
});

test('raw-text fast path is limited to inputs without end-tag openers', async () => {
  const {getParser,setParser} = await import('../src/runtime/index.mjs');
  const original = getParser(), seen=[];
  try {
    setParser({...original,parseHtmlPiFragment(source) { seen.push(source); return {nodes:[{parent:-1,nodeType:11}]}; }});
    const {document} = createEnvironment('<html><body></body></html>');
    for (const tag of ['title','textarea','script','style','xmp','iframe','noembed','noframes','plaintext']) {
      const el=document.createElement(tag); el.innerHTML='prefix<?p?>'; el.innerHTML='prefix</x><?p?>';
    }
    assert.deepEqual(seen,Array(9).fill('prefix</x><?p?>'));
  } finally {setParser(original);}
});
