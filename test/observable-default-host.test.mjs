import test from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {eventWindowOwnsScopedTarget,eventWindowOwnsScopedTargetInstance} from '../src/runtime/events.mjs';
import {Node as ModuleNode,Element as ModuleElement,Attr as ModuleAttr,isRuntimeElement} from '../src/runtime/dom.mjs';
import {createEnvironment,getObservableSupport} from '../src/runtime/index.mjs';
const native=getObservableSupport().available;
for(const mode of ['chrome-158','spec'])test(`native Observable complete interface graph ${mode}`,{skip:native?false:'matching genuine native Promise host unavailable'},()=>{
 const w=createEnvironment(undefined,{parser:'native',domConformance:mode}).window;
 assert.equal(typeof w.Observable,'function');
 const el=w.document.createElement('i');let first=0,second=0;
 el.onclick=()=>first++;el.dispatchEvent(new w.Event('click'));assert.equal(first,1);
 el.onclick=()=>second++;el.dispatchEvent(new w.Event('click'));assert.deepEqual([first,second],[1,1]);el.onclick=null;el.dispatchEvent(new w.Event('click'));assert.equal(second,1);
 assert.equal('oninput' in el,true);
 const xml=new w.DOMParser().parseFromString('<table xmlns="http://www.w3.org/1999/xhtml"><tbody><tr><th>x</th></tr></tbody></table>','application/xml');
 assert.equal(xml.documentElement instanceof w.HTMLTableElement,true);assert.equal(xml.documentElement instanceof w.Node,true);assert.equal(typeof xml.documentElement.when,'function');assert.equal(xml.documentElement.rows[0] instanceof w.HTMLTableRowElement,true);
 const xmlLink=new w.DOMParser().parseFromString('<link xmlns="http://www.w3.org/1999/xhtml"/>','application/xml').documentElement;assert.equal(xmlLink instanceof w.HTMLLinkElement,true);assert.equal(typeof xmlLink.when,'function');
 const unknown=w.document.createElement('notavalidknowntag'),clone=unknown.cloneNode();assert.equal(Object.getPrototypeOf(unknown),w.HTMLUnknownElement.prototype);assert.equal(Object.getPrototypeOf(clone),w.HTMLUnknownElement.prototype);
 for(const name of ['evaluate','createExpression','createNSResolver'])assert.equal(Object.getOwnPropertyDescriptor(w.Document.prototype,name).enumerable,true);
});

test('module constructors add private scoped-node membership without changing ordinary Window operators',{skip:native?false:'matching genuine native Promise host unavailable'},()=>{
 const a=createEnvironment(undefined,{parser:'native'}).window,b=createEnvironment(undefined,{parser:'native'}).window;
 const node=a.document.createElement('i'),attr=a.document.createAttribute('a');
 assert.equal(node instanceof ModuleElement,true);assert.equal(node instanceof ModuleNode,true);assert.equal(attr instanceof ModuleAttr,true);assert.equal(attr instanceof ModuleNode,true);
 assert.equal(node instanceof a.Element,true);assert.equal(node instanceof b.Element,false);
 const forged=Object.create(a.Element.prototype),proxy=new Proxy(node,{});
 assert.equal(forged instanceof a.Element,true);assert.equal(proxy instanceof a.Element,true);
 assert.equal(isRuntimeElement(forged),false);assert.equal(isRuntimeElement(proxy),false);
 for(const value of [forged,proxy]){assert.throws(()=>a.Element.prototype.getAttribute.call(value,'x'),TypeError);assert.throws(()=>a.EventTarget.prototype.when.call(value,'x'),TypeError);}
 assert.equal(forged instanceof ModuleElement,false);assert.equal(proxy instanceof ModuleElement,false);
 const oldPrototypeOnly=Object.create(ModuleElement.prototype);assert.equal(oldPrototypeOnly instanceof ModuleElement,true);assert.equal(isRuntimeElement(oldPrototypeOnly),false);assert.throws(()=>ModuleElement.prototype.getAttribute.call(oldPrototypeOnly,'x'),TypeError);
 const fallback=createEnvironment(undefined,{parser:'wasm',observable:false}).window;assert.notEqual(fallback.Element,ModuleElement);assert.equal(Object.create(fallback.Element.prototype) instanceof fallback.Element,true);
 class Child extends ModuleElement{}const fakeChild=Object.create(Child.prototype);assert.equal(fakeChild instanceof Child,true);assert.equal(fakeChild instanceof a.Element,false);
});

