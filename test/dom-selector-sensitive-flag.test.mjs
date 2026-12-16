import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {_internal,ruleSelectors} from '../src/runtime/selectors.mjs';
for(const mode of ['chrome','spec'])test(`DOM explicit-sensitive modifier follows ${mode} profile`,()=>{
 const e=createEnvironment('<!doctype html><body><main><input type="TeXt" data-v="MiXeD"></main></body>',{domConformance:mode});
 try{
  const root=e.document.querySelector('main'),input=root.firstChild;
  assert.equal(input.matches('[type="TEXT"]'),true);assert.equal(input.matches('[data-v="mixed" i]'),true);
  for(const flag of ['s','S'])for(const [value,want]of [['MiXeD',true],['mixed',false]]){
   const sel=`[data-v="${value}" ${flag}]`;
   if(mode==='chrome'){assert.throws(()=>input.matches(sel),{name:'SyntaxError'});assert.throws(()=>root.querySelector(sel),{name:'SyntaxError'});continue;}
   assert.equal(input.matches(sel),want);assert.equal(root.querySelectorAll(sel).length,want?1:0);assert.equal(input.closest(sel),want?input:null);
  }
  if(mode==='spec'){
   assert.equal(input.matches('[type="TEXT" s]'),false);assert.equal(input.matches('[type="TeXt" s]'),true);
   for(const selector of [':is([data-v="MiXeD" s])',':where([data-v="MiXeD" s])',':not([data-v="mixed" s])',':nth-child(1 of [data-v="MiXeD" s])'])assert.equal(input.matches(selector),true,selector);
   assert.equal(root.matches(':has([data-v="MiXeD" s])'),true);
  }else assert.equal(input.matches(':is([data-v="MiXeD" s])'),false);
  for(const bad of ['[data-v="MiXeD" s i]','[data-v="MiXeD" ss]','[data-v="MiXeD" t]'])assert.throws(()=>input.matches(bad),{name:'SyntaxError'});
 }finally{e.reset()}
});
test('spec ASTs and DOM query caches do not leak across profiles or adoption',()=>{
 const a=createEnvironment('<!doctype html><body></body>',{domConformance:'spec'}),b=createEnvironment('<!doctype html><body></body>');
 try{
  const root=a.document.createElement('main');root.innerHTML='<i data-v="value"></i>';
  const selector='[data-v="value" s]';assert.equal(root.querySelector(selector),root.firstChild);assert.equal(root.querySelectorAll(selector).length,1);
  assert.deepEqual(ruleSelectors(selector),[]);assert.throws(()=>_internal.parseSelectorList(selector));
  b.document.adoptNode(root);assert.throws(()=>root.querySelector(selector),{name:'SyntaxError'});assert.throws(()=>root.querySelectorAll(selector),{name:'SyntaxError'});
  a.document.adoptNode(root);assert.equal(root.querySelector(selector),root.firstChild);
 }finally{a.reset();b.reset()}
});

test('empty documents with the same version cannot reuse another profile query',()=>{
 const a=createEnvironment(undefined,{domConformance:'spec'}),b=createEnvironment();
 try{const source=new a.window.Document(),target=new b.window.Document(),root=source.createElement('div');
  assert.equal(source.__version,target.__version);assert.equal(root.querySelector('[x=y s]'),null);assert.equal(root.querySelectorAll('[x=y s]').length,0);
  target.adoptNode(root);assert.throws(()=>root.querySelector('[x=y s]'),{name:'SyntaxError'});assert.throws(()=>root.querySelectorAll('[x=y s]'),{name:'SyntaxError'});
 }finally{a.reset();b.reset()}
});

