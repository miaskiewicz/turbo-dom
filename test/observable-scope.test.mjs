import test from 'node:test';
import {spawnSync} from 'node:child_process';
import assert from 'node:assert/strict';
import {createEnvironment,getObservableSupport} from '../src/runtime/index.mjs';
import {isNativeCssNode,isRuntimeElement,readNativeCssOwner,readNativeCssParent,createWindowTextRealm} from '../src/runtime/dom.mjs';
import {EventTarget as RawTarget,eventWindowHasScopedTargets,createEventTargetScope,createScopedEventTargetConstructor,isScopedEventTargetConstructor,registerScopedEventTarget,setEventTargetScopeWindow,setEventTargetScopeWhen,nativeScopedEventTargetPrototype,eventTargetObservableTypes} from '../src/runtime/events.mjs';
import {isRuntimePortConstructor,isRuntimeChannelConstructor,readRuntimeChannelPorts,runtimePortPostMessage} from '../src/runtime/window.mjs';
import {validRuntimeAbortProvider} from '../harness/dom-wpt/runtime-abort-provider.mjs';
const available=getObservableSupport().available;
for(const mode of ['chrome-158','spec']) {
  const scoped=(name,fn)=>test(`${mode} scoped Observable ${name}`,{skip:available?false:'native Promise host unavailable'},fn);
  scoped('keeps explicit opt-outs and other scopes separate',()=>{
    const before=createEnvironment(undefined,{observable:false}).window,w=createEnvironment(undefined,{observable:true,domConformance:mode}).window,after=createEnvironment(undefined,{observable:false}).window;
    for(const plain of [before,after]) {
      assert.equal(plain.EventTarget,RawTarget);assert.equal(plain.Observable,undefined);
      for(const value of [plain.EventTarget.prototype,plain.Node.prototype,plain.document.body,plain.AbortSignal.prototype])assert.equal('when' in value,false);
      assert.equal(eventWindowHasScopedTargets(plain),false);
    }
    const withoutOrigin=new before.EventTarget();
    assert.throws(()=>w.EventTarget.prototype.when.call(withoutOrigin,'x'),{name:'NotSupportedError'});
    assert.throws(()=>w.EventTarget.prototype.when.call(before.document.body,'x'),{name:'NotSupportedError'});
    assert.throws(()=>w.EventTarget(),TypeError);
    const other=createEnvironment(undefined,{observable:true,domConformance:mode}).window;
    for(const name of ['EventTarget','Node','Element','CharacterData','Text','Comment','Document','DocumentFragment','HTMLInputElement'])assert.notEqual(w[name],other[name],name);
    assert.equal(eventWindowHasScopedTargets(w),true);assert.equal(eventWindowHasScopedTargets(new Proxy(w,{})),false);
    assert.equal(Object.getPrototypeOf(w.EventTarget.prototype),Object.prototype);
    assert.equal(Object.getPrototypeOf(w.Node.prototype),w.EventTarget.prototype);
    assert.equal(Object.getPrototypeOf(w.Element.prototype),w.Node.prototype);
    assert.equal(Object.getPrototypeOf(w.Text.prototype),w.CharacterData.prototype);
    assert.equal(Object.getPrototypeOf(w.CharacterData.prototype),w.Node.prototype);
    assert.equal(Object.getPrototypeOf(w.Document.prototype),w.Node.prototype);
    assert.equal(Object.getPrototypeOf(w.HTMLElement.prototype),w.Element.prototype);assert.equal(Object.getPrototypeOf(w.HTMLDivElement.prototype),w.HTMLElement.prototype);
    assert.equal(w.Node.ELEMENT_NODE,1);assert.equal(w.Element.DOCUMENT_NODE,9);
    assert.equal(Object.getOwnPropertyDescriptor(w.EventTarget,'prototype').writable,false);
    const target=new w.EventTarget();assert.equal(target.constructor,w.EventTarget);assert.equal(Object.getPrototypeOf(target),w.EventTarget.prototype);
    assert.equal(target instanceof other.EventTarget,false);
    class Child extends w.EventTarget{}const child=new Child();assert.equal(child.constructor,Child);assert.equal(child instanceof Child,true);assert.equal(child instanceof w.EventTarget,true);assert.equal(target instanceof Child,false);
    assert.throws(()=>w.EventTarget.prototype.when.call(Object.create(w.EventTarget.prototype),'x'),TypeError);
  });
  scoped('keeps factory, clone, parse and subclass identity',()=>{
    const w=createEnvironment('<!doctype html><body><input><table><tbody><tr><td>x</td></tr></tbody></table>',{observable:true,domConformance:mode}).window,d=w.document;
    const rows=[[d,'HTMLDocument'],[d.body,'HTMLBodyElement'],[d.createTextNode('x'),'Text'],[new w.Text('y'),'Text'],[d.createComment('x'),'Comment'],[d.createDocumentFragment(),'DocumentFragment'],[new w.DocumentFragment(),'DocumentFragment'],[d.createAttribute('a'),'Attr'],[d.querySelector('input'),'HTMLInputElement'],[d.querySelector('table'),'HTMLTableElement']];
    for(const [node,name] of rows){assert.equal(node.constructor,w[name],name);assert.equal(Object.getPrototypeOf(node),w[name].prototype,name);assert.equal(node instanceof w.Node,true,name);assert.equal(node instanceof w.EventTarget,true,name);assert.equal(typeof node.when,'function');assert.equal(isNativeCssNode(node),true);assert.equal(readNativeCssOwner(node),node===d?d:node.ownerDocument);assert.equal(readNativeCssParent(node),node.parentNode);}
    const el=d.createElement('i');assert.equal(isRuntimeElement(el),true);assert.equal(el.cloneNode().constructor,w.HTMLElement);
    d.body.innerHTML='<b>fresh</b>';assert.equal(d.body.firstChild instanceof w.Node,true);assert.equal(typeof d.body.firstChild.when,'function');
    const template=d.createElement('template');template.innerHTML='<em>x</em>';assert.equal(template.content instanceof w.DocumentFragment,true);assert.equal(template.content.firstChild instanceof w.Element,true);
    class Mine extends w.HTMLElement{constructor(){super();this.ready=true;}}w.customElements.define('observable-element',Mine);
    for(const item of [new Mine(),d.createElement('observable-element')]){assert.equal(item instanceof Mine,true);assert.equal(item instanceof w.Node,true);assert.equal(item.ready,true);assert.equal(typeof item.when,'function');}
    class FancyDiv extends w.HTMLDivElement{constructor(){super();this.ready=true;}}w.customElements.define('observable-div',FancyDiv,{extends:'div'});
    const div=new FancyDiv();assert.equal(div instanceof FancyDiv,true);assert.equal(div.ready,true);assert.equal(div instanceof w.Node,true);assert.equal(typeof div.when,'function');assert.throws(()=>w.HTMLDivElement(),TypeError);
    const fake=Object.create(w.Element.prototype);assert.equal(isRuntimeElement(fake),false);assert.throws(()=>fake.when('x'),TypeError);
  });
  scoped('keeps creation origin across adoption and hostile constructor shadows',()=>{
    const a=createEnvironment(undefined,{observable:true,domConformance:mode}).window,b=createEnvironment(undefined,{observable:true,domConformance:mode}).window;
    const node=a.document.createElement('i'),prototype=Object.getPrototypeOf(node);b.document.adoptNode(node);
    assert.equal(Object.getPrototypeOf(node),prototype);assert.equal(node.constructor,a.HTMLElement);assert.equal(node instanceof a.Node,true);assert.equal(node instanceof b.Node,false);assert.equal(node.ownerDocument,b.document);
    const observations=[[],[]],error={origin:'a'};for(const [i,w] of [a,b].entries())w.addEventListener('error',e=>{observations[i].push(e.error);e.preventDefault();});
    Object.defineProperty(node,'ownerDocument',{get(){throw Error('guest owner')}});
    const result=node.when('x');assert.equal(result instanceof a.Observable,true);assert.equal(result instanceof b.Observable,false);result.subscribe(()=>{throw error});node.dispatchEvent(new a.Event('x'));assert.deepEqual(observations,[[error],[]]);
    let reads=0;Object.defineProperty(a.Element.prototype,'constructor',{get(){reads++;throw Error('guest constructor')},configurable:true});
    assert.equal(Object.getPrototypeOf(node.cloneNode()),a.HTMLElement.prototype);assert.equal(reads,0);
    const imported=b.document.importNode(node);assert.equal(imported instanceof b.Node,true);assert.equal(imported instanceof a.Node,false);
  });
  scoped('proves native signal interop and rejects poisoned providers',()=>{
    const w=createEnvironment(undefined,{observable:true,domConformance:mode}).window,C=w.AbortController,S=w.AbortSignal;
    assert.equal(validRuntimeAbortProvider(w),true);assert.equal(validRuntimeAbortProvider({...w}),false);
    const c=new C(),signal=c.signal,reason={exact:true},request=new globalThis.Request('http://wpt.test/',{signal});
    assert.equal(signal instanceof w.EventTarget,true);assert.equal(signal instanceof globalThis.AbortSignal,true);
    const got=signal.when('abort').first();c.abort(reason);assert.equal(request.signal.aborted,true);assert.equal(request.signal.reason,reason);
    assert.equal(Object.getPrototypeOf(signal),S.prototype);
    const abort=C.prototype.abort;C.prototype.abort=function(){};assert.equal(validRuntimeAbortProvider(w),false);C.prototype.abort=abort;
    const any=S.any;S.any=()=>Object.create(S.prototype);assert.equal(validRuntimeAbortProvider(w),false);S.any=any;
    const add=RawTarget.prototype.addEventListener;RawTarget.prototype.addEventListener=function(){};assert.equal(validRuntimeAbortProvider(w),false);RawTarget.prototype.addEventListener=add;
    assert.equal(validRuntimeAbortProvider(w),true);return got.then(e=>assert.equal(e.target,signal));
  });
  scoped('keeps real Rust CSS and rejects scoped prototype changes',()=>{
    const make=()=>createEnvironment('<!doctype html><style>.x{color:rgb(1, 2, 3)}</style><div class=x>hello</div>',{observable:true,domConformance:mode,cssBackend:'rust'}).window;
    const w=make(),proto=w.EventTarget.prototype;
    assert.equal(w.getComputedStyle(w.document.querySelector('.x')).color,'rgb(1, 2, 3)');
    assert.equal(nativeScopedEventTargetPrototype(proto),RawTarget.prototype);
    assert.equal(nativeScopedEventTargetPrototype(new Proxy(proto,{})),null);
    for(const mutate of [p=>Object.defineProperty(p,'unexpected',{get(){throw Error('guest read')},configurable:true}),p=>{p.__eventPath=function(){}},p=>{p.when=function(){}},p=>Object.setPrototypeOf(p,{})]) {
      const current=make();mutate(current.EventTarget.prototype);
      assert.equal(nativeScopedEventTargetPrototype(current.EventTarget.prototype),null);
      assert.throws(()=>current.getComputedStyle(current.document.querySelector('.x')),/unknown native prototype/);
    }
  });

  scoped('keeps MessagePort identity, private pairs and queued reactions',async()=>{
    const w=createEnvironment(undefined,{observable:true,domConformance:mode}).window,other=createEnvironment(undefined,{observable:true,domConformance:mode}).window;
    const channel=new w.MessageChannel(),pair=readRuntimeChannelPorts(channel);
    assert.equal(channel.constructor,w.MessageChannel);assert.equal(Object.getPrototypeOf(channel),w.MessageChannel.prototype);
    assert.equal(isRuntimeChannelConstructor(w.MessageChannel),true);assert.equal(isRuntimePortConstructor(w.MessagePort),true);
    assert.equal(isRuntimePortConstructor(new Proxy(w.MessagePort,{})),false);assert.equal(isRuntimeChannelConstructor(new Proxy(w.MessageChannel,{})),false);
    assert.deepEqual(pair,[channel.port1,channel.port2]);
    assert.equal(Object.getPrototypeOf(w.MessagePort),w.EventTarget);assert.equal(Object.getPrototypeOf(w.MessagePort.prototype),w.EventTarget.prototype);
    assert.equal(w.MessagePort.prototype.postMessage,runtimePortPostMessage);
    for(const port of pair){assert.equal(port.constructor,w.MessagePort);assert.equal(Object.getPrototypeOf(port),w.MessagePort.prototype);assert.equal(port instanceof w.EventTarget,true);assert.equal(port instanceof other.EventTarget,false);assert.equal(port.when,w.EventTarget.prototype.when);}
    class Child extends w.MessagePort{}const child=new Child();assert.equal(child instanceof Child,true);assert.equal(child instanceof w.MessagePort,true);assert.equal(child instanceof w.EventTarget,true);
    assert.throws(()=>w.MessagePort(),TypeError);assert.throws(()=>w.MessageChannel(),TypeError);
    const source=channel.port2.when('message'),pending=source.first(),payload={value:'actual-pair'};let sync=true,wasSync;
    const control=new w.AbortController();source.subscribe(()=>{wasSync=sync},{signal:control.signal});
    channel.port1.postMessage(payload);sync=false;
    const event=await pending;assert.equal(event.target,channel.port2);assert.equal(event.data,payload);assert.equal(wasSync,false);control.abort();
  });


  scoped('keeps XML profile filtering and native CSS template metadata together',()=>{
    const w=createEnvironment('<style>.scope{color:rgb(2, 3, 4)}</style><div class=scope>x</div>',{observable:true,domConformance:mode,cssBackend:'rust'}).window;
    assert.equal(w.Document.name,'Document');assert.equal(w.Document.length,0);
    const parsed=new w.DOMParser().parseFromString('<?xml version="1.0" encoding="ISO-8859-1" standalone="yes"?><root/>','application/xml');
    const documents=[w.document,new w.Document(),w.document.implementation.createDocument(null,'root'),parsed,parsed.cloneNode(true),w.document.cloneNode(false)];
    for(const document of documents) {
      assert.equal(document instanceof w.Document,true);
      for(const field of ['xmlEncoding','xmlStandalone','xmlVersion'])assert.equal(field in document,mode==='chrome-158');
    }
    for(const field of ['xmlEncoding','xmlStandalone','xmlVersion'])assert.equal(Object.hasOwn(w.Document.prototype,field),mode==='chrome-158');
    if(mode==='chrome-158') {
      assert.equal(parsed.xmlEncoding,'ISO-8859-1');assert.equal(parsed.xmlStandalone,true);assert.equal(parsed.cloneNode().xmlEncoding,null);
      w.document.xmlStandalone=true;assert.equal(w.document.contentType,'text/xml');w.document.xmlStandalone=false;assert.equal(w.document.contentType,'text/html');
    }
    assert.equal(w.getComputedStyle(w.document.querySelector('.scope')).color,'rgb(2, 3, 4)');
  });

}