function isolated(source){
 const result=spawnSync(process.execPath,['--input-type=module','-e',source],{cwd:new URL('../',import.meta.url),encoding:'utf8',timeout:15000});
 assert.equal(result.status,0,result.stderr||result.stdout);return JSON.parse(result.stdout);
}
const freshSetup=`import assert from 'node:assert/strict';import Module from 'node:module';
 const loads=[],extension=Module._extensions['.node'];Module._extensions['.node']=function(module,path){loads.push(path);return extension(module,path)};
 const {createEnvironment}=await import('./src/runtime/index.mjs');`;
test('WASM and explicit opt-out never discover the optional Promise host',()=>{
 for(const parser of ['wasm','native']){
  const result=isolated(freshSetup+`
   for(const domConformance of ['chrome-158','spec']){
    const options={parser:${JSON.stringify(parser)},domConformance};${parser==='native'?'options.observable=false;':''}
    const w=createEnvironment('<b>fallback</b>',options).window;
    assert.equal(w.Observable,undefined);assert.equal(w.document.body.when,undefined);assert.equal(w.document.body.textContent,'fallback');
   }
   console.log(JSON.stringify(loads));`);
  assert.equal(result.some(path=>path.includes('promise-host.')),false);
  if(parser==='wasm')assert.deepEqual(result,[]);
 }
});
test('native default remains usable when loading the real Promise payload fails',()=>{
 const result=isolated(freshSetup.replace("return extension(module,path)","if(path.includes('promise-host.')){const error=Error('absent optional host');error.code='MODULE_NOT_FOUND';throw error;}return extension(module,path)")+`
  const w=createEnvironment('<b>fallback</b>',{parser:'native'}).window;
  assert.equal(w.Observable,undefined);assert.equal(w.document.body.when,undefined);assert.equal(w.document.body.textContent,'fallback');
  console.log(JSON.stringify({observable:typeof w.Observable,text:w.document.body.textContent}));`);
 assert.deepEqual(result,{observable:'undefined',text:'fallback'});
});
test('cached parser switches select the actual native host and keep live collections', {skip:native?false:'matching genuine native Promise host unavailable'},()=>{
 const html='<b>x</b>';
 for(const domConformance of ['chrome-158','spec']){
  for(const parser of ['native','wasm','auto','wasm','native']){
   let reads=0;const options={parser,domConformance,get observable(){reads++;return undefined;}};
   const w=createEnvironment(html,options).window;assert.equal(reads,1);
   assert.equal(typeof w.Observable,parser==='wasm'?'undefined':'function');
   const nodes=w.document.getElementsByTagName('b');assert.equal(nodes.length,1);
   w.document.body.append(w.document.createElement('b'));assert.equal(nodes.length,2);
   if(parser!=='wasm')assert.equal(w.document.body instanceof w.Node,true);
  }
 }
});

test('owned globals reject explicit scope promotion with intrinsic errors',()=>{
 const result=isolated(freshSetup+`
  const {withOwnedGlobalWindow}=await import('./src/runtime/owned-global-window.mjs');
  // Native loader bootstrap is trusted; Linux Node report generation reads global Error.
  const {getParser}=await import('./src/runtime/parser.mjs');getParser();
  assert.ok(loads.some(path=>path.includes('turbo-dom-parser.')));
  const bootstrapLoads=loads.filter(path=>path.includes('turbo-dom-parser.')).length;
  const descriptor=Object.getOwnPropertyDescriptor(globalThis,'Error'),IntrinsicError=Error;
  let reads=0,error;Object.defineProperty(globalThis,'Error',{configurable:true,get(){reads++;throw new IntrinsicError('guest Error');}});
  try{withOwnedGlobalWindow(()=>createEnvironment(undefined,{parser:'native',observable:true}));}catch(value){error=value;}
  finally{Object.defineProperty(globalThis,'Error',descriptor);}
  assert.equal(error.name,'NotSupportedError');assert.equal(Object.getPrototypeOf(error),IntrinsicError.prototype);assert.equal(reads,0);assert.equal(loads.filter(path=>path.includes('turbo-dom-parser.')).length,bootstrapLoads);
  console.log(JSON.stringify({name:error.name,reads}));`);
 assert.deepEqual(result,{name:'NotSupportedError',reads:0});
});

