import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';

test('selector and class lookup stay correct after cache eviction and mutation',()=>{
  const env=createEnvironment('<html><body><div class="target"></div></body></html>');
  try {
    const {document}=env;const target=document.querySelector('.target');
    for(let i=0;i<2050;i++){
      const selector=`.missing-${i}`;
      assert.equal(document.querySelector(selector),null);
      assert.equal(document.querySelectorAll(selector).length,0);
      assert.equal(document.getElementsByClassName(`missing-${i}`).length,0);
    }
    target.className='target missing-0';
    assert.equal(document.querySelector('.missing-0'),target);
    assert.equal(document.querySelectorAll('.missing-0').length,1);
    assert.equal(document.getElementsByClassName('missing-0').length,1);
  } finally {env.reset();}
});
