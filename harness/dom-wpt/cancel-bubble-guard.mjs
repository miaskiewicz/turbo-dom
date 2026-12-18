import {createHash} from 'node:crypto';
import vm from 'node:vm';
import {createEnvironment} from './npm-conformance-runtime.mjs';
export const CANCEL_SOURCE='dom/events/Event-cancelBubble.html';
export const CANCEL_GUARD='stopper-and-phase-assertions-v1';
const SOURCE_SHA='863af4ba15f1dba39423e91ff1d96f9a1b1fbf176c0156a0137829eaea08a372';
const HARNESS_SHA='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa';
const REPORTER_SHA='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae';
const digest=x=>createHash('sha256').update(x).digest('hex');
export function guardCancelBubble(html,script,resources) {
 const keys=[CANCEL_SOURCE,'resources/testharness.js','resources/testharnessreport.js'].sort();
 if(JSON.stringify(Object.keys(resources).sort())!==JSON.stringify(keys)||digest(html)!==SOURCE_SHA||resources[CANCEL_SOURCE]!==SOURCE_SHA||resources['resources/testharness.js']!==HARNESS_SHA||resources['resources/testharnessreport.js']!==REPORTER_SHA) throw Error('unreviewed cancelBubble resources');
 const inline=[...html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)].filter(m=>!(/\bsrc\s*=/i.test(m[1])));
 if(inline.length!==1 || inline[0][2]!==script) throw Error('unreviewed cancelBubble inline script');
 const edits=[
  ["  middle.addEventListener('barbaz', function (e) {", "  var __wptBarbazCalled = false;\n  middle.addEventListener('barbaz', function (e) {\n    __wptBarbazCalled = true;"],
  ["  inner.dispatchEvent(barbazEvent);", "  inner.dispatchEvent(barbazEvent);\n  assert_true(__wptBarbazCalled, 'middle listener must run');"],
  ["  document.body.addEventListener('foobar', function listener(e) {", "  var __wptFoobarCalled = false;\n  document.body.addEventListener('foobar', function listener(e) {\n    __wptFoobarCalled = true;"],
  ["  document.body.dispatchEvent(e);", "  document.body.dispatchEvent(e);\n  assert_true(__wptFoobarCalled, 'body listener must run');"],
  ["  var propagationStopper = function (e) {", "  var __wptStopperCalls = 0;\n  var propagationStopper = function (e) {\n    __wptStopperCalls++;"],
  ["  inner.dispatchEvent(barEvent);", "  inner.dispatchEvent(barEvent);\n  assert_equals(__wptStopperCalls, 1, 'bubble stopper must run');"],
  ["  inner.dispatchEvent(quxEvent);", "  inner.dispatchEvent(quxEvent);\n  assert_equals(__wptStopperCalls, 2, 'capture stopper must run');"],
 ];
 for(const [old,replacement] of edits){if(script.split(old).length!==2)throw Error('cancelBubble fixture shape changed');script=script.replace(old,replacement);}
 return script;
}
export const CANCEL_SENTINEL=`for(const [capture,name] of [[true,'capture'],[false,'bubble']]) test(t=>{const p=document.createElement('div'),c=p.appendChild(document.createElement('div'));let called=false;p.addEventListener('probe',t.step_func(()=>{called=true;assert_unreached(name+' sentinel')}),capture);c.dispatchEvent(new Event('probe',{bubbles:true}));assert_true(called);},name);`;
export function validCancelSentinel(result){return (result.complete == null || result.complete.status===0) && result.results?.length===2 && ['capture','bubble'].every((name,i)=>result.results[i].name===name && result.results[i].status===1 && result.results[i].message===`assert_unreached: ${name} sentinel Reached unreachable code`);}
export function npmCancelSentinel(harness,create=createEnvironment){const env=create('<!doctype html><html><head></head><body></body></html>');try{const sandbox={};for(const key of env.globalKeys)if(typeof key==='string')try{sandbox[key]=env.window[key]}catch{}const context=vm.createContext(sandbox);context.self=context.window=context.parent=context.top=context.globalThis=context;Object.assign(context,{setTimeout:()=>1,clearTimeout:()=>{},setInterval:()=>1,clearInterval:()=>{}});vm.runInContext(harness,context,{timeout:5000});const results=[];let complete=null;context.setup({explicit_done:true,output:false});context.add_result_callback(t=>results.push({name:t.name,status:t.status,message:t.message}));context.add_completion_callback((_,s)=>{complete={status:s.status}});vm.runInContext(CANCEL_SENTINEL,context,{timeout:5000});context.done();env.window.dispatchEvent(new env.window.Event('load'));return validCancelSentinel({results,complete});}catch{return false;}finally{env.reset?.();}}
