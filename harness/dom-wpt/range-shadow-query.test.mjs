import { test } from 'node:test';
import assert from 'node:assert/strict';
import { SOURCE, VARIANTS, isShadowQuery, allowedShadowRequest } from './range-shadow-query.mjs';
import { createEnvironment } from '../../src/runtime/index.mjs';
import { dispatch } from './dispatch.mjs';
import { plan, readCohorts } from './battery-plan.mjs';
import { fileURLToPath } from 'node:url';

test('only the two exact query variants reach the hosts', async () => {
  const urls=[...VARIANTS,`/${SOURCE}?mode=other`,`/${SOURCE}?mode=open&x=1`,`/${SOURCE}`];
  const rows=plan([{path:SOURCE,type:'testharness',variants:urls.map(url=>({url,metadata:[]}))}],await readCohorts(fileURLToPath(new URL('./cohorts',import.meta.url))));
  for (const [index,row] of rows.entries()) {
    assert.equal(isShadowQuery(SOURCE,row.url),index<2);
    assert.equal(row.support.npm,index<2?'reviewed':'unsupported');
    assert.equal(row.support.chrome,index<2?'reviewed':'unsupported');
    assert.equal(row.support.browserEnv,'unsupported');
    assert.equal(Boolean(dispatch(row,'npm',{})),index<2);
    assert.equal(Boolean(dispatch(row,'chrome',{chrome:'chrome',playwright:'playwright'})),index<2);
  }
});
test('document, window and served URL retain the exact query', () => {
  for(const variant of VARIANTS) {
    const env=createEnvironment('<html><body></body></html>',{url:'http://localhost'+variant});
    assert.equal(env.document.location.pathname+env.document.location.search,variant);
    assert.equal(env.window.location.pathname+env.window.location.search,variant);
    const url=new URL(variant,'http://wpt.invalid');
    assert.equal(allowedShadowRequest(SOURCE,variant,url.pathname,url.search),true);
    assert.equal(allowedShadowRequest(SOURCE,variant,url.pathname,'?mode=other'),false);
    assert.equal(allowedShadowRequest(SOURCE,variant,'/other',url.search),false);
  }
});
