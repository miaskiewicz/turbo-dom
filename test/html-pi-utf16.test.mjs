import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment,getParser,setParser} from '../src/runtime/index.mjs';
const units = s => Array.from({length:s.length},(_,i)=>s.charCodeAt(i));
const nsCodes = new Map([[null,0],['http://www.w3.org/1999/xhtml',1],['http://www.w3.org/2000/svg',2],['http://www.w3.org/1998/Math/MathML',3]]);
function wire(rows) {
  const out=[0x50493136,rows.length];
  for(const row of rows){const name=units(row.name),value=units(row.value),attrs=row.attrs??[];
    out.push(row.parent+1,row.type,nsCodes.get(row.ns??null),name.length,value.length,attrs.length,...name,...value);
    for(const attr of attrs){const n=units(attr.name),v=units(attr.value);out.push(0,n.length,v.length,...n,...v);}
  }
  return new Uint32Array(out);
}
const root={parent:-1,type:11,name:'',value:''};

test('UTF-16 PI provider receives and restores exact unpaired units', () => {
  const original=getParser(), source='<?p \ud800?><p a="\udc00">\ud800</p>';let calls=0;
  try {setParser({...original,parseHtmlPiFragmentUnits(input, quirks, form, name, ns){
    calls++;assert.deepEqual(Array.from(input),units(source));assert.equal(name,'div');assert.equal(ns,'');
    return wire([root,{parent:0,type:7,name:'p',value:'\ud800'},{parent:0,type:1,name:'p',value:'',ns:'http://www.w3.org/1999/xhtml',attrs:[{name:'a',value:'\udc00'}]},{parent:2,type:3,name:'',value:'\ud800'}]);
  }});
    const {document}=createEnvironment('<!doctype html><html><body></body></html>'),div=document.createElement('div');div.innerHTML=source;
    assert.equal(calls,1);assert.equal(div.firstChild.data,'\ud800');assert.equal(div.lastChild.getAttribute('a'),'\udc00');assert.equal(div.lastChild.textContent,'\ud800');assert.equal(div.innerHTML,source);
  } finally {setParser(original);}
});

test('UTF-16 wire rejects proxies without invoking their traps', () => {
  const original=getParser();let touched=false;
  try {setParser({...original,parseHtmlPiFragmentUnits(){return new Proxy(wire([root]),{get(){touched=true;throw Error('getter')},getOwnPropertyDescriptor(){touched=true;throw Error('trap')}});}});
    const {document}=createEnvironment('<html><body></body></html>');assert.throws(()=>{document.createElement('div').innerHTML='<?p \ud800?>';});assert.equal(touched,false);
  } finally {setParser(original);}
});

test('invalid UTF-16 wires leave the existing DOM intact', () => {
  const original=getParser();
  const valid=wire([root,{parent:0,type:7,name:'p',value:'\ud800'}]);
  const bad=[new Uint32Array([0x50493136,1]),new Uint32Array([0x50493136,1,1,11,0,0,0,0]),
    new Uint32Array([0x50493136,1,0,11,9,0,0,0]),new Uint32Array([...valid,0]),
    wire([root,{parent:0,type:3,name:'',value:'x'},{parent:1,type:7,name:'p',value:''}]),
    wire([root,{parent:0,type:1,name:'template',value:'',ns:'http://www.w3.org/1999/xhtml'},{parent:1,type:11,name:'',value:''},{parent:1,type:11,name:'',value:''}]),
    wire([root,{parent:0,type:1,name:'template',value:'',ns:'http://www.w3.org/1999/xhtml'}]),
    wire([root,{parent:0,type:1,name:'div',value:'',ns:'http://www.w3.org/1999/xhtml'},{parent:0,type:7,name:'p',value:''},{parent:1,type:7,name:'q',value:''}])];
  if(typeof SharedArrayBuffer==='function')bad.push(new Uint32Array(new SharedArrayBuffer(32)));
  if(Object.getOwnPropertyDescriptor(ArrayBuffer.prototype,'resizable')?.get)bad.push(new Uint32Array(new ArrayBuffer(32,{maxByteLength:64})));
  const detached=wire([root]);structuredClone(detached.buffer,{transfer:[detached.buffer]});bad.push(detached);
  try {for(const value of bad){setParser({...original,parseHtmlPiFragmentUnits(){return value;}});const {document}=createEnvironment('<html><body></body></html>'),div=document.createElement('div');div.innerHTML='<b>old</b>';
    assert.throws(()=>{div.innerHTML='<?p \ud800?>';});assert.equal(div.innerHTML,'<b>old</b>');}}
  finally {setParser(original);}
});

