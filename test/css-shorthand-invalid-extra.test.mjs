import {test} from 'node:test';
import assert from 'node:assert/strict';
import {expand,shorthandValue,declarations,longhandValue} from '../src/runtime/css-shorthand.mjs';

test('unknown shorthands and malformed declarations do not produce CSS values',()=>{
  assert.equal(expand('not-a-css-shorthand','1px'),null);
  assert.equal(shorthandValue('not-a-css-shorthand',[]),'');
  assert.deepEqual(declarations('color: red !nope'),[]);
});

test('negative border radius components are rejected in either position',()=>{
  assert.deepEqual(longhandValue('border-top-left-radius','-1px 5px'),{valid:false});
  assert.deepEqual(longhandValue('border-top-left-radius','5px -1px'),{valid:false});
});
