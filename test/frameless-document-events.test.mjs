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
