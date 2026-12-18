import test from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment,getObservableSupport} from '../src/runtime/index.mjs';
import {installBlankFrameHost} from '../harness/dom-wpt/npm-blank-frame-host.mjs';
import {createFrameDocumentEnvironment} from '../harness/dom-wpt/npm-frame-document.mjs';

const observable=getObservableSupport().available;
function scopedEnvironment(source){
  if(!observable){
    assert.throws(()=>createEnvironment(source,{observable:true}),{name:'NotSupportedError'});
    return null;
  }
  return createEnvironment(source,{observable:true});
}

test('blank frame keeps its realm and retained document through removal',async()=>{
  const env=scopedEnvironment();
  if(!env)return;
  const host=installBlankFrameHost(env,env.window);
  try{
    const frame=env.document.createElement('iframe');
    const loaded=new Promise(resolve=>frame.onload=resolve);
    env.document.body.appendChild(frame);
    const child=frame.contentWindow,doc=frame.contentDocument;
    assert.notEqual(child.Node,env.window.Node);
    assert.notEqual(child.Object,Object);
    assert.equal(child.eval('Object'),child.Object);
    assert.equal(doc.defaultView,child);
    assert.equal(env.window.frames,env.window);
    assert.equal(env.window.frames[0],child);
    assert.equal(new child.Text('text').ownerDocument,doc);
    assert.equal(new child.Comment('comment').ownerDocument,doc);
    await loaded;
    const node=doc.createElement('p');node.textContent='keep';doc.body.appendChild(node);
    const implementation=doc.implementation;
    frame.remove();
    await new Promise(resolve=>setImmediate(resolve));
    assert.equal(frame.contentDocument,null);
    assert.equal(doc.body.firstChild,node);
    assert.equal(node.textContent,'keep');
    assert.ok(implementation.createHTMLDocument());
    env.document.body.appendChild(frame);
    assert.notEqual(frame.contentWindow,child);
    assert.equal(node.ownerDocument,doc);
  }finally{host.dispose();env.reset();}
});

test('Comment constructor binds each document in scoped and plain windows',()=>{
  for(const scoped of [false,true]){
    if(scoped&&!observable){
      assert.throws(()=>createEnvironment(undefined,{observable:true}),{name:'NotSupportedError'});
      continue;
    }
    const a=createEnvironment(undefined,{observable:scoped}),b=createEnvironment(undefined,{observable:scoped});
    try{
      assert.notEqual(a.window.Comment,b.window.Comment);
      assert.equal(new a.window.Comment('a').ownerDocument,a.document);
      assert.equal(new b.window.Comment('b').ownerDocument,b.document);
      assert.equal(new a.window.Comment().data,'');
      assert.equal(new b.window.Comment(null).data,'null');
    }finally{a.reset();b.reset();}
  }
});

test('selector validation uses the operation realm and preserves guest exceptions',()=>{
  const env=scopedEnvironment();
  if(!env)return;
  const host=installBlankFrameHost(env,env.window);
  try{
    const frame=env.document.createElement('iframe');env.document.body.appendChild(frame);
    const child=frame.contentWindow,ChildTypeError=child.TypeError;
    const childElement=child.document.createElement('p');
    const rootElement=env.document.createElement('p');
    const childMethod=child.Element.prototype.matches;
    const rootMethod=env.window.Element.prototype.matches;
    assert.throws(()=>child.document.querySelector(),error=>error instanceof ChildTypeError&&!(error instanceof TypeError));
    assert.throws(()=>childMethod.call(rootElement),error=>error instanceof ChildTypeError);
    assert.throws(()=>rootMethod.call(childElement),error=>error instanceof TypeError&&!(error instanceof ChildTypeError));
    const guestError=new TypeError('guest');
    assert.throws(()=>child.document.querySelector({toString(){throw guestError;}}),error=>error===guestError);
    assert.throws(()=>child.document.querySelector({toString(){return rootMethod.call(childElement);}}),error=>error instanceof TypeError&&!(error instanceof ChildTypeError));
    child.TypeError=function PageReplacement(){};
    assert.throws(()=>child.document.querySelector(),error=>error instanceof ChildTypeError);
  }finally{host.dispose();env.reset();}
});

