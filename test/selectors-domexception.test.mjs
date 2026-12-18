import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';

test('invalid DOM selectors throw DOMException without wrapping conversion errors',()=>{
  const env=createEnvironment('<!doctype html><body></body>');
  try {
    for(const method of ['matches','closest']) {
      const fn=env.window.Element.prototype[method];
      let traps=0; const fake=new Proxy({}, {get(){traps++; throw Error('trap')}});
      assert.throws(()=>fn.call(fake,'body'),TypeError);
      assert.equal(traps,0);
    }
    for(const [target,method] of [[env.document,'querySelector'],[env.document,'querySelectorAll'],[env.document.body,'matches'],[env.document.body,'closest']]) {
      for(const selector of ['/*','cp|x','#-123']) assert.throws(()=>target[method](selector),e=>e instanceof DOMException && e.name==='SyntaxError' && e.code===12);
      assert.throws(()=>target[method](),TypeError);
      assert.throws(()=>target[method](Symbol('selector')),TypeError);
      let calls=0; const coercible={toString(){calls++;return 'body'}};
      target[method](coercible); target[method](coercible); assert.equal(calls,2);
      const marker=new SyntaxError('user');
      assert.throws(()=>target[method]({toString(){throw marker}}),e=>e===marker);
    }
  } finally {env.reset();}
});

test('selector parser preserves errors thrown by page-patched intrinsics',()=>{
  const env=createEnvironment('<!doctype html><body></body>');
  const marker=new SyntaxError('page error'), original=String.prototype.replace;
  try {
    String.prototype.replace=function(){throw marker;};
    assert.throws(()=>env.document.querySelectorAll('article:unknown-selector-test'),error=>error===marker);
  } finally {String.prototype.replace=original;env.reset();}
});
