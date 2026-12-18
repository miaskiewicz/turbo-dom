import {createHash} from 'node:crypto';
import {CLASSIC_ASSERTIONS,CLASSIC_ASSERTION_ROWS} from './npm-classic-assertion-proof.mjs';
const hostIsArray=Array.isArray;
export const ASSERTION_DELIVERY_MODEL='measured-canonical-assertion-throws-v3';
export const ASSERTION_FAILURES=Object.freeze([
 ...Object.entries(CLASSIC_ASSERTIONS).map(([name,call],i)=>Object.freeze({name,call,message:CLASSIC_ASSERTION_ROWS[i].message})),
 Object.freeze({name:'assert_array_equals',call:'assert_array_equals([1],[2])',message:'assert_array_equals: expected property 0 to be 2 but got 1 (expected array [2] got [1])'}),
 Object.freeze({name:'assert_throws_js',call:'assert_throws_js(TypeError,()=>{})',message:'assert_throws_js: function "()=>{}" did not throw'}),
 Object.freeze({name:'assert_implements',call:'assert_implements(false)',message:'assert_implements: undefined'}),
 Object.freeze({name:'assert_class_string',call:"assert_class_string({},'Array')",message:'assert_class_string: expected "[object Array]" but got "[object Object]"'}),
]);
export const ASSERTION_REGISTRATIONS=Object.freeze(['test','async_test','promise_test','promise_setup','setup','done','add_result_callback','add_completion_callback']);
function factory(root,definitions,registrations) {
 const proto=Object.getPrototypeOf,readOwn=Object.getOwnPropertyDescriptor,apply=Reflect.apply,setProto=Object.setPrototypeOf;
 const own=(target,key)=>{const descriptor=readOwn(target,key);if(descriptor)setProto(descriptor,null);return descriptor};
 const functionPrototype=proto(function(){}),toSource=own(functionPrototype,'toString').value;
 let typePrototype;try{null.assertionDeliveryEngine}catch(error){typePrototype=proto(error)}
 const errorPrototype=proto(typePrototype),typeConstructor=own(typePrototype,'constructor')?.value,errorConstructor=own(errorPrototype,'constructor')?.value;
 const objectPrototype=proto({}),arrayPrototype=proto([]);
 const objectConstructor=own(objectPrototype,'constructor')?.value,arrayConstructor=own(arrayPrototype,'constructor')?.value;
 const functionConstructor=own(functionPrototype,'constructor')?.value,reflect=Reflect;
 const globalDescriptor=own(root,'globalThis'),initialGlobal=globalDescriptor&&'value' in globalDescriptor?root.globalThis:undefined;
 const same=(a,b)=>a===b||!!a&&!!b&&a.value===b.value&&a.get===b.get&&a.set===b.set&&a.writable===b.writable&&a.enumerable===b.enumerable&&a.configurable===b.configurable;
 const native=(fn,name)=>typeof fn==='function'&&proto(fn)===functionPrototype&&apply(toSource,fn,[])===`function ${name}() { [native code] }`;
 const slots=[];setProto(slots,null);
 function save(target,key){slots[slots.length]={__proto__:null,target,key,descriptor:own(target,key)}}
 for(const key of ['Object','Array','Function','Error','TypeError','Reflect','self','globalThis'])save(root,key);
 for(const pair of [[Object,'getPrototypeOf'],[Object,'getOwnPropertyDescriptor'],[Object,'setPrototypeOf'],[Reflect,'apply'],[functionPrototype,'apply'],[functionPrototype,'call'],[functionPrototype,'toString'],[objectPrototype,'constructor'],[arrayPrototype,'constructor'],[functionPrototype,'constructor'],[typePrototype,'constructor'],[errorPrototype,'constructor']])save(pair[0],pair[1]);
 let publicData=true;for(let i=0;i<8;i++){const field=slots[i].descriptor;publicData=publicData&&!!field&&'value' in field;}
 const initialRoots=publicData&&!!globalDescriptor&&'value' in globalDescriptor&&globalThis===initialGlobal&&Object===objectConstructor&&Array===arrayConstructor&&Function===functionConstructor&&Error===errorConstructor&&TypeError===typeConstructor&&
  native(proto,'getPrototypeOf')&&native(readOwn,'getOwnPropertyDescriptor')&&native(setProto,'setPrototypeOf')&&native(apply,'apply')&&native(toSource,'toString')&&native(own(functionPrototype,'apply')?.value,'apply')&&native(own(functionPrototype,'call')?.value,'call');
 return function initialize(provider) {
  const selfDescriptor=own(root,'self');
  const providerPrototype=provider&&(typeof provider==='object'||typeof provider==='function')?proto(provider):null,rootPrototype=proto(root);
  let startup=initialRoots&&!!selfDescriptor&&'value' in selfDescriptor&&selfDescriptor.value===provider;
  const initialSelf=startup?root.self:undefined;startup=startup&&self===initialSelf;
  const names=[];setProto(names,null);names[0]='AssertionError';for(let i=0;i<definitions.length;i++)names[i+1]=definitions[i].name;for(let i=0;i<registrations.length;i++)names[definitions.length+1+i]=registrations[i].name;
  function absent(target,key){let item=target;while(item!==null){if(own(item,key))return false;item=proto(item)}return true}
  for(let i=0;i<names.length;i++)startup=startup&&absent(provider,names[i])&&(provider===root||absent(root,names[i]));
  function stable(){
   if(!startup||proto(root)!==rootPrototype||proto(provider)!==providerPrototype||self!==initialSelf||globalThis!==initialGlobal||Object!==objectConstructor||Array!==arrayConstructor||Function!==functionConstructor||Error!==errorConstructor||TypeError!==typeConstructor||Reflect!==reflect)return false;
   for(let i=0;i<slots.length;i++){const slot=slots[i];if(!same(own(slot.target,slot.key),slot.descriptor))return false}
   return true;
  }
  const publications=[];setProto(publications,null);
  const implementations=[];setProto(implementations,null);
  let ready=false,bound=false,publicationBroken=false;
  function publish(value,name,target){
   for(let i=0;i<names.length;i++)if(name===names[i]){
    if(!ready||bound||target!==initialSelf||typeof value!=='function'||publications[i]!==undefined)publicationBroken=true;
    publications[i]=value;return;
   }
  }
  function publishAssertion(value,name){
   for(let i=0;i<definitions.length;i++)if(name===definitions[i].name){
    if(!ready||bound||typeof value!=='function'||implementations[i]!==undefined)publicationBroken=true;
    implementations[i]={__proto__:null,value,prototype:proto(value),apply:own(value,'apply'),call:own(value,'call')};return;
   }
  }
  function implementationStable(index){
   const saved=implementations[index];
   return !!saved&&saved.prototype===functionPrototype&&proto(saved.value)===saved.prototype&&same(own(saved.value,'apply'),saved.apply)&&same(own(saved.value,'call'),saved.call);
  }
  function beforeHarness(){
   ready=stable();
   for(let i=0;i<names.length;i++)ready=ready&&absent(provider,names[i])&&(provider===root||absent(root,names[i]));
   if(!ready)throw new typeConstructor('assertion startup state changed');
   return true;
  }
  function bind(){
   if(!ready||bound||publicationBroken||!stable())throw new typeConstructor('assertion startup state changed');bound=true;
   const assertionDescriptor=own(provider,'AssertionError');
   const Assertion=assertionDescriptor?.value,assertionPrototype=Assertion?.prototype;
   if(!assertionDescriptor||assertionDescriptor.writable!==true||Assertion!==publications[0]||typeof Assertion!=='function'||proto(assertionPrototype)!==errorPrototype)throw new typeConstructor('assertion publisher is not data');
   const anchors=[];setProto(anchors,null);
   for(let i=0;i<definitions.length;i++){
    const definition=definitions[i],descriptor=own(provider,definition.name);
    if(!implementationStable(i)||!descriptor||descriptor.writable!==true||descriptor.value!==publications[i+1]||typeof descriptor.value!=='function')throw new typeConstructor('assertion publisher is not data');
    anchors[i]={__proto__:null,name:definition.name,call:definition.call,read:definition.read,fn:descriptor.value,descriptor};
   }
   const registrationAnchors=[];setProto(registrationAnchors,null);
   for(let i=0;i<registrations.length;i++){
    const registration=registrations[i],descriptor=own(provider,registration.name);
    if(!descriptor||descriptor.writable!==true||descriptor.value!==publications[definitions.length+1+i]||typeof descriptor.value!=='function')throw new typeConstructor('registration publisher is not data');
    registrationAnchors[i]={__proto__:null,name:registration.name,read:registration.read,fn:descriptor.value,descriptor};
   }
   return function measure() {
    let engineRoots=false,assertionRoot=false,registrationRoot=false;
    try {
     engineRoots=stable()&&typeof typeConstructor==='function'&&typeof errorConstructor==='function'&&TypeError===typeConstructor&&Error===errorConstructor&&
      typeConstructor.prototype===typePrototype&&errorConstructor.prototype===errorPrototype&&proto(typeConstructor)===errorConstructor&&proto(errorConstructor)===functionPrototype&&
      apply(toSource,typeConstructor,[])==='function TypeError() { [native code] }'&&apply(toSource,errorConstructor,[])==='function Error() { [native code] }';
     const rootAssertion=own(root,'AssertionError');
     assertionRoot=same(own(provider,'AssertionError'),assertionDescriptor)&&!!rootAssertion&&'value' in rootAssertion&&rootAssertion.value===Assertion&&AssertionError===Assertion&&Assertion.prototype===assertionPrototype&&proto(assertionPrototype)===errorPrototype;
    }catch{}
    try{
     registrationRoot=true;
     for(let i=0;i<registrationAnchors.length;i++){
      const anchor=registrationAnchors[i],descriptor=own(root,anchor.name);
      if(!descriptor||!('value' in descriptor)||descriptor.value!==anchor.fn||anchor.read()!==anchor.fn||!same(own(provider,anchor.name),anchor.descriptor)){registrationRoot=false;break;}
     }
    }catch{registrationRoot=false}
    const observations=[];setProto(observations,null);
    for(let i=0;i<anchors.length;i++) {
     const anchor=anchors[i];let current,identityMatches=false;
     try{const rootDescriptor=own(root,anchor.name);if(rootDescriptor&&'value' in rootDescriptor){current=anchor.read();identityMatches=implementationStable(i)&&rootDescriptor.value===anchor.fn&&current===anchor.fn&&same(own(provider,anchor.name),anchor.descriptor)}}catch{}
     const row={__proto__:null,name:anchor.name,callable:typeof current==='function',identityMatches,threw:false,assertionPrototypeMatches:false,message:null};
     if(engineRoots&&assertionRoot&&row.callable&&row.identityMatches)try{anchor.call();}catch(error){
      row.threw=true;
      if(error!==null&&(typeof error==='object'||typeof error==='function'))try{row.assertionPrototypeMatches=proto(error)===assertionPrototype;const descriptor=own(error,'message');if(typeof descriptor?.value==='string')row.message=descriptor.value;}catch{}
     }
     observations[i]=row;
    }
    return {__proto__:null,engineRoots,assertionRoot,registrationRoot,observations};
   };
  }
  return {__proto__:null,beforeHarness,publish,publishAssertion,bind};
 };
}
const definitionsSource=`[${ASSERTION_FAILURES.map(({name,call})=>`{name:${JSON.stringify(name)},call:()=>{${call}},read:()=>${name}}`).join(',')}]`;
const registrationsSource=`[${ASSERTION_REGISTRATIONS.map(name=>`{name:${JSON.stringify(name)},read:()=>${name}}`).join(',')}]`;
export const ASSERTION_FACTORY_SOURCE=`(${factory.toString()})(this,${definitionsSource},${registrationsSource})`;
// The receipt binds the full early factory, not a late helper snapshot.
export const ASSERTION_CAPTURE_SOURCE=ASSERTION_FACTORY_SOURCE;
export const ASSERTION_HARNESS_SHA256='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa';
export const ASSERTION_PUBLISH_SITE='    function expose(object, name)\n    {\n';
export const ASSERTION_PUBLISH_HOOK='        __domWptAssertionFactory.publish(object,name,global_scope);\n';
export const ASSERTION_IMPLEMENTATION_SITE='    function expose_assert(f, name) {\n';
export const ASSERTION_IMPLEMENTATION_HOOK='        __domWptAssertionFactory.publishAssertion(f,name);\n';
export function instrumentAssertionHarness(source){
 if(createHash('sha256').update(source).digest('hex')!==ASSERTION_HARNESS_SHA256||source.split(ASSERTION_PUBLISH_SITE).length!==2||source.split(ASSERTION_IMPLEMENTATION_SITE).length!==2)throw new Error('assertion helper bytes changed');
 return source.replace(ASSERTION_PUBLISH_SITE,ASSERTION_PUBLISH_SITE+ASSERTION_PUBLISH_HOOK).replace(ASSERTION_IMPLEMENTATION_SITE,ASSERTION_IMPLEMENTATION_SITE+ASSERTION_IMPLEMENTATION_HOOK);
}
export const ASSERTION_CAPTURE_SHA256=createHash('sha256').update(ASSERTION_FACTORY_SOURCE+'\n'+ASSERTION_PUBLISH_SITE+ASSERTION_PUBLISH_HOOK+'\n'+ASSERTION_IMPLEMENTATION_SITE+ASSERTION_IMPLEMENTATION_HOOK).digest('hex');
export function validAssertionMeasurement(measured) {
 if(measured?.engineRoots!==true||measured.assertionRoot!==true||measured.registrationRoot!==true||!hostIsArray(measured.observations)||measured.observations.length!==ASSERTION_FAILURES.length)return false;
 for(let i=0;i<ASSERTION_FAILURES.length;i++) {
  const row=measured.observations[i],expected=ASSERTION_FAILURES[i];
  if(row?.name!==expected.name||row.callable!==true||row.identityMatches!==true||row.threw!==true||row.assertionPrototypeMatches!==true||row.message!==expected.message)return false;
 }
 return true;
}
export function assertionDeliveryObservation(measure) {
 try {return {__proto__:null,model:ASSERTION_DELIVERY_MODEL,captureSha256:ASSERTION_CAPTURE_SHA256,...measure()};}
 catch {return {__proto__:null,model:ASSERTION_DELIVERY_MODEL,captureSha256:ASSERTION_CAPTURE_SHA256,engineRoots:false,assertionRoot:false,observations:[]};}
}
export function assertionDeliveryReceipt(measure) {const proof=assertionDeliveryObservation(measure);return validAssertionDelivery(proof)?proof:null;}
export function validAssertionDelivery(proof) {return proof?.model===ASSERTION_DELIVERY_MODEL&&((proof.captureSha256===ASSERTION_CAPTURE_SHA256&&proof.observerTextScriptSha256===undefined)||(proof.captureSha256===OBSERVER_TEXT_ASSERTION_CAPTURE_SHA256&&proof.observerTextScriptSha256===OBSERVER_TEXT_SCRIPT_SHA256))&&validAssertionMeasurement(proof);}

