import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import vm from 'node:vm';
import {createEnvironment} from '../src/runtime/index.mjs';

test('constraint validity matches pinned Chrome controls', () => {
  const source=readFileSync(new URL('./fixtures/constraint-validity/probe.js',import.meta.url),'utf8');
  const oracle=JSON.parse(readFileSync(new URL('./fixtures/constraint-validity/chrome158.json',import.meta.url),'utf8'));
  assert.equal(createHash('sha256').update(source).digest('hex'),oracle.probeSha256);
  const env=createEnvironment('<!doctype html><body></body>');
  try { assert.deepEqual(JSON.parse(JSON.stringify(vm.runInNewContext(source,{document:env.document}))),oracle.result); }
  finally {env.reset()}
});

test('validity is live across realms and errors keep the tree unchanged', () => {
  const a=createEnvironment('<!doctype html><body></body>'), b=createEnvironment('<!doctype html><body></body>');
  try {
    const input=a.document.createElement('input'); input.required=true;
    const validity=input.validity;
    assert.equal(validity instanceof a.window.ValidityState,true);
    assert.equal(Object.prototype.toString.call(validity),'[object ValidityState]');
    assert.throws(()=>new a.window.ValidityState(),TypeError);
    const validGetter=Object.getOwnPropertyDescriptor(a.window.ValidityState.prototype,'valid').get;
    assert.throws(()=>validGetter.call({}),TypeError);
    b.document.body.append(input);
    assert.equal(validity.valueMissing,true);
    input.value='ok'; assert.equal(validity.valid,true);
    assert.equal(input.validity,validity);
    assert.throws(()=>input.setCustomValidity(),TypeError);
    assert.throws(()=>input.setCustomValidity(Symbol()),TypeError);
    assert.equal(input.parentNode,b.document.body);
    input.setCustomValidity('error'); assert.equal(input.reportValidity(),false);
  } finally {a.reset();b.reset()}
});

test('constraint review cases match Chrome and ignore shadowed JS state', () => {
  const source=readFileSync(new URL('./fixtures/constraint-validity/review-probe.js',import.meta.url),'utf8');
  const oracle=JSON.parse(readFileSync(new URL('./fixtures/constraint-validity/review-chrome158.json',import.meta.url),'utf8'));
  assert.equal(createHash('sha256').update(source).digest('hex'),oracle.probeSha256);
  const env=createEnvironment('<!doctype html><body></body>');
  try {assert.deepEqual(JSON.parse(JSON.stringify(vm.runInNewContext(source,{document:env.document}))),oracle.result);}
  finally {env.reset()}
});

test('captured form state resists replacement readers and WeakMap hooks', async () => {
  const {installFormValidationInternals}=await import('../src/runtime/form-validity.mjs');
  assert.throws(()=>installFormValidationInternals({}),TypeError);
  const div=createEnvironment('<!doctype html><body></body>');
  try {const input=div.document.createElement('input'),other=div.document.createElement('div');assert.throws(()=>input.checkValidity.call(other),TypeError);assert.throws(()=>input.setCustomValidity.call(other,''),TypeError);} finally {div.reset()}
  const env=createEnvironment('<!doctype html><body></body>');
  const get=WeakMap.prototype.get,set=WeakMap.prototype.set,URLParser=globalThis.URL;
  try {
    const input=env.document.createElement('input');input.required=true;
    const state=input.validity;
    WeakMap.prototype.get=WeakMap.prototype.set=function(){throw Error('guest WeakMap hook')};
    input.setCustomValidity('custom');assert.equal(state.customError,true);assert.equal(input.checkValidity(),false);
    input.setCustomValidity('');input.value='ok';assert.equal(state.valid,true);
    const url=env.document.createElement('input');url.type='url';url.value='https://example.test/';
    globalThis.URL=function(){throw Error('guest URL parser')};
    assert.equal(url.validity.typeMismatch,false);
  } finally {WeakMap.prototype.get=get;WeakMap.prototype.set=set;globalThis.URL=URLParser;env.reset()}
});

test('native text-control validation brands and step keywords match Chrome', () => {
  const source=readFileSync(new URL('./fixtures/constraint-validity/brand-step-probe.js',import.meta.url),'utf8');
  const oracle=JSON.parse(readFileSync(new URL('./fixtures/constraint-validity/brand-step-chrome158.json',import.meta.url),'utf8'));
  assert.equal(createHash('sha256').update(source).digest('hex'),oracle.probeSha256);
  const env=createEnvironment('<!doctype html><body></body>');
  try {assert.deepEqual(JSON.parse(JSON.stringify(vm.runInNewContext(source,{document:env.document}))),oracle.result);}
  finally {env.reset()}
});


test('validity uses private parsed and owned tree/attribute backing', () => {
  const source=readFileSync(new URL('./fixtures/constraint-validity/authority-probe.js',import.meta.url),'utf8');
  const oracle=JSON.parse(readFileSync(new URL('./fixtures/constraint-validity/authority-chrome158.json',import.meta.url),'utf8'));
  assert.equal(createHash('sha256').update(source).digest('hex'),oracle.probeSha256);
  for(const domConformance of ['chrome-158','spec']) {
    const env=createEnvironment('<!doctype html><body></body>',{domConformance});
    try {assert.deepEqual(JSON.parse(JSON.stringify(vm.runInNewContext(source,{document:env.document}))),oracle.result);}
    finally {env.reset()}
  }
});


