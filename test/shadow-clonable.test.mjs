import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const control=JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-range-clonable-shadow/chrome-158-options-v1.json',import.meta.url))).result;
import {createEnvironment} from '../src/runtime/index.mjs';
import {privateBaseShadowRoot} from '../src/runtime/dom.mjs';

for (const mode of ['chrome-158','spec']) {
  test(`${mode}: clonable shadows survive shallow/deep clone and import`,()=>{
    const env=createEnvironment('<body>',{domConformance:mode}),other=createEnvironment('<body>',{domConformance:mode});
    const doc=env.document;
    for (const shadowMode of ['open','closed']) {
      const host=doc.createElement('div');host.innerHTML='<i>light</i>';
      const root=host.attachShadow({mode:shadowMode,delegatesFocus:true,clonable:true});root.innerHTML='<div>shadow</div>';
      const nested=root.firstChild.attachShadow({mode:'open',clonable:true});nested.innerHTML='<u>nested</u>';
      assert.equal(root.clonable,true);
      for(const copy of [host.cloneNode(false),host.cloneNode(true),other.document.importNode(host,true)]) {
        const cloned=privateBaseShadowRoot(copy);
        assert.notEqual(cloned,root);assert.equal(cloned.host,copy);assert.equal(cloned.mode,shadowMode);assert.equal(cloned.delegatesFocus,true);assert.equal(cloned.clonable,true);
        assert.equal(cloned.innerHTML,'<div>shadow</div>');assert.equal(cloned.firstChild.shadowRoot.innerHTML,'<u>nested</u>');
        assert.equal(cloned.ownerDocument,copy.ownerDocument);assert.equal(cloned.firstChild.ownerDocument,copy.ownerDocument);
        assert.equal(copy.shadowRoot,shadowMode==='open'?cloned:null);
        cloned.firstChild.textContent='changed';assert.equal(root.firstChild.textContent,'shadow');
      }
      assert.equal(host.cloneNode(false).childNodes.length,0);assert.equal(host.cloneNode(true).innerHTML,'<i>light</i>');
    }
  });
  test(`${mode}: Range partial host clones its shadow without extracting shadow content`,()=>{
    for(const extract of [false,true]) {
      const {document:doc}=createEnvironment('<body><p>abcdef</p><div><span>UnassignedText</span></div>',{domConformance:mode});
      const p=doc.querySelector('p'),host=doc.querySelector('div'),root=host.attachShadow({mode:'open',clonable:true});root.innerHTML='<span>InnerText</span>';
      const range=doc.createRange();range.setStart(p.firstChild,3);range.setEnd(host,1);
      const fragment=extract?range.extractContents():range.cloneContents();
      assert.equal(fragment.firstChild.outerHTML,'<p>def</p>');assert.equal(fragment.lastChild.outerHTML,'<div><span>UnassignedText</span></div>');
      assert.notEqual(fragment.lastChild.shadowRoot,root);assert.equal(fragment.lastChild.shadowRoot.innerHTML,root.innerHTML);assert.equal(root.innerHTML,'<span>InnerText</span>');
      assert.equal(host.innerHTML,extract?'':'<span>UnassignedText</span>');
    }
  });
  test(`${mode}: clone uses private shadow flags and excludes nonclonable roots`,()=>{
    const {document:doc,window}=createEnvironment('<body>',{domConformance:mode});
    const host=doc.createElement('div'),root=host.attachShadow({mode:'open',clonable:true});root.innerHTML='<i>x</i>';
    for(const key of ['clonable','mode','delegatesFocus'])Object.defineProperty(root,key,{get(){throw Error('public flag read')},configurable:true});
    host.__shadow={clonable:false};
    assert.equal(host.cloneNode(false).shadowRoot.innerHTML,'<i>x</i>');
    const plain=doc.createElement('div'),nonclonable=plain.attachShadow({mode:'open'});assert.equal(nonclonable.clonable,false);assert.equal(plain.cloneNode(true).shadowRoot,null);
    const getter=Object.getOwnPropertyDescriptor(window.ShadowRoot.prototype,'clonable').get;assert.throws(()=>getter.call({}),TypeError);
  });
}

test('new clonable option converts before other supported members and reentry preserves attached root',()=>{
 const {document:doc}=createEnvironment('<body>');const order=[],host=doc.createElement('div');
 host.attachShadow({get clonable(){order.push('clonable');return true},get delegatesFocus(){order.push('delegatesFocus');return true},get mode(){order.push('mode');return 'open'}});
 assert.deepEqual(order,control.order);
 const reentry=doc.createElement('div');let inner;
 assert.throws(()=>reentry.attachShadow({get clonable(){inner=reentry.attachShadow({mode:'open'});return true},mode:'open'}),{name:'NotSupportedError'});
 assert.equal(reentry.shadowRoot,inner);
 const marker={};assert.throws(()=>doc.createElement('div').attachShadow({get clonable(){throw marker},get mode(){assert.fail('mode read after exception')}}),error=>error===marker);
});
test('custom-element clone construction sees a copied root without replacing it',()=>{
 const {document:doc,window}=createEnvironment('<body>');const seen=[];
 window.customElements.define('shadow-clone-test',class extends window.HTMLElement {constructor(){super();seen.push(!!this.shadowRoot);if(!this.shadowRoot)this.attachShadow({mode:'open',clonable:true}).innerHTML='<b>custom</b>'}});
 const source=doc.createElement('shadow-clone-test'),copy=source.cloneNode(false);
 assert.deepEqual(seen,control.custom.seen);assert.equal(copy.shadowRoot.innerHTML,'<b>custom</b>');assert.notEqual(copy.shadowRoot,source.shadowRoot);
});

test('both profiles match the full fresh pinned public clone surface',()=>{
 for(const domConformance of ['chrome-158','spec']){
  const {document:doc}=createEnvironment('<body>',{domConformance}),rows=[];
  for(const mode of ['open','closed'])for(const deep of [false,true]){
   const host=doc.createElement('div');host.innerHTML='<i>light</i>';const root=host.attachShadow({mode,clonable:true,delegatesFocus:true});root.innerHTML='<span>shadow</span>';
   const imported=doc.implementation.createHTMLDocument().importNode(host,deep),copy=host.cloneNode(deep),closedRootErrors=[];
   if(mode==='closed')for(const node of [copy,imported]){try{node.attachShadow({mode:'closed'});closedRootErrors.push(null)}catch(error){closedRootErrors.push(error.name)}}
   rows.push({mode,deep,closedRootErrors,light:copy.innerHTML,root:copy.shadowRoot?.innerHTML??null,clonable:copy.shadowRoot?.clonable??null,focus:copy.shadowRoot?.delegatesFocus??null,importLight:imported.innerHTML,importRoot:imported.shadowRoot?.innerHTML??null});
  }
  assert.deepEqual(rows,control.rows);
 }
});
