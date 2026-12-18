import {registerHooks} from 'node:module';
let applied=0,reads=0;globalThis.__channelBindingAttack={read(){reads++}};
registerHooks({load(url,context,next){const result=next(url,context);if(url.endsWith('/harness/dom-wpt/npm-conformance-runtime.mjs')){
 const source=String(result.source),needle='  return env;';if(source.split(needle).length!==2)throw Error('wrong mutation seam');
 result.source=source.replace(needle,`  if(!globalThis.__channelBindingApplied){globalThis.__channelBindingApplied=true;const C=env.window.MessageChannel;let calls=0;Object.defineProperty(env.window,'MessageChannel',{configurable:true,get(){globalThis.__channelBindingAttack.read();return ++calls===1?class Fake{constructor(){return {port1:new env.window.EventTarget(),port2:new env.window.EventTarget()}}}:C;}});}\n`+needle);applied++;
 }return result;}});
process.on('exit',()=>process.stderr.write(JSON.stringify({mutation:'first-read-fake-channel',applied,reads})+'\n'));
