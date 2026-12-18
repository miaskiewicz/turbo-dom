import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import vm from 'node:vm';
// Import in this test process while its engine rejects v; no runtime test hook.
const OriginalRegExp=globalThis.RegExp;
function LegacyRegExp(pattern,flags) {if(flags==='v')throw new SyntaxError('No Unicode sets');return new OriginalRegExp(pattern,flags);}
LegacyRegExp.prototype=OriginalRegExp.prototype;
globalThis.RegExp=LegacyRegExp;
const {createEnvironment}=await import('../src/runtime/index.mjs');
globalThis.RegExp=OriginalRegExp;

test('captured old-engine grammar enforces basic patterns and rejects gaps',()=>{
 const env=createEnvironment('<!doctype html><body></body>');
 try {
  const input=env.document.createElement('input');input.value='123';input.pattern='[a-z]+';
  assert.equal(input.validity.patternMismatch,true);
  for(const pattern of ['[a&&b]','[[a]--[b]]','[a--b]','\\p{RGI_Emoji}','\\P{ASCII}','[\\q{ab}]']){input.pattern=pattern;assert.throws(()=>input.checkValidity(),{name:'NotSupportedError'});}
  input.pattern='[';assert.equal(input.validity.patternMismatch,false);
  input.type='email';input.value='bad';assert.notEqual(input.validationMessage,'');
  const source=readFileSync(new URL('./fixtures/constraint-validity/review-probe.js',import.meta.url),'utf8');
  const oracle=JSON.parse(readFileSync(new URL('./fixtures/constraint-validity/review-chrome158.json',import.meta.url),'utf8'));
  assert.deepEqual(JSON.parse(JSON.stringify(vm.runInNewContext(source,{document:env.document}))),oracle.result);
 } finally {env.reset()}
});
