import {listenerErrorRelay} from '../listener-error-relay.mjs';
import vm from 'node:vm';
import { createEnvironment } from '../npm-conformance-runtime.mjs';
export const SRC_ELEMENT_SOURCE = 'dom/events/event-src-element-nullable.html';
export const SRC_ELEMENT_SHA = '53c49fef294af5ed509b47a3848808fd3a8442d8c7911567b8e925d724af7575';
export const SRC_SENTINEL_NAME = '__wpt_src_element_sentinel';
export const SRC_ASSERTION_MESSAGE = 'assert_unreached: src-element sentinel assertion Reached unreachable code';
export const SRC_SENTINEL = `test(()=>{let called=false;const target=document.createElement('div');document.body.appendChild(target);target.addEventListener('test',()=>{called=true;assert_unreached('src-element sentinel assertion')});target.dispatchEvent(new Event('test'));assert_true(called);},'__wpt_src_element_sentinel');`;
export function nativeSrcEvidence(result) {
  return result.complete?.status===1 && result.complete?.message===`Uncaught Error: ${SRC_ASSERTION_MESSAGE}` && result.results?.length===1 && result.results[0].name===SRC_SENTINEL_NAME && result.results[0].status===0;
}
export function npmSrcSentinel(harness, create = createEnvironment) {
  const env=create('<!doctype html><html><head></head><body></body></html>');
  try {
    const sandbox={};for(const key of env.globalKeys) if(typeof key==='string'){try{sandbox[key]=env.window[key]}catch{}}
    const context=vm.createContext(sandbox);context.self=context.window=context.parent=context.top=context.globalThis=context;
    Object.assign(context,{setTimeout:()=>1,clearTimeout:()=>{},setInterval:()=>1,clearInterval:()=>{}});
    vm.runInContext(harness,context,{timeout:5000});const results=[];context.setup({allow_uncaught_exception:true});context.__wptDispatchReportedError=listenerErrorRelay(env.window);
    context.add_result_callback(t=>results.push({name:t.name,status:t.status,message:t.message}));
    vm.runInContext(SRC_SENTINEL.replace("target.dispatchEvent(new Event('test'))","__wptDispatchReportedError(target,new Event('test'))"),context,{timeout:5000});
    return results.length===1 && results[0].name===SRC_SENTINEL_NAME && results[0].status===1 && results[0].message===SRC_ASSERTION_MESSAGE;
  } finally {env.reset?.();}
}

export const CASES = Object.freeze([]);
