import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {runInNewContext} from 'node:vm';
import {createEnvironment} from '../src/runtime/index.mjs';

test('labels remain Chrome-equivalent across nested mixed namespaces, roots and public mutation sequences',()=>{
  const root=new URL('./fixtures/label-association-round3/',import.meta.url);
  const source=readFileSync(new URL('probe.js',root),'utf8');
  const fixture=JSON.parse(readFileSync(new URL('chrome158.json',root),'utf8'));
  assert.equal(createHash('sha256').update(source).digest('hex'),fixture.probeSha256);
  const {document}=createEnvironment('');
  const actual=runInNewContext(source,{document});
  assert.deepEqual(JSON.parse(JSON.stringify(actual)),fixture.result);
});

test('one-pass label records do not invoke inherited state-field getters or setters',()=>{
  const {document,window}=createEnvironment('<label id=l><span></span><input id=x></label><label for=x id=e></label>');
  const label=document.getElementById('l'), input=document.getElementById('x'), explicit=document.getElementById('e');
  const control=Object.getOwnPropertyDescriptor(window.Element.prototype,'control').get;
  const labels=Object.getOwnPropertyDescriptor(window.Element.prototype,'labels').get;
  for(const node of [document,document.documentElement,document.head,document.body,label,...label.childNodes,input,explicit])node.__children();
  const keys=['control','pending','active','kids','index','records','firstId'];
  const saved=keys.map(key=>Object.getOwnPropertyDescriptor(Object.prototype,key));
  let hits=0, actualControl,actualLabels;
  const reject=()=>{hits++;throw new Error('inherited association state accessor ran');};
  try {
    for(const key of keys)Object.defineProperty(Object.prototype,key,{__proto__:null,configurable:true,get:reject,set:reject});
    actualControl=control.call(label);actualLabels=labels.call(input);
  }finally{
    for(let i=0;i<keys.length;i++){if(saved[i])Object.defineProperty(Object.prototype,keys[i],saved[i]);else delete Object.prototype[keys[i]];}
  }
  assert.equal(hits,0);assert.equal(actualControl,input);assert.deepEqual(actualLabels,[label,explicit]);
});

for(const options of [{cssBackend:'js'},{cssBackend:'rust'},{cssBackend:'rust',cssRequestProtocol:'context-template-v1'}])test(`label activation and CSS state capture after clone/adopt: ${JSON.stringify(options)}`,()=>{
  const source=createEnvironment('<div id=group><label for=c id=l>Click</label><input id=c type=checkbox></div>',options);
  const target=createEnvironment('<style>input{color:rgb(1,2,3)}input:checked{color:rgb(4,5,6)}</style>',options);
  const group=source.document.getElementById('group').cloneNode(true);
  target.document.body.append(target.document.adoptNode(group));
  const label=group.querySelector('label'), input=group.querySelector('input');
  assert.equal(target.window.getComputedStyle(input).color,'rgb(1, 2, 3)');
  assert.equal(label.control,input);assert.deepEqual(input.labels,[label]);
  Object.defineProperty(label,'control',{get(){throw new Error('author control getter ran during activation');}});
  label.click();
  assert.equal(input.checked,true);assert.equal(target.document.activeElement,input);
  assert.equal(target.window.getComputedStyle(input).color,'rgb(4, 5, 6)');
  input.type='hidden';assert.equal(input.labels,null);
  label.click();assert.equal(input.checked,true);
  input.type='checkbox';input.id='changed';label.htmlFor='changed';label.click();
  assert.equal(input.checked,false);assert.equal(target.window.getComputedStyle(input).color,'rgb(1, 2, 3)');
});

test('fresh computed style follows form state, label activation, focus and ordinary mutations like Chrome',()=>{
  const root=new URL('./fixtures/label-association-round3/',import.meta.url);
  const source=readFileSync(new URL('form-state-probe.js',root),'utf8');
  const fixture=JSON.parse(readFileSync(new URL('form-state-chrome158.json',root),'utf8'));
  assert.equal(createHash('sha256').update(source).digest('hex'),fixture.probeSha256);
  const {document,window}=createEnvironment('');
  const actual=runInNewContext(source,{document,getComputedStyle:window.getComputedStyle});
  assert.deepEqual(JSON.parse(JSON.stringify(actual)),fixture.result);
});

test('unchanged legacy computed-style reads reuse private state and skip cascade callbacks',()=>{
  const {document,window}=createEnvironment('<style>input{color:rgb(1,2,3)}input:checked{color:rgb(4,5,6)}</style><input type=checkbox>');
  const input=document.querySelector('input'),read=input.getAttribute;
  let calls=0;const observers=document.__mo;
  input.getAttribute=function(name){calls++;return Reflect.apply(read,this,[name]);};
  const first=window.getComputedStyle(input);assert.ok(calls>0);calls=0;
  for(let i=0;i<20;i++)assert.equal(window.getComputedStyle(input),first);
  assert.equal(calls,0);assert.equal(document.__mo,observers,'no mutation observer registration');assert.equal(observers.length,0);
  const version=document.__version;
  input.checked=true;assert.equal(document.__version,version,'existing DOM version contract');
  const next=window.getComputedStyle(input);assert.ok(calls>0);assert.notEqual(next,first);
  assert.equal(next.color,'rgb(4, 5, 6)');assert.equal(first.color,'rgb(1, 2, 3)','legacy declarations remain snapshots');
  calls=0;assert.equal(window.getComputedStyle(input),next);assert.equal(calls,0);
  input.focus();const focused=window.getComputedStyle(input);assert.notEqual(focused,next);
  assert.equal(window.getComputedStyle(input),focused);input.blur();assert.notEqual(window.getComputedStyle(input),focused);
});

test('legacy computed-style cache keeps owner, backend and replacement-document provenance',()=>{
  const first=createEnvironment('<style>input{color:rgb(1,2,3)}input:checked{color:rgb(4,5,6)}</style><input type=checkbox>');
  const second=createEnvironment('<style>input{color:rgb(7,8,9)}input:checked{color:rgb(10,11,12)}</style>');
  const input=first.document.querySelector('input');assert.equal(first.window.getComputedStyle(input).color,'rgb(1, 2, 3)');
  second.document.body.append(second.document.adoptNode(input));assert.equal(second.window.getComputedStyle(input).color,'rgb(7, 8, 9)');
  input.checked=true;assert.equal(second.window.getComputedStyle(input).color,'rgb(10, 11, 12)');
  assert.equal(first.window.getComputedStyle(input).color,'rgb(10, 11, 12)');
  const view=second.window.getComputedStyle(input);input.remove();assert.equal(second.window.getComputedStyle(input).color,view.color);
  input.checked=false;assert.equal(second.window.getComputedStyle(input).color,'rgb(7, 8, 9)');
  second.reset('<style>input{color:rgb(13,14,15)}</style><input>');
  assert.equal(second.window.getComputedStyle(second.document.querySelector('input')).color,'rgb(13, 14, 15)');
});
