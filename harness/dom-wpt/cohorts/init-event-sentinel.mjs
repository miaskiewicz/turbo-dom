import vm from 'node:vm';
import { createEnvironment } from '../npm-conformance-runtime.mjs';
export const INIT_EVENT_SOURCE = 'dom/events/Event-initEvent.html';
export const INIT_WHILE_SOURCE = 'dom/events/Event-init-while-dispatching.html';
export const INIT_GUARD_SOURCES = Object.freeze([INIT_EVENT_SOURCE, INIT_WHILE_SOURCE]);
export function initSentinel(file) {
  const types = file === INIT_EVENT_SOURCE ? ['Event'] : file === INIT_WHILE_SOURCE ? ['KeyboardEvent','MouseEvent','CustomEvent','UIEvent','Event'] : [];
  if (!types.length) throw Error('unreviewed event sentinel source');
  return types.map(type => {
    const name = `__wpt_init_listener_${type}`;
    const event = file === INIT_EVENT_SOURCE ? "document.createEvent('Event')" : `new ${type}('type')`;
    return `(()=>{const t=async_test('${name}');t.step(()=>{const e=${event};${file === INIT_EVENT_SOURCE ? "e.initEvent('type',false,false);" : ''}const target=document.createElement('div');target.addEventListener('type',t.step_func(()=>assert_unreached('${name}')),false);target.dispatchEvent(e)});t.done()})();`;
  }).join('\n');
}
export function validInitSentinel(file, result, requireCompletion=true) {
  const types=file===INIT_EVENT_SOURCE?['Event']:file===INIT_WHILE_SOURCE?['KeyboardEvent','MouseEvent','CustomEvent','UIEvent','Event']:[];
  return types.length>0 && (!requireCompletion || result.complete?.status===0) && result.results?.length===types.length && types.every(type=>{
    const name=`__wpt_init_listener_${type}`, rows=result.results.filter(row=>row.name===name);
    return rows.length===1 && rows[0].status===1 && rows[0].message===`assert_unreached: ${name} Reached unreachable code`;
  });
}
export function npmInitSentinel(file,harness,create=createEnvironment) {
  const env=create('<!doctype html><html><head></head><body></body></html>');
  try {
    const sandbox={};for(const key of env.globalKeys) if(typeof key==='string') {try{sandbox[key]=env.window[key]}catch{}}
    const context=vm.createContext(sandbox);context.window=context.self=context.parent=context.top=context.globalThis=env.window;
    Object.assign(context,{setTimeout:()=>1,clearTimeout:()=>{},setInterval:()=>1,clearInterval:()=>{}});
    vm.runInContext(harness,context,{timeout:5000});
    for(const key of Object.getOwnPropertyNames(env.window)) if(!(key in context)){try{context[key]=env.window[key]}catch{}}
    const results=[];let complete=null;
    context.add_result_callback(t=>results.push({name:t.name,status:t.status,message:t.message}));
    context.add_completion_callback((_,s)=>{complete={status:s.status,message:s.message}});
    vm.runInContext(initSentinel(file),context,{timeout:5000});
    context.done();
    env.window.dispatchEvent(new env.window.Event('load'));
    return validInitSentinel(file,{results,complete},false);
  } catch {return false;} finally {env.reset?.();}
}
export const CASES=Object.freeze([]);