// Private scope APIs reject fabricated tokens and constructor/prototype proxies.
test('scoped Node realm boundary requires the actual constructor brand',{skip:available?false:'native Promise host unavailable'},()=>{
  const w=createEnvironment().window,token=createEventTargetScope('chrome-158'),Constructor=createScopedEventTargetConstructor(token);
  assert.equal(isScopedEventTargetConstructor(Constructor),true);assert.equal(isScopedEventTargetConstructor(new Proxy(Constructor,{})),false);
  assert.throws(()=>createEventTargetScope('invented'),TypeError);
  assert.throws(()=>createScopedEventTargetConstructor({}),TypeError);
  assert.throws(()=>setEventTargetScopeWindow(token,{}),TypeError);
  assert.throws(()=>registerScopedEventTarget({},token),TypeError);
  assert.throws(()=>setEventTargetScopeWhen(token,()=>{}),TypeError);
  assert.equal(eventTargetObservableTypes(new Constructor()),null);
  for(const fake of [{},RawTarget,function Fake(){},new Proxy(Constructor,{})])assert.throws(()=>createWindowTextRealm(w.document,fake),TypeError);
});
test('opt-in templates ignore poisoned default constructor metadata',{skip:available?false:'native Promise host unavailable'},()=>{
  const plain=createEnvironment().window,prototype=plain.Node.prototype,constructor=Object.getOwnPropertyDescriptor(prototype,'constructor'),name=Object.getOwnPropertyDescriptor(plain.Element,'name');
  let reads=0;
  try {
    Object.defineProperty(prototype,'constructor',{get(){reads++;throw Error('guest constructor')},configurable:true});
    Object.defineProperty(plain.Element,'name',{get(){reads++;throw Error('guest name')},configurable:true});
    const w=createEnvironment(undefined,{observable:true}).window;
    assert.equal(w.Element.name,'Element');assert.equal(Object.getPrototypeOf(w.Element.prototype),w.Node.prototype);assert.equal(w.document.body.constructor,w.HTMLBodyElement);assert.equal(reads,0);
  } finally {Object.defineProperty(prototype,'constructor',constructor);Object.defineProperty(plain.Element,'name',name);}
});