test('target selector tracks the real document fragment and first connected target',()=>{
  const env=createEnvironment('<!doctype html><body><p id="one"></p><p id="two"></p>',{url:'http://wpt.invalid/page#one'});
  try{
    const one=env.document.getElementById('one'),two=env.document.getElementById('two');
    assert.equal(env.document.querySelector(':target'),one);
    assert.equal(one.cloneNode().matches(':target'),false);
    env.window.location.hash='#two';
    assert.equal(env.document.querySelector(':target'),two);
    assert.deepEqual([...env.document.querySelectorAll(':target')],[two]);
    assert.equal(one.matches(':target'),false);
  }finally{env.reset();}
});

test('frame host settles child loads before the parent load',async()=>{
  const env=scopedEnvironment();
  if(!env)return;
  const host=installBlankFrameHost(env,env.window);
  try{
    const order=[],frame=env.document.createElement('iframe');
    frame.onload=()=>order.push('child');
    env.window.addEventListener('load',()=>order.push('parent'));
    env.document.body.appendChild(frame);
    await host.waitForLoads();
    env.window.dispatchEvent(new env.window.Event('load'));
    assert.deepEqual(order,['child','parent']);
    assert.equal(host.loadOrder.parentAfterChildren,true);
    assert.equal(host.loadOrder.parentLoads,1);
    assert.equal(host.loadOrder.scheduled,host.loadOrder.childLoads+host.loadOrder.discarded);
  }finally{host.dispose();env.reset();}
});


test('explicit plain frame hosting keeps real child and nested documents without Observable',async()=>{
  const env=createEnvironment('<body>',{observable:false});
  const host=installBlankFrameHost(env,env.window,{observable:false});
  try{
    const frame=env.document.createElement('iframe');env.document.body.appendChild(frame);
    const child=frame.contentWindow,doc=frame.contentDocument;
    assert.equal(child.Observable,undefined);
    assert.equal(doc.defaultView,child);
    assert.notEqual(child.Object,Object);
    assert.equal(child.frameElement,frame);
    const nested=doc.createElement('iframe');doc.body.appendChild(nested);
    assert.equal(nested.contentWindow.Observable,undefined);
    assert.equal(nested.contentDocument.defaultView,nested.contentWindow);
    await host.waitForLoads();
  }finally{host.dispose();env.reset();}
});

test('explicit plain resource frame documents preserve MIME and opt out of Observable',()=>{
  for(const [source,mimeType] of [
    ['<!doctype html><body>html</body>','text/html'],
    ['<html xmlns="http://www.w3.org/1999/xhtml"><body>xhtml</body></html>','application/xhtml+xml'],
    ['<svg xmlns="http://www.w3.org/2000/svg"/>','image/svg+xml'],
  ]){
    const env=createFrameDocumentEnvironment(source,mimeType,{observable:false});
    try{
      assert.equal(env.window.Observable,undefined);
      assert.equal(env.document.defaultView,env.window);
      assert.equal(env.document.contentType,mimeType);
    }finally{env.reset();}
  }
});

test('default frame hosting still requires the real Observable capability',()=>{
  const env=createEnvironment('<body>');
  const host=installBlankFrameHost(env,env.window);
  try{
    const frame=env.document.createElement('iframe');env.document.body.appendChild(frame);
    if(observable)assert.equal(typeof frame.contentWindow.Observable,'function');
    else assert.throws(()=>frame.contentDocument,{name:'NotSupportedError'});
  }finally{host.dispose();env.reset();}
});


test('explicit plain resource hosting passes its option through the real frame bridge',async()=>{
  const env=createEnvironment('<body>',{observable:false});
  const response={source:'<svg xmlns="http://www.w3.org/2000/svg"/>',mimeType:'image/svg+xml',url:'http://example.test/image.svg'};
  const host=installBlankFrameHost(env,env.window,{observable:false},()=>response);
  try{
    const frame=env.document.createElement('iframe');frame.src=response.url;
    env.document.body.appendChild(frame);
    assert.equal(frame.contentDocument.contentType,'image/svg+xml');
    assert.equal(frame.contentWindow.Observable,undefined);
    await host.waitForLoads();
  }finally{host.dispose();env.reset();}
});
