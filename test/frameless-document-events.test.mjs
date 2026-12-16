import test from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';

test('body window handlers follow the current document browsing context',()=>{
  const env=createEnvironment('<!doctype html><body>');
  try{
    const doc=env.document.implementation.createHTMLDocument();
    const callback=()=>{};
    doc.body.onload=callback;
    doc.body.onafterprint='source';
    assert.equal(doc.body.onload,null);
    assert.equal(doc.body.onafterprint,null);
    env.document.body.onload=callback;
    assert.equal(env.window.onload,callback);
    assert.equal(env.document.body.onload,callback);
    env.document.body.onload='source';
    assert.equal(env.window.onload,null);
    assert.equal('onmessage' in env.document.createElement('div'),false);
    const seen=[];
    env.document.body.onafterprint=function(event){seen.push([this,event.type]);};
    env.window.dispatchEvent(new env.window.Event('afterprint'));
    assert.deepEqual(seen,[[env.window,'afterprint']]);
    env.document.body.onafterprint=null;
    env.window.dispatchEvent(new env.window.Event('afterprint'));
    assert.equal(seen.length,1);
    const order=[];
    env.document.body.onafterprint=()=>order.push('old');
    env.window.addEventListener('afterprint',()=>order.push('listener'));
    const replacement=()=>order.push('replacement');
    env.document.body.onafterprint=replacement;
    env.window.removeEventListener('afterprint',replacement);
    env.window.dispatchEvent(new env.window.Event('afterprint'));
    assert.deepEqual(order,['replacement','listener']);
    env.document.body.onafterprint=()=>false;
    assert.equal(env.window.dispatchEvent(new env.window.Event('afterprint',{cancelable:true})),false);
    const getter=Object.getOwnPropertyDescriptor(env.window.HTMLBodyElement.prototype,'onmessage').get;
    assert.throws(()=>getter.call(env.document.createElement('div')),TypeError);
  }finally{env.reset?.();}
});

test('npm iframe exposes null content without a browsing context',()=>{
  const env=createEnvironment('<!doctype html><body>');
  try{
    const doc=env.document.implementation.createHTMLDocument();
    const frame=doc.createElement('iframe');
    doc.body.append(frame);
    assert.equal(frame.contentWindow,null);
    assert.equal(frame.contentDocument,null);
    frame.src='https://example.test/';
    assert.equal(frame.contentWindow,null);
    assert.equal(frame.contentDocument,null);
    const getter=Object.getOwnPropertyDescriptor(env.window.HTMLIFrameElement.prototype,'contentWindow').get;
    assert.throws(()=>getter.call(doc.createElement('div')),TypeError);
  }finally{env.reset?.();}
});
