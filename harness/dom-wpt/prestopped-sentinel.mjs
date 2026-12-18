import vm from 'node:vm';
import { createEnvironment } from './npm-conformance-runtime.mjs';

export const PRESTOP_SOURCES=Object.freeze(['dom/events/Event-dispatch-bubble-canceled.html','dom/events/Event-dispatch-propagation-stopped.html']);
export const PRESTOP_MODEL='unstopped-foo-path-v1';
// Both fixtures expect no callbacks. Check the same path with an unstopped event first.
export const PRESTOP_SENTINEL=`test(()=>{const target=document.getElementById('target'),nodes=[window,document,document.documentElement,document.body,document.getElementById('table'),document.getElementById('table-body'),document.getElementById('parent'),target],calls=[];for(let i=0;i<nodes.length;i++){nodes[i].addEventListener('foo',()=>calls.push(i+'c'),true);nodes[i].addEventListener('foo',()=>calls.push(i+'b'),false)}const evt=document.createEvent('Event');evt.initEvent('foo',true,true);target.dispatchEvent(evt);assert_array_equals(calls.sort(),['0b','0c','1b','1c','2b','2c','3b','3c','4b','4c','5b','5c','6b','6c','7b','7c']);},'__wpt_unstopped_foo_path__');`;
export function validPrestopSentinel(result) {
  return result.results?.length===1 && result.results[0].name==='__wpt_unstopped_foo_path__' && result.results[0].status===0 && (result.complete==null || result.complete.status===0);
}
export function npmPrestopSentinel(html,harness,create=createEnvironment) {
  const env=create(html);
  try {
    const sandbox={};for(const key of env.globalKeys) if(typeof key==='string')try{sandbox[key]=env.window[key]}catch{}
    const context=vm.createContext(sandbox);context.window=context.self=context.parent=context.top=context.globalThis=env.window;
    Object.assign(context,{setTimeout:()=>1,clearTimeout:()=>{},setInterval:()=>1,clearInterval:()=>{}});
    vm.runInContext(harness,context,{timeout:5000});
    for(const key of Object.getOwnPropertyNames(env.window)) if(!(key in context))try{context[key]=env.window[key]}catch{}
    const results=[];let complete=null;context.setup({explicit_done:true,output:false});context.add_result_callback(t=>results.push({name:t.name,status:t.status,message:t.message}));context.add_completion_callback((_,s)=>{complete={status:s.status}});
    vm.runInContext(PRESTOP_SENTINEL,context,{timeout:5000});context.done();env.window.dispatchEvent(new env.window.Event('load'));
    return validPrestopSentinel({results,complete});
  } catch{return false;} finally{env.reset?.();}
}
