import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import vm from 'node:vm';
import {createEnvironment,resolveDomConformance,LATEST_SUPPORTED_CHROME_VERSION,SUPPORTED_CHROME_VERSIONS} from '../src/runtime/index.mjs';
import {DOM_PROFILE_DECISIONS,documentConformanceProfile,conformanceUsesStandard} from '../src/runtime/conformance.mjs';
import {installGlobals} from '../src/environment/install.mjs';

const probe=(0,eval)(readFileSync(new URL('./fixtures/dom-conformance-records.js',import.meta.url),'utf8'));
test('latest is the recorded158 profile and legacy selectors resolve identically',()=>{
 const latest=resolveDomConformance();
 assert.deepEqual(latest,{id:'chrome-158',mode:'chrome',chromeVersion:158,recordedChromeVersion:'158.0.8127.88',baselineVersion:158});
 assert.equal(LATEST_SUPPORTED_CHROME_VERSION,158);assert.deepEqual(SUPPORTED_CHROME_VERSIONS,[158]);
 for(const [mode,version]of [[undefined,undefined],['chrome',undefined],['chrome','latest'],['chrome',158],['chrome-158',undefined]])assert.equal(resolveDomConformance(mode,version),latest);
 assert.equal(Object.isFrozen(latest),true);assert.equal(Object.isFrozen(SUPPORTED_CHROME_VERSIONS),true);
 assert.throws(()=>{latest.chromeVersion=159},TypeError);assert.throws(()=>SUPPORTED_CHROME_VERSIONS.push(159),TypeError);
 const spec=resolveDomConformance('spec');assert.equal(spec.chromeVersion,null);assert.equal(spec.id,'spec');
 const ids=JSON.parse(readFileSync(new URL('../harness/dom-wpt/deviations.json',import.meta.url))).records.map(x=>x.id);
 for(const id of ids)assert.ok(DOM_PROFILE_DECISIONS.includes(id),id);
 for(const key of DOM_PROFILE_DECISIONS){assert.equal(conformanceUsesStandard('chrome-158',key),false);assert.equal(conformanceUsesStandard('spec',key),true);}
 assert.throws(()=>conformanceUsesStandard('chrome-158','unrecorded'),/unknown/);
});
test('unsupported and conflicting versions fail before parsing or input conversion',()=>{
 let touched=0;const html={toString(){touched++;return '<body>'}};
 for(const version of [159,157,0,-1,158.5,NaN,Infinity,'158',null,{},158n,Symbol('version')])assert.throws(()=>createEnvironment(html,{chromeVersion:version}),TypeError);
 for(const options of [{domConformance:'spec',chromeVersion:158},{domConformance:'chrome-158',chromeVersion:158},{domConformance:'chrome-159'},{domConformance:'chrome-0158'}])assert.throws(()=>createEnvironment(html,options),TypeError);
 const value={[Symbol.toPrimitive](){touched++;return 158}};assert.throws(()=>resolveDomConformance('chrome',value),TypeError);
 assert.equal(touched,0);assert.throws(()=>resolveDomConformance('chrome',159),/unsupported.*159.*158/);
 assert.throws(()=>installGlobals({}, {chromeVersion:159}),/unsupported.*159/);
});
test('default explicit latest and pinned158 keep every current decision',()=>{
 const expected=probe(createEnvironment('<body>',{domConformance:'chrome-158'}).window);
 for(const options of [{},{domConformance:'chrome'},{chromeVersion:'latest'},{chromeVersion:158},{domConformance:'chrome',chromeVersion:158}]){
  const env=createEnvironment('<body>',options);assert.equal(env.conformance,resolveDomConformance());assert.throws(()=>{env.conformance=resolveDomConformance('spec')},TypeError);assert.deepEqual(probe(env.window),expected);
 }
});
test('profiles are fixed per environment and follow derived documents and adoption',async()=>{
 const options={domConformance:'chrome',chromeVersion:158};const pinned=createEnvironment('<body>',options),spec=createEnvironment('<body>',{domConformance:'spec'});
 options.domConformance='spec';options.chromeVersion=159;
 const accepts=doc=>{try{doc.createProcessingInstruction('\ufffd','');return true}catch(e){assert.equal(e.name,'InvalidCharacterError');return false}};
 await Promise.all([pinned,spec].map(async env=>{
  const expected=env===spec;const doc=env.document;
  for(const derived of [doc,new env.window.Document(),doc.implementation.createHTMLDocument(''),doc.implementation.createDocument(null,'root')]){
   assert.equal(accepts(derived),expected);assert.equal(documentConformanceProfile(derived),env.conformance);
  }
  const template=doc.createElement('template');template.innerHTML='<template><i/></template>';
  assert.equal(accepts(template.content.ownerDocument),expected);
  env.reset('<body><i/>');assert.equal(accepts(env.document),expected);
 }));
 const pi=pinned.document.createProcessingInstruction('x','a="1" >');assert.deepEqual(pi.getAttributeNames(),['a']);
 spec.document.adoptNode(pi);assert.deepEqual(pi.getAttributeNames(),[]);pinned.document.adoptNode(pi);assert.deepEqual(pi.getAttributeNames(),['a']);
});
test('installed globals pass profile selection into each context',()=>{
 for(const options of [{chromeVersion:158},{domConformance:'spec'}]){
  const context=vm.createContext({});const installed=installGlobals(context,options);
  try {assert.equal(installed.env.conformance.id,options.domConformance==='spec'?'spec':'chrome-158');assert.equal(vm.runInContext("(()=>{try{document.createProcessingInstruction('\\ufffd','');return true}catch{return false}})()",context),options.domConformance==='spec');}
  finally{installed.teardown();}
 }
});
