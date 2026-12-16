import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';

for(const mode of ['chrome-158','spec'])for(const kind of ['element','fragment','doctype']) {
  test(`Document replace-all validity follows ${mode} for ${kind}`,()=>{
    const env=createEnvironment('<!doctype html><title>old</title>',{domConformance:mode});
    try {
      const {document}=env,old=document.documentElement;
      let replacement;
      if(kind==='doctype')replacement=document.implementation.createDocumentType('html','','');
      else {
        replacement=document.createElement('replacement');
        if(kind==='fragment'){const fragment=document.createDocumentFragment();fragment.appendChild(replacement);replacement=fragment;}
      }
      if(mode==='chrome-158') {
        assert.throws(()=>document.replaceChildren(replacement),{name:'HierarchyRequestError'});
        assert.equal(document.documentElement,old);
        assert.equal(document.doctype.name,'html');
      } else {
        document.replaceChildren(replacement);
        assert.equal(document.childNodes.length,1);
        assert.equal(document.firstChild.nodeType,kind==='doctype'?10:1);
        assert.equal(old.parentNode,null);
      }
    } finally {env.reset();}
  });
}
