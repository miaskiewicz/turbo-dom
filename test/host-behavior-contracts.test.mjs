import test from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment,getObservableSupport} from '../src/runtime/index.mjs';
import {setHyperlinkActivationHost} from '../src/runtime/dom.mjs';
import {eventWindowOwnsDocument} from '../src/runtime/events.mjs';
import {installBlankFrameHost} from '../harness/dom-wpt/npm-blank-frame-host.mjs';

test('navigation host receives uncanceled hyperlink activation and can detach',()=>{
  const env=createEnvironment('<a href="/next">next</a>');
  try {
    const link=env.document.querySelector('a'),calls=[];
    assert.throws(()=>setHyperlinkActivationHost({},()=>{}),TypeError);
    assert.throws(()=>setHyperlinkActivationHost(env.document,{}),TypeError);
    setHyperlinkActivationHost(env.document,node=>calls.push(node));
    link.click();
    assert.deepEqual(calls,[link]);
    link.addEventListener('click',event=>event.preventDefault());
    link.click();
    assert.deepEqual(calls,[link]);
    setHyperlinkActivationHost(env.document,null);
    assert.equal(eventWindowOwnsDocument(env.window,env.document),true);
    assert.equal(eventWindowOwnsDocument({},env.document),false);
  } finally {env.reset();}
});

test('target selector resolves named anchors after exact IDs',()=>{
  const env=createEnvironment('<a name="part"></a><div id="part"></div>');
  try {
    env.window.location.hash='part';
    const anchor=env.document.querySelector('a'),div=env.document.querySelector('div');
    assert.equal(div.matches(':target'),true);
    assert.equal(anchor.matches(':target'),false);
    div.remove();
    assert.equal(anchor.matches(':target'),true);
    env.window.location.hash='missing';
    assert.equal(anchor.matches(':target'),false);
    env.window.location.hash='%ZZ';
    anchor.name='%ZZ';
    assert.equal(anchor.matches(':target'),true);
  } finally {env.reset();}
});

test('named child browsing context wins over same-named element',()=>{
  const env=createEnvironment('<div id="child"></div><iframe name="child"></iframe>');
  let host;
  try {
    const frame=env.document.querySelector('iframe');
    assert.equal(frame.contentWindow,null);
    assert.equal(env.window.child,env.document.querySelector('div'));
    const support=getObservableSupport();
    if(!support.available){
      assert.throws(()=>createEnvironment(undefined,{observable:true}),{
        name:'NotSupportedError',message:`Observable host unavailable: ${support.reason}`,
      });
      frame.name='other';
      assert.equal(env.window.child,env.document.querySelector('div'));
      assert.equal(env.window.other,undefined);
      return;
    }
    host=installBlankFrameHost(env,env.window);
    assert.equal(env.window.child,frame.contentWindow);
    frame.name='other';
    assert.equal(env.window.child,env.document.querySelector('div'));
    assert.equal(env.window.other,frame.contentWindow);
  } finally {host?.dispose();env.reset();}
});

test('ordinary EventTarget wheel listener can cancel',()=>{
 const env=createEnvironment();
 try {
  const target=new env.window.EventTarget();
  target.addEventListener('wheel',event=>event.preventDefault());
  const event=new env.window.Event('wheel',{cancelable:true});
  assert.equal(target.dispatchEvent(event),false);
  assert.equal(event.defaultPrevented,true);
 } finally {env.reset();}
});

test('plain window fragment constructor binds its owner document',()=>{
 const env=createEnvironment(undefined,{observable:false});
 try {
  const fragment=new env.window.DocumentFragment();
  assert.equal(fragment.ownerDocument,env.document);
  assert.equal(fragment.nodeType,11);
  assert.equal(Object.prototype.toString.call(new env.window.AbortController()),'[object AbortController]');
  assert.equal(Object.prototype.toString.call(new env.window.AbortController().signal),'[object AbortSignal]');
  for(const name of ['NONE','CAPTURING_PHASE','AT_TARGET','BUBBLING_PHASE'])assert.equal(new env.window.Event('test')[name],env.window.Event[name]);
 } finally {env.reset();}
});