test('scoped channel ownership comes from private Window and target records',{skip:native?false:'matching genuine native Promise host unavailable'},()=>{
 const a=createEnvironment(undefined,{parser:'native'}).window,b=createEnvironment(undefined,{parser:'native'}).window,raw=createEnvironment(undefined,{parser:'native',observable:false}).window;
 const target=new a.EventTarget(),channel=new a.MessageChannel();
 assert.equal(eventWindowOwnsScopedTarget(a,a.EventTarget),true);
 assert.equal(eventWindowOwnsScopedTarget(a,b.EventTarget),false);
 assert.equal(eventWindowOwnsScopedTarget(raw,raw.EventTarget),false);
 for(const value of [target,channel.port1,channel.port2]){
  assert.equal(eventWindowOwnsScopedTargetInstance(a,value),true);
  assert.equal(eventWindowOwnsScopedTargetInstance(b,value),false);
 }
 assert.equal(eventWindowOwnsScopedTargetInstance(raw,new raw.EventTarget()),false);
 let traps=0;const forged=new Proxy({},{get(){traps++;throw Error('guest');}});
 assert.equal(eventWindowOwnsScopedTarget(forged,a.EventTarget),false);
 assert.equal(eventWindowOwnsScopedTarget(a,new Proxy(a.EventTarget,{})),false);
 assert.equal(eventWindowOwnsScopedTargetInstance(forged,target),false);
 assert.equal(eventWindowOwnsScopedTargetInstance(a,forged),false);
 assert.equal(eventWindowOwnsScopedTargetInstance(a,new Proxy(target,{})),false);
 assert.equal(traps,0);channel.port1.close();channel.port2.close();
});
test('explicit opt-out DocumentFragment keeps its bound document and class identity',()=>{
 const {window:w,document}=createEnvironment(undefined,{parser:'native',observable:false});
 const fragment=new w.DocumentFragment();
 assert.equal(fragment.ownerDocument,document);assert.equal(fragment instanceof w.DocumentFragment,true);
 fragment.append(document.createElement('i'));assert.equal(fragment.firstChild.ownerDocument,document);assert.equal(fragment.when,undefined);
});

test('scoped tag aliases keep real tag checks and illegal constructor behavior',{skip:native?false:'matching genuine native Promise host unavailable'},()=>{
 const w=createEnvironment('<div></div><i></i>',{parser:'native'}).window,Type=w.HTMLDivElement,div=w.document.querySelector('div');
 assert.equal(div instanceof Type,true);assert.equal(w.document.querySelector('i') instanceof Type,false);
 const prototypeOnlyDiv=Object.create(Type.prototype);
 assert.equal(prototypeOnlyDiv instanceof Type,true);
 assert.throws(()=>w.Element.prototype.getAttribute.call(prototypeOnlyDiv,'x'),TypeError);
 const raw=createEnvironment(undefined,{parser:'native',observable:false}).window,proxy=new Proxy(div,{});
 assert.equal(proxy instanceof Type,true);assert.equal(proxy instanceof raw.HTMLDivElement,false);
 assert.throws(()=>w.Element.prototype.getAttribute.call(proxy,'x'),TypeError);
 assert.throws(()=>new Type(),TypeError);assert.throws(()=>Type(),TypeError);
 class Child extends Type{}const prototypeOnly=Object.create(Child.prototype);
 assert.equal(prototypeOnly instanceof Child,true);assert.equal(div instanceof Child,false);assert.throws(()=>new Child(),TypeError);
});
