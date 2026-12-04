import test from 'node:test';
import assert from 'node:assert/strict';
import {validateCssResultProtocol,binaryResultProtocol} from '../src/runtime/css-result-protocol.mjs';
import {createEnvironment} from '../src/runtime/index.mjs';
import {createWindow} from '../src/runtime/window.mjs';
import {installGlobals} from '../src/environment/install.mjs';
test('CSS result protocol validates independently and never selects another backend',()=>{
 assert.equal(validateCssResultProtocol('js'),false);
 assert.equal(validateCssResultProtocol('rust','wire-v1'),false);
 assert.equal(validateCssResultProtocol('rust','native-state-v1'),true);
 assert.equal(validateCssResultProtocol('rust','wire-bin-v1'),false);
 assert.equal(binaryResultProtocol(),false);
 assert.equal(binaryResultProtocol('wire-v1'),false);
 assert.equal(binaryResultProtocol('wire-bin-v1'),true);
 for(const value of [null,{},'native-state','rust',0])assert.throws(()=>validateCssResultProtocol('rust',value),/cssResultProtocol/);
 assert.throws(()=>validateCssResultProtocol('js','native-state-v1'),/requires cssBackend/);
 assert.throws(()=>validateCssResultProtocol('js','wire-bin-v1'),/requires cssBackend/);
 for(const make of [options=>createEnvironment('<p>x</p>',options),options=>createWindow({},options)]){
  assert.throws(()=>make({cssBackend:'rust-style-state-experiment'}),/cssBackend/);
  assert.throws(()=>make({cssResultProtocol:'native-state-v1'}),/requires cssBackend/);
  assert.throws(()=>make({cssResultProtocol:'bad'}),/cssResultProtocol/);
  assert.throws(()=>make({cssResultProtocol:'wire-bin-v1'}),/requires cssBackend/);
  assert.throws(()=>make({cssBackend:'rust',cssResultProtocol:'wire-bin-v1',cssRequestProtocol:'context-template-v1'}),/wire-bin-v1 requires/);
 }
});
const binHtml='<style>.card{color:#112233;font-size:14px}.card.alt{color:#223344}.title{font-weight:bold;color:navy}p{line-height:1.4;color:#444}.card::before{content:"x";color:red}</style>'
 +'<div class="card"><h2 class="title">A</h2><p>a</p></div>'
 +'<div class="card alt"><h2 class="title">B</h2><p>b</p></div>';
function readAll(protocol){
 const installed=installGlobals({},{html:binHtml,cssBackend:'rust',cssResultProtocol:protocol});
 try{
  const doc=installed.env.document,read={};
  // Multiple elements at one version arm the batch (bulk) crossing.
  for(const el of doc.querySelectorAll('.card, .title, p')){
   const cs=installed.env.window.getComputedStyle(el);
   read[el.className+'/'+el.tagName]=['color','font-size','font-weight','line-height'].map(p=>cs.getPropertyValue(p)).join('|');
  }
  // A pseudo read is not batched, so it exercises the per-element retained path.
  read.before=installed.env.window.getComputedStyle(doc.querySelector('.card'),'::before').getPropertyValue('color');
  return read;
 }finally{installed.teardown()}
}
test('G2 binary result protocol yields the same computed values as the JSON wire',()=>{
 const json=readAll('wire-v1'),binary=readAll('wire-bin-v1');
 assert.deepEqual(binary,json);
 assert.match(binary['card/DIV'],/^rgb\(17, 34, 51\)/);
 assert.equal(binary.before,'rgb(255, 0, 0)');
});
test('installed native-state protocol survives reset and preserves old declaration snapshot',()=>{
 const installed=installGlobals({}, {html:'<style>p{color:red}</style><p>x</p>',cssBackend:'rust',cssResultProtocol:'native-state-v1'});
 try{
  const old=installed.env.window.getComputedStyle(installed.env.document.querySelector('p'));
  assert.equal(old.color,'rgb(255, 0, 0)');
  installed.env.reset('<style>p{color:blue}</style><p>y</p>');
  assert.equal(installed.env.window.getComputedStyle(installed.env.document.querySelector('p')).color,'rgb(0, 0, 255)');
  assert.equal(old.color,'rgb(255, 0, 0)');
 }finally{installed.teardown()}
});
