import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createEnvironment} from '../src/runtime/index.mjs';

test('Attr identity, namespace, records and adoption match Chrome', () => {
  const expected = JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-private-attributes-wip/private-attrs-chrome.json', import.meta.url))).result;
  const {document,window}=createEnvironment(),el=document.createElement('div'); el.setAttribute('a','1');
  const first=el.getAttributeNode('a'),second=document.createAttribute('a'); second.value='2';
  const mo=new window.MutationObserver(()=>{}); mo.observe(el,{attributes:true,attributeOldValue:true});
  const removed=el.setAttributeNode(second),oldOwner=removed.ownerElement===null; removed.value='detached';
  const displaced=el.setAttributeNode(removed),secondDetached=displaced.ownerElement===null;
  el.setAttributeNS('urn:x','p:item','v1'); const ns=el.getAttributeNodeNS('urn:x','item'); el.setAttributeNS('urn:x','q:item','v2');
  const records=mo.takeRecords().map(r=>[r.attributeName,r.attributeNamespace,r.oldValue]);
  const other=document.implementation.createHTMLDocument('');other.adoptNode(el);
  const actual={sameRemoved:removed===first,oldOwner,secondDetached,reinserted:el.getAttributeNode('a')===first,oldValue:second.value,current:first.value,nsIdentity:el.getAttributeNodeNS('urn:x','item')===ns,nsPrefix:ns.prefix,nsName:ns.name,nsValue:ns.value,owner:ns.ownerDocument===other,attrs:el.getAttributeNames(),records};
  assert.deepEqual(actual,expected);
});