// Exact authored async entry point shadows the registration name.
export const OBSERVER_TEXT_SCRIPT_SHA256="51e8d8e8fb0ef56e9d954ed4d9622f3712cdb3358ab8c1a41329cf7993d5aebb";
const observerTextFunction="async function test() {\n\n  let testElement1 = async_test(\"Setting Element.textContent\");\n  let el = document.createElement(\"div\");\n  let m = new MutationObserver((records) => testElement1.step(()=> {\n    assert_equals(records.length, 1, \"Should have one record\");\n    assert_equals(records[0].addedNodes[0].nodeType, Node.TEXT_NODE, \"Should have gotten a text node as a child.\");\n    assert_equals(records[0].addedNodes[0].data, \"foo\");\n    m.disconnect();\n    testElement1.done();\n  }));\n  m.observe(el, { childList: true });\n  el.textContent = \"foo\";\n\n  await Promise.resolve(); // Run microtasks\n\n  let testElement2 = async_test(\"Setting Element.textContent to the same value\");\n  m = new MutationObserver((records) => testElement2.step(()=> {\n    assert_equals(records.length, 1, \"Should have one record\");\n    assert_equals(records[0].removedNodes[0].nodeType, Node.TEXT_NODE, \"Should have removed a text node.\");\n    assert_equals(records[0].removedNodes[0].data, \"foo\");\n    assert_equals(records[0].addedNodes[0].nodeType, Node.TEXT_NODE, \"Should have gotten a text node as a child.\");\n    assert_equals(records[0].addedNodes[0].data, \"foo\");\n    m.disconnect();\n    testElement2.done();\n  }));\n  m.observe(el, { childList: true });\n  testElement2.step(() => { assert_equals(el.textContent, \"foo\"); });\n  el.textContent = \"foo\";\n\n  await Promise.resolve(); // Run microtasks\n\n  let testElement3 = async_test(\"Setting Element.textContent to a different value\");\n  m = new MutationObserver((records) => testElement3.step(()=> {\n    assert_equals(records.length, 1, \"Should have one record\");\n    assert_equals(records[0].removedNodes[0].nodeType, Node.TEXT_NODE, \"Should have removed a text node.\");\n    assert_equals(records[0].removedNodes[0].data, \"foo\");\n    assert_equals(records[0].addedNodes[0].nodeType, Node.TEXT_NODE, \"Should have gotten a text node as a child.\");\n    assert_equals(records[0].addedNodes[0].data, \"bar\");\n    m.disconnect();\n    testElement3.done();\n  }));\n  m.observe(el, { childList: true });\n  testElement3.step(() => { assert_equals(el.textContent, \"foo\"); });\n  el.textContent = \"bar\";\n\n  await Promise.resolve(); // Run microtasks\n\n  let testElement4 = async_test(\"Setting Element.textContent to the same value when the old node is a CDATASection\");\n  let xml = new DOMParser().parseFromString(\"<root></root>\", \"text/xml\");\n  el = xml.createElement(\"somelement\");\n  el.appendChild(xml.createCDATASection(\"foo\"));\n  m = new MutationObserver((records) => testElement4.step(()=> {\n    assert_equals(records.length, 1, \"Should have one record\");\n    assert_equals(records[0].removedNodes[0].nodeType, Node.CDATA_SECTION_NODE, \"Should have removed a cdata node.\");\n    assert_equals(records[0].removedNodes[0].data, \"foo\");\n    assert_equals(records[0].addedNodes[0].nodeType, Node.TEXT_NODE, \"Should have gotten a text node as a child.\");\n    assert_equals(records[0].addedNodes[0].data, \"foo\");\n    m.disconnect();\n    testElement4.done();\n  }));\n  m.observe(el, { childList: true });\n  testElement4.step(() => { assert_equals(el.textContent, \"foo\"); });\n  el.textContent = \"foo\";\n\n}";
export function observerTextFactory(source) {
 const needle="if(!descriptor||!('value' in descriptor)||descriptor.value!==anchor.fn||anchor.read()!==anchor.fn||!same(own(provider,anchor.name),anchor.descriptor))";
 if(source.split(needle).length!==2)throw Error('observer assertion factory boundary changed');
 const check=`if(anchor.name==='test'&&descriptor&&descriptor.value!==anchor.fn){if(descriptor.writable===anchor.descriptor.writable&&descriptor.enumerable===anchor.descriptor.enumerable&&(descriptor.configurable===anchor.descriptor.configurable||descriptor.configurable===false)&&typeof descriptor.value==='function'&&anchor.read()===descriptor.value&&apply(toSource,descriptor.value,[])===${JSON.stringify(observerTextFunction)}&&same(own(provider,anchor.name),descriptor))continue;registrationRoot=false;break;}\n      `;
 return source.replace(needle,check+needle).replace('return {__proto__:null,engineRoots,assertionRoot,registrationRoot,observations};',`return {__proto__:null,engineRoots,assertionRoot,registrationRoot,observations,observerTextScriptSha256:${JSON.stringify(OBSERVER_TEXT_SCRIPT_SHA256)}};`);
}
export const OBSERVER_TEXT_ASSERTION_FACTORY_SOURCE=observerTextFactory(ASSERTION_FACTORY_SOURCE);
export const OBSERVER_TEXT_ASSERTION_CAPTURE_SHA256=createHash('sha256').update(OBSERVER_TEXT_ASSERTION_FACTORY_SOURCE+'\n'+ASSERTION_PUBLISH_SITE+ASSERTION_PUBLISH_HOOK+'\n'+ASSERTION_IMPLEMENTATION_SITE+ASSERTION_IMPLEMENTATION_HOOK).digest('hex');
export function observerTextAssertionObservation(measure) {try{return {__proto__:null,model:ASSERTION_DELIVERY_MODEL,captureSha256:OBSERVER_TEXT_ASSERTION_CAPTURE_SHA256,...measure()}}catch{return {engineRoots:false}}}
