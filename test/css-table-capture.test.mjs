import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';
import {nativeCssTextRealmPrototype} from '../src/runtime/dom.mjs';
import {createDefaultCssCapture,CssDomSnapshotCapabilityError} from '../src/runtime/css-default-capture.mjs';
const policy={maxNodes:128,maxDepth:64,maxPathUnits:4096,maxTextUnits:4096,maxAttributes:128,maxAttributeUnits:4096};
const html='<!doctype html><table><thead><tr><th>head</th></tr></thead><tbody><tr><td>body</td></tr></tbody><tfoot><tr><td>foot</td></tr></tfoot></table>';
for(const mode of ['chrome','spec']){
 test(`CSS captures the real four table interfaces (${mode})`,()=>{
  const env=createEnvironment(html,{domConformance:mode});
  try {
   const w=env.window,d=env.document;
   for(const [tag,name]of [['table','HTMLTableElement'],['thead','HTMLTableSectionElement'],['tbody','HTMLTableSectionElement'],['tfoot','HTMLTableSectionElement'],['tr','HTMLTableRowElement'],['td','HTMLTableCellElement'],['th','HTMLTableCellElement']])assert.equal(Object.getPrototypeOf(d.querySelector(tag)),w[name].prototype);
   const capture=createDefaultCssCapture();assert.ok(capture.capture(d,policy));
   const table=d.querySelector('table'),clone=table.cloneNode(true);d.body.append(clone);assert.ok(capture.capture(d,policy));
   table.deleteRow(-1);assert.ok(capture.capture(d,policy));
  }finally{env.reset()}
 });
 test(`CSS rejects unknown and poisoned table prototypes (${mode})`,()=>{
  for(const tag of ['table','tbody','tr','td']){
   const env=createEnvironment(html,{domConformance:mode});
   try {
    const node=env.document.querySelector(tag),native=Object.getPrototypeOf(node);
    Object.setPrototypeOf(node,Object.create(native));
    assert.throws(()=>createDefaultCssCapture().capture(env.document,policy),/unknown native prototype/);
    Object.setPrototypeOf(node,native);assert.ok(createDefaultCssCapture().capture(env.document,policy));
    const expected=nativeCssTextRealmPrototype(native)?'unknown native prototype':'constructor field __attrs';
    let hits=0;Object.defineProperty(native,'__attrs',{configurable:true,get(){hits++;throw Error('guest')}});
    try{assert.throws(()=>createDefaultCssCapture().capture(env.document,policy),error=>error instanceof CssDomSnapshotCapabilityError&&error.message==='turbo-dom: CSS DOM snapshot '+expected);assert.equal(hits,0)}finally{delete native.__attrs}
   }finally{env.reset()}
  }
 });
}
