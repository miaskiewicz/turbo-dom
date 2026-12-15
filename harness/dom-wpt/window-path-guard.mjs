import {listenerErrorRelay} from './listener-error-relay.mjs';
import vm from 'node:vm';
import {createEnvironment} from './npm-conformance-runtime.mjs';
export const WINDOW_PATH_SOURCE='dom/events/window-composed-path.html';
export const WINDOW_PATH_SHA='7c3e2ffb7330aa1dc73808cedcbfbbf39853d80906f84785dcc1d64a3ad2c734';
export const WINDOW_PATH_MODEL='window-foo-assertion-v1';
export const PATH_NAME='__wpt_window_path_guard';
export const PATH_MESSAGE='assert_unreached: window path sentinel Reached unreachable code';
export const PATH_SENTINEL=`test(()=>{window.addEventListener('foo',()=>{assert_unreached('window path sentinel')});window.dispatchEvent(new Event('foo'));},'__wpt_window_path_guard');`;
export function validNativePath(result){return result.complete?.status===1 && result.complete?.message===`Uncaught Error: ${PATH_MESSAGE}` && result.results?.length===1 && result.results[0].name===PATH_NAME && result.results[0].status===0;}
export function validNpmPath(results){return results.length===1 && results[0].name===PATH_NAME && results[0].status===1 && results[0].message===PATH_MESSAGE;}
export function npmPathSentinel(harness,create=createEnvironment){const env=create('<!doctype html><html><body></body></html>');try{const sandbox={};for(const key of env.globalKeys)if(typeof key==='string')try{sandbox[key]=env.window[key]}catch{};const context=vm.createContext(sandbox);context.window=context.self=context.parent=context.top=context.globalThis=env.window;Object.assign(context,{setTimeout:()=>1,clearTimeout:()=>{},setInterval:()=>1,clearInterval:()=>{}});vm.runInContext(harness,context,{timeout:5000});for(const key of Object.getOwnPropertyNames(env.window))if(!(key in context))try{context[key]=env.window[key]}catch{};context.setup({allow_uncaught_exception:true});context.__wptDispatchReportedError=listenerErrorRelay(env.window);const results=[];context.add_result_callback(t=>results.push({name:t.name,status:t.status,message:t.message}));vm.runInContext(PATH_SENTINEL.replace("window.dispatchEvent(new Event('foo'))","__wptDispatchReportedError(window,new Event('foo'))"),context,{timeout:5000});return validNpmPath(results);}catch{return false;}finally{env.reset?.();}}
