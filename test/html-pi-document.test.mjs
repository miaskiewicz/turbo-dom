import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {execFileSync} from 'node:child_process';
import {createEnvironment} from '../src/runtime/index.mjs';
const evidence = new URL('../docs/evidence/dom-conformance-v0.8.11/npm-html-pi-document/', import.meta.url);
const html = '<!doctype html><?top k="v"?><html><head><style>p{color:rgb(1,2,3)}</style></head><body><?inside a="b"?><p id="p">text</p><template><?inner?></template><svg><circle/></svg></body></html>';

test('document PI, template, namespace and CSS match Chrome', async () => {
  const expected = JSON.parse(await readFile(new URL('html-pi-document-chrome.json', evidence), 'utf8')).result;
  const env = createEnvironment(html), {document, window} = env;
  const check = () => {
    const top = Array.from(document.childNodes).find(n => n.nodeType === 7);
    const pi = Array.from(document.body.childNodes).find(n => n.nodeType === 7);
    const template = document.querySelector('template');
    assert.deepEqual({mode:document.compatMode, top:[top.nodeType,top.target,top.getAttribute('k')],
      inside:[pi.nodeType,pi.target,pi.getAttribute('a'),pi.ownerDocument === document],
      template:[template.content.firstChild.nodeType,template.content.firstChild.target,template.content.firstChild.ownerDocument === template.content.ownerDocument],
      svg:document.querySelector('circle').namespaceURI,color:window.getComputedStyle(document.querySelector('p')).color,html:document.body.innerHTML}, expected);
  };
  check(); env.reset(html); check();
});

test('document PI marker cannot collide with author text or numeric references', async () => {
  const expected = JSON.parse(await readFile(new URL('html-pi-document-sentinel.json', evidence), 'utf8')).out;
  const sources = ['<?p?><p>x</p>', '<?p?><p>&#xF0000;&#xF0001;</p>', '<?p?><!--\u{f0000}\u{f0001}fake x--><p a="&#xF0000;">\u{f0000}</p>'];
  for (let i=0;i<sources.length;i++) {
    const {document} = createEnvironment('<!doctype html><html><body>'+sources[i]+'</body></html>');
    assert.deepEqual({html:document.body.innerHTML,nodes:Array.from(document.body.childNodes,n=>[n.nodeType,n.nodeName,n.nodeValue])}, expected[i]);
  }
});

test('PI document tokenizer drops deep trees without overflowing the stack', () => {
  const code = `
    const {getParser} = await import('./src/runtime/index.mjs'); const b = getParser();
    for (const html of ['<?p?>'+'<div>'.repeat(20000)+'</div>'.repeat(20000),
      '<?p?>'+'<template>'.repeat(5000)+'</template>'.repeat(5000),
      '<?p?><select><button><selectedcontent></selectedcontent></button><option selected><b>one</b></option></select>']) {
      const result=b.parseBuffer(html); if (!result.n && !result.nodeType?.length) process.exit(1);
    }
  `;
  execFileSync(process.execPath,['--input-type=module','-e',code],{cwd:new URL('..',import.meta.url),timeout:30000});
});

test('selectedcontent is populated with and without a document PI', async () => {
  const expected = JSON.parse(await readFile(new URL('html-pi-selectedcontent.json', evidence), 'utf8')).out;
  for (const [index, marker] of ['', '<?x?>'].entries()) {
    const {document} = createEnvironment(`<!doctype html><html><body>${marker}<select><button><selectedcontent></selectedcontent></button><option selected><b>One</b></option><option>Two</option></select><template><p>t</p></template></body></html>`);
    assert.deepEqual({html:document.body.innerHTML,content:document.querySelector('selectedcontent')?.innerHTML}, expected[index]);
  }
});

test('native CSS accepts PI nodes and rejects a poisoned PI target index', () => {
  const code = `
    const assert = (await import('node:assert/strict')).default;
    const {createEnvironment} = await import('./src/runtime/index.mjs');
    const source = '<!doctype html><?p?><html><head><style>p:empty{color:rgb(1,2,3)}</style></head><body><p id="p"><?x?></p></body></html>';
    const env = createEnvironment(source,{cssBackend:'rust'}), d = env.document;
    assert.equal(env.window.getComputedStyle(d.querySelector('p')).color,'rgb(1, 2, 3)');
    env.reset(source); assert.equal(env.window.getComputedStyle(d.querySelector('p')).color,'rgb(1, 2, 3)');
    const bad = createEnvironment(source.replace('id="p"','id="bad"'),{cssBackend:'rust'});
    const buffer = bad.document.__buf.soa, index = buffer.nodeType.findLastIndex(x=>x===7);
    buffer.tagId[index] = 4294967295;
    assert.throws(()=>bad.window.getComputedStyle(bad.document.querySelector('p')).color);
  `;
  execFileSync(process.execPath,['--input-type=module','-e',code],{cwd:new URL('..',import.meta.url),timeout:30000,env:{...process.env,TURBO_DOM_PARSER:'native'}});
});

test('PI document paths retain SVG attribute prefixes and template namespaces', async () => {
  const expected = JSON.parse(await readFile(new URL('html-pi-document-namespace.json', evidence), 'utf8')).out;
  for (const [index, marker] of ['<?p?>', '<?p?>&#65;'].entries()) {
    const {document} = createEnvironment(`<!doctype html><html><body>${marker}<svg><use xlink:href="#a" xml:lang="en" xmlns:xlink="http://www.w3.org/1999/xlink"/></svg><template><svg><g/></svg></template></body></html>`);
    const use = document.querySelector('use'), attr = use.getAttributeNodeNS('http://www.w3.org/1999/xlink','href');
    assert.deepEqual({html:document.body.innerHTML,name:attr.name,local:attr.localName,prefix:attr.prefix,ns:attr.namespaceURI,value:attr.value,svg:use.namespaceURI,template:document.querySelector('template').content.firstChild.namespaceURI}, expected[index]);
  }
});

test('numeric references stay literal in PI and comments', async () => {
  const expected = JSON.parse(await readFile(new URL('html-pi-document-numeric.json', evidence), 'utf8')).result;
  const {document} = createEnvironment('<!doctype html><?p &#xF0000;?><html><body><!--&#xF0000;&#xF0001;fake x--><p a="&#983040;&#xF0000!&#999999999999999999999999;">&#xF0000;&#983040!</p></body></html>');
  const pi = Array.from(document.childNodes).find(x=>x.nodeType===7), comment=document.body.firstChild, p=document.querySelector('p');
  assert.deepEqual({pi:pi.data,comment:comment.data,attr:p.getAttribute('a'),text:p.textContent,html:document.body.innerHTML},expected);
});