test('validity text and pseudo state ignore own DOM field getters', () => {
  const env=createEnvironment('<!doctype html><body></body>');
  try {
    const area=env.document.createElement('textarea');area.required=true;
    area.append(env.document.createTextNode('ok'),env.document.createComment('skip'));
    const nested=env.document.createElement('span');nested.textContent='text';area.append(nested);
    for(const node of [area,nested]) Object.defineProperty(node,'textContent',{get(){throw Error('guest text')}});
    Object.defineProperty(area.firstChild,'data',{get(){throw Error('guest data')}});
    assert.equal(area.validity.valueMissing,false);
    assert.equal(area.value,'oktext');
    const select=env.document.createElement('select');select.required=true;
    select.innerHTML='<option><span>ok</span><!--skip--></option>';
    Object.defineProperty(select.firstChild,'textContent',{get(){throw Error('guest option text')}});
    assert.equal(select.validity.valueMissing,false);
    const input=env.document.createElement('input');input.required=true;
    for(const key of ['__ns','namespaceURI','localName','value','required','disabled','parentNode','__attrs','__kids']) Object.defineProperty(input,key,{configurable:true,get(){throw Error('guest '+key)}});
    assert.equal(input.matches(':invalid'),true);
    assert.equal(input.matches(':valid'),false);
  } finally {env.reset()}
});

test('captured parsing and range mutation ignore later host hooks', () => {
  const env=createEnvironment('<!doctype html><body></body>');
  const range=env.document.createElement('input');range.type='range';range.value='80';
  const area=env.document.createElement('textarea');area.required=true;
  const exec=RegExp.prototype.exec, StringValue=globalThis.String, finite=Number.isFinite;
  let value,text,missing,calls=0;
  try {
    RegExp.prototype.exec=()=>{calls++;return null};
    Number.isFinite=()=>{calls++;return false};
    globalThis.String=()=>{calls++;return ''};
    range.max='20';value=range.value;
    area.value='a\r\nb\rc';text=area.value;missing=area.validity.valueMissing;
  } finally {RegExp.prototype.exec=exec;globalThis.String=StringValue;Number.isFinite=finite;env.reset()}
  assert.deepEqual([value,text,missing,calls],['20','a\nb\nc',false,0]);
});

test('constraint intrinsics match pinned Chrome under guest replacement', () => {
  const source=readFileSync(new URL('../scripts/validity-intrinsic-probe.js',import.meta.url),'utf8');
  const oracle=JSON.parse(readFileSync(new URL('./fixtures/constraint-validity/intrinsic-chrome158.json',import.meta.url),'utf8'));
  assert.equal(createHash('sha256').update(source).digest('hex'),oracle.probeSha256);
  const env=createEnvironment('<!doctype html><body></body>');
  try {assert.deepEqual(new Function('document',`return ${source}`)(env.document),oracle.result);}
  finally {env.reset()}
});

test('internal validity flags ignore public ValidityState getters and global Number', () => {
  const source=readFileSync(new URL('../scripts/validity-private-result-probe.js',import.meta.url),'utf8');
  const oracle=JSON.parse(readFileSync(new URL('./fixtures/constraint-validity/private-result-chrome158.json',import.meta.url),'utf8'));
  assert.equal(createHash('sha256').update(source).digest('hex'),oracle.probeSha256);
  for(const domConformance of ['chrome-158','spec']) {
    const env=createEnvironment('<!doctype html><body></body>',{domConformance});
    try {assert.deepEqual(new Function('document',`return ${source}`)(env.document),oracle.result);}
    finally {env.reset()}
  }
});


for(const [kind,title] of [['state','native state checkpoints ignore own ownerDocument'],['invalid','native invalid events match Chrome with shadowed owners']]) {
  test(title,()=>{
    const source=readFileSync(new URL('../scripts/validity-'+kind+'-owner-probe.js',import.meta.url),'utf8');
    const oracle=JSON.parse(readFileSync(new URL('./fixtures/constraint-validity/'+(kind==='state'?'state':'invalid')+'-owner-chrome158.json',import.meta.url),'utf8'));
    assert.equal(createHash('sha256').update(source).digest('hex'),oracle.probeSha256);
    for(const domConformance of ['chrome-158','spec']) {
      const env=createEnvironment('<!doctype html><body></body>',{domConformance});
      try {assert.deepEqual(new Function('document',`return ${source}`)(env.document),oracle.result);}
      finally {env.reset()}
    }
  });
}

test('native invalid events stay protected during dispatch and lose trust on JS redispatch',()=>{
  const env=createEnvironment('<!doctype html><body></body>');
  try {
    const input=env.document.createElement('input');input.required=true;const observed=[];let saved;
    input.addEventListener('invalid',event=>{saved=event;observed.push(event.isTrusted);if(observed.length===1)assert.throws(()=>input.dispatchEvent(event),{name:'InvalidStateError'});});
    assert.equal(input.checkValidity(),false);
    input.dispatchEvent(saved);
    assert.deepEqual(observed,[true,false]);
    assert.equal(saved.isTrusted,false);
  } finally {env.reset()}
});


test('range keeps its bound when no step falls inside the interval', () => {
  const env=createEnvironment('<!doctype html><body><input type="range" value="0.5" max="0" step="1"></body>');
  try {
    const input=env.document.querySelector('input');
    assert.equal(input.value,'0');
    input.value='-5';
    assert.equal(input.value,'0');
    input.value='5';
    assert.equal(input.value,'0');
  } finally {env.reset()}
});
