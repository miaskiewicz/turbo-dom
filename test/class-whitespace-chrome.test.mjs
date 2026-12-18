import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';
test('class token whitespace, live collections and conversion match Chrome',()=>{
 const source=readFileSync(new URL('./fixtures/class-whitespace-probe.js',import.meta.url),'utf8');const chrome=JSON.parse(readFileSync(new URL('./fixtures/class-whitespace-chrome158.json',import.meta.url),'utf8'));
 assert.equal(chrome.chromeSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');assert.equal(createHash('sha256').update(source).digest('hex'),chrome.probeSha256);const env=createEnvironment('<!doctype html><body></body>');
 try{assert.deepEqual(new Function(`return (${source})`)()(env.document),chrome.result);}finally{env.reset();}
});
test('parsed leading FEFF remains in attribute and text values',()=>{
 const env=createEnvironment('<!doctype html><body><span class="&#xfeff;">&#xfeff;text</span></body>');
 try { const span=env.document.querySelector('span');assert.equal(span.getAttribute('class'),'\ufeff');assert.equal(span.textContent,'\ufefftext');assert.equal(env.document.getElementsByClassName('\ufeff')[0],span); } finally {env.reset();}
});
test('parser preserves FEFF when host TextDecoder lacks ignoreBOM',async()=>{
 const {spawnSync}=await import('node:child_process');
 const entry=new URL('../src/runtime/buffer.mjs',import.meta.url).href;
 for(const setup of ["globalThis.TextDecoder=undefined;", "const Original=globalThis.TextDecoder;globalThis.TextDecoder=class {constructor(){this.real=new Original();}decode(bytes){return this.real.decode(bytes);}};", "globalThis.TextDecoder=class {constructor(){throw Error('unsupported');}};"]){
  const script=`void globalThis.fetch;${setup} const {unpack}=await import(${JSON.stringify(entry)});const input={n:1,m:1,packed:new Uint8Array(50),strMeta:new Uint32Array([1,1,1,1,1,1,5,0,3,4]),strBlob:new Uint8Array([120,99,108,97,115,115,239,187,191,239,187,191,120])};const decoded=unpack(input);if(decoded.attrValues[0]!=='\\ufeff'||decoded.strings[0]!=='\\ufeffx')process.exit(2);`;
  const child=spawnSync(process.execPath,['--input-type=module','-e',script],{encoding:'utf8'});assert.equal(child.status,0,child.stderr);
 }
});
