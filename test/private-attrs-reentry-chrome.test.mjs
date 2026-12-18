import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
import {createEnvironment} from '../src/runtime/index.mjs';
const probe=readFileSync(new URL('../scripts/private-attrs-reentry-probe.js',import.meta.url),'utf8');
const control=JSON.parse(readFileSync(new URL('./fixtures/private-attrs-reentry-chrome158.json',import.meta.url),'utf8'));
test('Attr adoption and input type hooks match pinned Chrome without guest calls', () => {
  const {document,window}=createEnvironment();
  const result=runInNewContext(probe,{document,Attr:window.Attr,MutationObserver:window.MutationObserver});
  assert.deepEqual(JSON.parse(JSON.stringify(result)),control.result);
});
