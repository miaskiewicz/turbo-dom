import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {createEnvironment} from '../src/runtime/index.mjs';

test('SVG and MathML PI contexts match pinned Chrome', async () => {
  const {rows} = JSON.parse(await readFile(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-html-pi-foreign/chrome-control.json',import.meta.url),'utf8'));
  const {document}=createEnvironment('<!doctype html><html><body></body></html>');
  for (const expected of rows) {
    const ns=expected.kind==='svg'?'http://www.w3.org/2000/svg':'http://www.w3.org/1998/Math/MathML';
    const el=document.createElementNS(ns,expected.tag); if(expected.encoding!==null)el.setAttribute('encoding',expected.encoding);
    el.innerHTML='<?p a="b"?><b>x</b><g/>';
    assert.deepEqual({kind:expected.kind,tag:expected.tag,encoding:expected.encoding,html:el.innerHTML,
      nodes:Array.from(el.childNodes,n=>[n.nodeType,n.nodeName,n.nodeValue,n.namespaceURI??null])},expected);
  }
});

test('foreign PI context rejects a forged namespace', async () => {
  const {getParser,setParser}=await import('../src/runtime/index.mjs'); const original=getParser(); let calls=0;
  try {setParser({...original,parseHtmlPiFragment(){calls++;return {nodes:[{parent:-1,nodeType:11}]};}});
    const {document}=createEnvironment('<html><body></body></html>');
    const svg=document.createElementNS('http://www.w3.org/2000/svg','g');svg.__ns='math';svg.innerHTML='<?p?>';
    assert.equal(calls,0);
  } finally {setParser(original);}
});

test('foreign names, integration points and adoption match Chrome', async () => {
  const {rows}=JSON.parse(await readFile(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-html-pi-foreign/edges-control.json',import.meta.url),'utf8'));
  const {document}=createEnvironment('<!doctype html><html><body></body></html>');
  for(const expected of rows){
    const ns=expected.kind==='svg'?'http://www.w3.org/2000/svg':'http://www.w3.org/1998/Math/MathML';
    const other=document.implementation.createHTMLDocument(),el=other.createElementNS(ns,expected.tag);
    if(expected.adopt)document.adoptNode(el);
    const owner=el.ownerDocument,form=owner.createElement('form');owner.body.appendChild(form);form.appendChild(el);
    el.innerHTML='<?p?><g/>';
    assert.deepEqual({kind:expected.kind,tag:expected.tag,adopt:expected.adopt,html:el.innerHTML,
      nodes:Array.from(el.childNodes,n=>[n.nodeType,n.nodeName,n.namespaceURI??null,n.ownerDocument===owner])},expected);
    form.remove();
  }
});

test('foreign PI context rejects a poisoned ancestor namespace', async () => {
  const {getParser,setParser}=await import('../src/runtime/index.mjs'); const original=getParser(); let calls=0;
  try {setParser({...original,parseHtmlPiFragment(){calls++;return {nodes:[{parent:-1,nodeType:11}]};}});
    const {document}=createEnvironment('<html><body></body></html>');
    const svg=document.createElementNS('http://www.w3.org/2000/svg','svg'), child=document.createElementNS('http://www.w3.org/2000/svg','g');
    document.body.appendChild(svg);svg.appendChild(child);svg.__ns='math';child.innerHTML='<?p?>';
    assert.equal(calls,0);
  } finally {setParser(original);}
});

test('annotation-xml PI encoding ignores untrusted public attribute copies', async () => {
  const {getParser,setParser}=await import('../src/runtime/index.mjs'); const original=getParser(); let calls=0;
  try {setParser({...original,parseHtmlPiFragment(){calls++;return {nodes:[{parent:-1,nodeType:11}]};}});
    const {document}=createEnvironment('<html><body></body></html>');
    const el=document.createElementNS('http://www.w3.org/1998/Math/MathML','annotation-xml');el.setAttribute('encoding','text/html');
    let touched=false; Object.defineProperty(el.__attrs[0], 'prefix', {get(){touched=true;throw Error('getter');}});
    el.innerHTML='<?p?>';assert.equal(calls,1);assert.equal(touched,false);
  } finally {setParser(original);}
});
