import {createHash} from 'node:crypto';
import vm from 'node:vm';
import {createEnvironment} from './npm-conformance-runtime.mjs';
import {validCancelSentinel} from './cancel-bubble-guard.mjs';
export const CAPTURE_SOURCE='dom/events/EventListenerOptions-capture.html';
export const CAPTURE_GUARD='document-phase-assertions-v1';
const SOURCE_SHA='25e3e924ccd5bde16468d5bb7ee013fe34f67eec73d787fe49f0e2a82b01c0fb';
const HARNESS_SHA='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa';
const REPORTER_SHA='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae';
const digest=x=>createHash('sha256').update(x).digest('hex');
export function guardCapture(html,script,resources){
 const keys=[CAPTURE_SOURCE,'resources/testharness.js','resources/testharnessreport.js'].sort();
 if(JSON.stringify(Object.keys(resources).sort())!==JSON.stringify(keys)||digest(html)!==SOURCE_SHA||resources[CAPTURE_SOURCE]!==SOURCE_SHA||resources['resources/testharness.js']!==HARNESS_SHA||resources['resources/testharnessreport.js']!==REPORTER_SHA)throw Error('unreviewed capture resources');
 const inline=[...html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)].filter(m=>!(/\bsrc\s*=/i.test(m[1])));if(inline.length!==1||inline[0][2]!==script)throw Error('unreviewed capture inline script');
 const edits=[['test(function() {','test(function() {\n  __wptCurrentTest = this;',4],['  var handler = function handler(e) {','  var handler = __wptCurrentTest.step_func(function handler(e) {',2],['  }\n  document.addEventListener','  });\n  document.addEventListener',2]];
 for(const [old,replacement,count] of edits){if(script.split(old).length!==count+1)throw Error('capture fixture shape changed');script=script.replaceAll(old,replacement);}
 return 'var __wptCurrentTest;\n'+script;
}
export const CAPTURE_SENTINEL=`for(const [capture,name] of [[true,'capture'],[false,'bubble']]) test(t=>{let called=false;const handler=t.step_func(()=>{called=true;assert_unreached(name+' sentinel')});document.addEventListener('probe',handler,capture);t.add_cleanup(()=>document.removeEventListener('probe',handler,capture));document.body.dispatchEvent(new Event('probe',{bubbles:true}));assert_true(called);},name);`;
export function npmCaptureSentinel(harness,create=createEnvironment){const env=create('<!doctype html><html><head></head><body></body></html>');try{const box={};for(const k of env.globalKeys)if(typeof k==='string')try{box[k]=env.window[k]}catch{}const context=vm.createContext(box);context.self=context.window=context.parent=context.top=context.globalThis=context;Object.assign(context,{setTimeout:()=>1,clearTimeout:()=>{},setInterval:()=>1,clearInterval:()=>{}});vm.runInContext(harness,context,{timeout:5000});const results=[];let complete=null;context.setup({explicit_done:true,output:false});context.add_result_callback(t=>results.push({name:t.name,status:t.status,message:t.message}));context.add_completion_callback((_,s)=>{complete={status:s.status}});vm.runInContext(CAPTURE_SENTINEL,context,{timeout:5000});context.done();env.window.dispatchEvent(new env.window.Event('load'));return validCancelSentinel({results,complete});}catch{return false;}finally{env.reset?.();}}
