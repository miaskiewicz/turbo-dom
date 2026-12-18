import { test } from 'node:test';
import assert from 'node:assert/strict';
import { compareNativeCases, validateOracle } from './compare-native-core-chrome.mjs';

const native={schema:1,suite:'native-tree-dom-html',cases:[{id:'one',status:'fail',expected:{x:1},actual:{x:2}}],unsupported:[]};
const chrome={schema:1,suite:'native-tree-dom-html',cases:[{id:'one',status:'ok',expected:{x:1},actual:{x:1}}],unavailable:[]};
test('compares actual values rather than trusting pass status',()=>{
 const result=compareNativeCases(native,chrome);assert.equal(result.cases[0].classification,'mismatch');assert.equal(result.mismatches,1);assert.equal(result.expectationDisagreements,0);
 const agrees=compareNativeCases({...native,cases:[{...native.cases[0],actual:{x:1}}]},chrome);assert.equal(agrees.cases[0].classification,'match');
});
test('does not silently hide incomplete or duplicate cases',()=>{
 assert.throws(()=>compareNativeCases(native,{...chrome,unavailable:['one']}));
 assert.throws(()=>compareNativeCases(native,{...chrome,cases:[...chrome.cases,...chrome.cases]}));
 assert.throws(()=>compareNativeCases(native,{...chrome,cases:[]}));
 assert.equal(compareNativeCases({...native,cases:[{id:'one',status:'panic',expected:{x:1}}]},chrome).cases[0].classification,'native-panic');
});
test('validates version and all source identities',()=>{
 const values={chromeVersion:'v',executableSha256:'c',sourceSha256:'s',collectorSha256:'p',nativeProbeSha256:'n'};
 const oracle={schema:1,suite:'native-tree-dom-html',chromeVersion:'v',chromeExecutableSha256:'c',sourceSha256:'s',collectorSha256:'p',nativeProbeSha256:'n'};
 assert.doesNotThrow(()=>validateOracle(oracle,values));assert.throws(()=>validateOracle({...oracle,nativeProbeSha256:'wrong'},values));assert.throws(()=>validateOracle({...oracle,collectorSha256:'old-latin1-collector'},values));
});