test('real UTF-16 fragment parser matches pinned Chrome', async () => {
  const {readFile}=await import('node:fs/promises');
  const {rows}=JSON.parse(await readFile(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-html-pi-utf16/chrome-control.json',import.meta.url),'utf8'));
  const {document}=createEnvironment('<!doctype html><html><body></body></html>');
  function snapshot(n){return {type:n.nodeType,name:n.nodeName,value:n.nodeValue,ns:n.namespaceURI??null,attrs:n.nodeType===1?Array.from(n.attributes,a=>[a.name,a.value]):[],children:Array.from((n.localName==='template'?n.content:n).childNodes,snapshot)};}
  for(const expected of rows){const el=expected.tag==='svg'?document.createElementNS('http://www.w3.org/2000/svg','svg'):expected.tag==='math'?document.createElementNS('http://www.w3.org/1998/Math/MathML','math'):document.createElement(expected.tag);el.innerHTML=expected.source;
    assert.deepEqual({tag:expected.tag,source:expected.source,html:el.innerHTML,nodes:Array.from((expected.tag==='template'?el.content:el).childNodes,snapshot)},expected);
  }
});

test('large UTF-16 source uses the exact bridge and rejects its new budget atomically', () => {
  const original=getParser();let calls=0;
  try {setParser({...original,parseHtmlPiFragmentUnits(){calls++;return wire([root]);}});
    const {document}=createEnvironment('<html><body></body></html>'),div=document.createElement('div');
    const prefix='<?p \ud800?>';
    div.innerHTML=prefix+'x'.repeat(1048576-prefix.length);assert.equal(calls,1);
    div.innerHTML=prefix+'x'.repeat(1048577-prefix.length);assert.equal(calls,2);
    div.innerHTML='<b>keep</b>';const child=div.firstChild;
    assert.throws(()=>{div.innerHTML=prefix+'x'.repeat(8*1024*1024+1-prefix.length);},RangeError);
    assert.equal(calls,2);assert.equal(div.firstChild,child);assert.equal(div.innerHTML,'<b>keep</b>');
  } finally {setParser(original);}
});

test('captured typed-array checks ignore later global tampering', () => {
  const original=getParser(), old=ArrayBuffer.isView;let touched=false;
  try {setParser({...original,parseHtmlPiFragmentUnits(){return new Proxy(wire([root]),{get(){touched=true;throw Error('getter');}});}});
    const {document}=createEnvironment('<html><body></body></html>');ArrayBuffer.isView=()=>true;
    assert.throws(()=>{document.createElement('div').innerHTML='<?p \ud800?>';});assert.equal(touched,false);
  } finally {ArrayBuffer.isView=old;setParser(original);}
});

test('UTF-16 wire accepts a genuine cross-realm fixed typed array', async () => {
  const vm=await import('node:vm'), original=getParser();
  const data=Array.from(wire([root,{parent:0,type:7,name:'p',value:'\ud800'}]));
  const foreign=vm.runInNewContext(`new Uint32Array(${JSON.stringify(data)})`);
  try {setParser({...original,parseHtmlPiFragmentUnits(){return foreign;}});
    const {document}=createEnvironment('<html><body></body></html>'),div=document.createElement('div');div.innerHTML='<?p \ud800?>';
    assert.equal(div.firstChild.data,'\ud800');
  } finally {setParser(original);}
});

test('malformed PI wire metadata cannot mutate existing children', () => {
  const original=getParser(), magic=0x50493136;
  const bad=[
    new Uint32Array([0,1,0,11,0,0,0,0]),
    new Uint32Array([magic,0]),
    new Uint32Array([magic,1000001]),
    new Uint32Array([magic,1,0,11,0,1,0,0,65]),
    new Uint32Array([magic,1,0,11,0,0,1,0,65]),
    new Uint32Array([magic,1,0,11,0,1,0,0,65536]),
    new Uint32Array([magic,2,0,11,0,0,0,0,1,1,0,0,0,0]),
    new Uint32Array([magic,2,0,11,0,0,0,0,1,7,1,0,0,0]),
    new Uint32Array([magic,2,0,11,0,0,0,0,1,1,1,0,0,2]),
    new Uint32Array([magic,2,0,11,0,0,0,0,1,1,1,0,0,1,9,0,0]),
  ];
  try {
    for (const value of bad) {
      setParser({...original,parseHtmlPiFragmentUnits(){return value;}});
      const {document}=createEnvironment('<html><body></body></html>'), target=document.createElement('div');
      target.innerHTML='<b>old</b>'; const old=target.firstChild;
      assert.throws(()=>{target.innerHTML='<?p \ud800?>';},TypeError);
      assert.equal(target.firstChild,old); assert.equal(target.innerHTML,'<b>old</b>');
    }
  } finally {setParser(original);}
});