test('direct Chrome selector controls retain exact native outcomes',()=>{
 const source=readFileSync(new URL('../scripts/rust-legacy-selector-probe.js',import.meta.url),'utf8'),control=JSON.parse(readFileSync(new URL('./fixtures/rust-legacy-selector-chrome158.json',import.meta.url)));
 assert.equal(createHash('sha256').update(source).digest('hex'),control.probeSha256);assert.equal(control.browser,'158.0.8127.88');assert.equal(control.executableSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
 const chrome=createEnvironment(),spec=createEnvironment(undefined,{domConformance:'spec'});
 try{const run=window=>new Function('globalThis','return '+source)(window).slice(2);assert.deepEqual(run(chrome.window),control.result.slice(2));
 const standard=run(spec.window),values=[[true,1,true],[false,0,false],[true,1,true],[true,1,true],[false,0,false],[true,1,true],[true,1,true],[true,1,true],[false,0,false],[true,1,true],[true,1,true]];
 for(let i=0;i<values.length;i++)assert.deepEqual(standard[i].slice(1),values[i],standard[i][0]);assert.deepEqual(standard.at(-1).slice(1),['SyntaxError']);
 }finally{chrome.reset();spec.reset()}
});

for(const mode of ['chrome','spec'])test(`escaped attribute modifier identifiers follow ${mode} policy`,()=>{
 const env=createEnvironment('<!doctype html><input type="TeXt" data-v="MiXeD">',{domConformance:mode});
 try{const input=env.document.querySelector('input');
  for(const flag of [String.raw`\69`,String.raw`\49`,String.raw`\000069`])assert.equal(input.matches('[data-v="mixed" '+flag+']'),true,flag);
  for(const flag of [String.raw`\73`,String.raw`\53`,String.raw`\000073`,String.raw`\000053 `]){
   const selector='[type="TeXt" '+flag+']';
   if(mode==='spec'){assert.equal(input.matches(selector),true);assert.equal(env.document.querySelectorAll(selector).length,1)}else assert.throws(()=>input.matches(selector),{name:'SyntaxError'});
  }
  for(const flag of [String.raw`\73 i`,String.raw`\73\69`,String.raw`\69s`,String.raw`\69 i`])assert.throws(()=>input.matches('[data-v="MiXeD" '+flag+']'),{name:'SyntaxError'});
 }finally{env.reset()}
});

test('query cache reads do not invoke a public document version getter',()=>{
 for(const method of ['querySelector','querySelectorAll']){
  const a=createEnvironment('<!doctype html>',{domConformance:'spec'}),b=createEnvironment('<!doctype html>');
  try{const root=a.document.createElement('main');root.innerHTML='<i x="y"></i>';const selector='[x=y s]',version=a.document.__version;root[method](selector);let calls=0;
   Object.defineProperty(a.document,'__version',{configurable:true,get(){calls++;b.document.adoptNode(root);return version}});
   const value=root[method](selector);assert.equal(method==='querySelector'?value: value[0],root.firstChild);assert.equal(calls,0);assert.equal(root.ownerDocument,a.document);
   b.document.adoptNode(root);assert.throws(()=>root[method](selector),{name:'SyntaxError'});assert.equal(calls,0);
  }finally{a.reset();b.reset()}
 }
});

for(const mode of ['chrome','spec'])test(`DOM sensitivity does not enable CSS stylesheet syntax (${mode})`,()=>{
 const env=createEnvironment('<!doctype html><style>input{color:red}:is([data-x="A" s]){color:rgb(1,2,3)}:is([data-x="A" s],[data-x="A"]){background-color:rgb(4,5,6)}</style><input data-x="A">',{domConformance:mode});
 try{const input=env.document.querySelector('input');
  assert.equal(input.matches(':is([data-x="A" s])'),mode==='spec');
  assert.equal(env.window.getComputedStyle(input).color,'rgb(255, 0, 0)');assert.equal(env.window.getComputedStyle(input).backgroundColor,'rgb(4, 5, 6)');
  assert.equal(env.window.CSS.supports('selector([data-x="A" s])'),false);
  assert.deepEqual(ruleSelectors('[data-x="A" s]'),[]);
 }finally{env.reset()}
});
