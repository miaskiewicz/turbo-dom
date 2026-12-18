import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { NPM_TAGNAME, hasReviewedTagNameHost } from './npm-tagname.mjs';

test('tagName XML branch requires DOMParser in the VM global', () => {
  assert.equal(hasReviewedTagNameHost(NPM_TAGNAME, {window:{}, globalKeys:[]}), false);
  assert.equal(hasReviewedTagNameHost(NPM_TAGNAME, {window:{DOMParser() {}}, globalKeys:[]}), false);
  assert.equal(hasReviewedTagNameHost(NPM_TAGNAME, {window:{DOMParser() {}}, globalKeys:['DOMParser']}), true);
});


test('tagName source and host evidence are required',async()=>{const {NPM_TAGNAME,TAGNAME_MODEL,validTagnameResources}=await import('./npm-tagname.mjs');const {validWindowHost,expectsWindowHost}=await import('./npm-window-events.mjs');for(const engine of ['npm','browserEnv']){assert.equal(expectsWindowHost(engine,NPM_TAGNAME),true);assert.equal(validWindowHost(engine,{file:NPM_TAGNAME}),false);assert.equal(validWindowHost(engine,{file:NPM_TAGNAME,windowHost:{model:TAGNAME_MODEL}}),true);assert.equal(validWindowHost(engine,{file:NPM_TAGNAME,windowHost:{model:'other'}}),false);}assert.equal(validTagnameResources(NPM_TAGNAME,{[NPM_TAGNAME]:'wrong'}),false);});
