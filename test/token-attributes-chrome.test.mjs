import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';
test('all token attribute controls match exact pinned Chrome surface',()=>{
 const source=readFileSync(new URL('../scripts/token-attributes-probe.js',import.meta.url),'utf8');
 const control=JSON.parse(readFileSync(new URL('./fixtures/token-attributes-chrome158-v1.json',import.meta.url),'utf8'));
 assert.equal(control.browser,'158.0.8127.88');assert.equal(createHash('sha256').update(source).digest('hex'),control.probeSha256);
 const {document,window}=createEnvironment();
 const actual=new Function('document','DOMTokenList','Element','MutationObserver',`return ${source}`)(document,window.DOMTokenList,window.Element,window.MutationObserver);
 assert.deepEqual(JSON.parse(JSON.stringify(actual)),control.result);
});
