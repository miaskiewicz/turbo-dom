import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createEnvironment} from '../src/runtime/index.mjs';

const oracle=JSON.parse(readFileSync(new URL('../harness/dom-wpt/oracles/attribute-qualified-lookup-chrome-158.json',import.meta.url)));
for(const mode of ['chrome-158','spec'])test(`qualified attribute operations follow ${mode}`,()=>{
  const env=createEnvironment('<!doctype html>',{domConformance:mode});
  try {
    for(const row of oracle.matrix) {
      const {prefix,plainFirst,method}=row,element=env.document.createElement('div'),name=prefix+'x';
      const foreign=()=>element.setAttributeNS('urn:a',name,'namespaced');
      const plain=()=>{const attr=env.document.createAttribute(name);attr.value='plain';element.setAttributeNode(attr);};
      if(plainFirst){plain();foreign();}else{foreign();plain();}
      let result=null;
      if(method==='read')result=element.getAttribute(name);
      if(method==='node')result=element.getAttributeNode(name).namespaceURI;
      if(method==='set')element.setAttribute(name,'changed');
      if(method==='remove')element.removeAttribute(name);
      const actual={result,attributes:Array.from(element.attributes,attr=>[attr.namespaceURI,attr.value])};
      let expected={result:row.result,attributes:row.attributes};
      if(mode==='spec') {
        const attributes=plainFirst?[[null,'plain'],['urn:a','namespaced']]:[['urn:a','namespaced'],[null,'plain']];
        let value=null;
        if(method==='read')value=attributes[0][1];
        if(method==='node')value=attributes[0][0];
        if(method==='set')attributes[0][1]='changed';
        if(method==='remove')attributes.shift();
        expected={result:value,attributes};
      }
      assert.deepEqual(actual,expected,JSON.stringify({prefix,plainFirst,method}));
    }
  } finally {env.reset();}
});
