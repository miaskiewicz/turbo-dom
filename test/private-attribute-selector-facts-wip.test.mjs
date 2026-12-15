import {test} from 'node:test';
import assert from 'node:assert/strict';
import {compileCssSelectorProgram,matchesCssFacts} from '../src/runtime/selectors.mjs';
import {createCssFactsNavigator} from '../src/runtime/css-facts-navigator.mjs';
import {Document} from '../src/runtime/dom.mjs';
import {createEnvironment} from '../src/runtime/index.mjs';
import {Buffer} from '../src/runtime/buffer.mjs';
import {getParser} from '../src/runtime/parser.mjs';

test('foreign selector facts respect attribute namespaces without live DOM rows', () => {
  const source={documentId:7,documentElementId:0,focusTarget:null,nodes:[
    {id:7,nodeType:9,parentId:null,ownerDocumentId:7,childIds:[0]},
    {id:0,nodeType:1,parentId:7,ownerDocumentId:7,childIds:[],localName:'svg',namespaceURI:'http://www.w3.org/2000/svg',assignedSlotId:null,state:{customElementState:'uncustomized'},attributes:[
      {name:'viewBox',value:'0 0 1 1',prefix:'',namespaceURI:null},
      {name:'href',value:'#safe',prefix:'xlink',namespaceURI:'http://www.w3.org/1999/xlink'},
      {name:'custom',value:'yes',prefix:'',namespaceURI:'urn:x'},
    ]},
  ]};
  const nav=createCssFactsNavigator(source,{maxNodes:128,maxEdges:1024,maxAttributeUnits:16384,maxTextUnits:16384});
  for(const [selector,expected] of [['[viewBox]',true],['[href]',false],['[custom]',false],['[*|href="#safe"]',true],['[*|custom="yes"]',true],['[*|missing]',false]]) {
    assert.equal(matchesCssFacts(0,compileCssSelectorProgram(selector,{shadow:true,allowScopeReference:true}),{},nav),expected,selector);
  }
});

test('malformed private parser attributes cannot enable HTML PI integration', () => {
  const raw=new Buffer(getParser().parseBuffer('<math><annotation-xml encoding="text/html"></annotation-xml></math>')).soa;
  const index=Array.from(raw.tagId).findIndex(id=>raw.tagNames[id]==='annotation-xml');
  raw.attrNameId[raw.attrStart[index]]=999999;
  const document=new Document();document.__load(raw);
  const element=document.querySelector('annotation-xml');element.innerHTML='<?p?>';
  assert.equal(element.firstChild.nodeType,8);
});

test('materialized annotation attributes without encoding retain MathML context', () => {
  const {document}=createEnvironment('<!doctype html><math><annotation-xml></annotation-xml></math>'), element=document.querySelector('annotation-xml');
  element.setAttribute('data-x','unrelated');
  element.innerHTML='<?p?><g/>';
  assert.equal(element.firstChild.nodeType,7);
  assert.equal(element.lastChild.namespaceURI,'http://www.w3.org/1998/Math/MathML');
});