test('missing WeakRef keeps runtime import usable and rejects explicit scope creation',()=>{
  const runtime=new URL('../src/runtime/index.mjs',import.meta.url).href;
  const result=spawnSync(process.execPath,['--input-type=module','-e',`
    globalThis.WeakRef=undefined;
    const loads=[],dlopen=process.dlopen;process.dlopen=function(module,filename,...args){if(String(filename).includes('promise-host'))loads.push(filename);return Reflect.apply(dlopen,this,[module,filename,...args])};
    const {createEnvironment,Document}=await import(${JSON.stringify(runtime)});
    const ordinary=new Document(),node=ordinary.createElement('p');node.textContent='ordinary';let reason;
    try{createEnvironment(undefined,{observable:true})}catch(error){reason=[error.name,error.message]}
    console.log(JSON.stringify([node.textContent,loads.length,reason]));
  `],{encoding:'utf8'});
  assert.equal(result.status,0,result.stderr);assert.deepEqual(JSON.parse(result.stdout),['ordinary',0,['NotSupportedError','Observable scopes require WeakRef']]);
});
test('scoped constructor failures use the captured intrinsic TypeError',{skip:available?false:'native Promise host unavailable'},()=>{
  const w=createEnvironment(undefined,{observable:true}).window,IntrinsicTypeError=TypeError,original=Object.getOwnPropertyDescriptor(globalThis,'TypeError');let reads=0,calls=0;
  const replacement=function(){calls++;throw Error('guest TypeError')};
  try {
    Object.defineProperty(globalThis,'TypeError',{get(){reads++;return replacement},configurable:true});
    for(const operation of [()=>w.EventTarget(),()=>w.MessagePort(),()=>w.MessageChannel(),()=>w.Node(),()=>w.Document(),()=>w.Text(),()=>new w.CDATASection(),()=>w.Observable(),()=>w.Subscriber(),()=>new w.Subscriber(),()=>w.EventTarget.prototype.when.call({},'x'),()=>w.EventTarget.prototype.when.call(Object.create(w.EventTarget.prototype),'x'),()=>createWindowTextRealm({},null),()=>createScopedEventTargetConstructor({})]) {
      let observed;try{operation()}catch(error){observed=error}
      assert.equal(Object.getPrototypeOf(observed),IntrinsicTypeError.prototype);
    }
    assert.equal(reads,0);assert.equal(calls,0);
  } finally {Object.defineProperty(globalThis,'TypeError',original);}
});
