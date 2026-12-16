import test from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';
import {installBlankFrameHost} from '../harness/dom-wpt/npm-blank-frame-host.mjs';

test('blank frame keeps its realm and retained document through removal',async()=>{
  const env=createEnvironment(undefined,{observable:true});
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
  for(const observable of [false,true]){
    const a=createEnvironment(undefined,{observable}),b=createEnvironment(undefined,{observable});
    try{
      assert.notEqual(a.window.Comment,b.window.Comment);
      assert.equal(new a.window.Comment('a').ownerDocument,a.document);
      assert.equal(new b.window.Comment('b').ownerDocument,b.document);
      assert.equal(new a.window.Comment().data,'');
      assert.equal(new b.window.Comment(null).data,'null');
    }finally{a.reset();b.reset();}
  }
});
