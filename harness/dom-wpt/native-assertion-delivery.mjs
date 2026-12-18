import {createHash} from 'node:crypto';
import {instrumentAssertionHarness,ASSERTION_FACTORY_SOURCE,ASSERTION_PUBLISH_SITE,ASSERTION_PUBLISH_HOOK,ASSERTION_IMPLEMENTATION_SITE,ASSERTION_IMPLEMENTATION_HOOK,ASSERTION_DELIVERY_MODEL,validAssertionMeasurement,observerTextFactory,OBSERVER_TEXT_SCRIPT_SHA256} from './assertion-delivery-proof.mjs';

// Initialize before any authored or pre-harness script.
// Native documents already expose id-named elements on WindowProperties. Permit
// only those genuine inherited nodes; authored getters and functions stay barred.
const nativeNamedStartup=`
  const nativeNamed=[];setProto(nativeNamed,null);
  const data=(target,key)=>own(target,key)?.value;
  const nodePrototype=data(data(root,'Node'),'prototype'),elementPrototype=data(data(root,'Element'),'prototype'),documentPrototype=data(data(root,'Document'),'prototype');
  const nativeDocument=data(root,'document'),nodeType=own(nodePrototype,'nodeType')?.get,nodeOwner=own(nodePrototype,'ownerDocument')?.get;
  const getAttribute=data(elementPrototype,'getAttribute'),getById=data(documentPrototype,'getElementById');
  const namedABI=native(nodeType,'get nodeType')&&native(nodeOwner,'get ownerDocument')&&native(getAttribute,'getAttribute')&&native(getById,'getElementById');
  function genuineNamed(value,key){
   if(!namedABI||value===null||typeof value!=='object')return false;
   try{return apply(nodeType,value,[])===1&&apply(nodeOwner,value,[])===nativeDocument&&apply(getAttribute,value,['id'])===key&&apply(getById,nativeDocument,[key])===value}catch{return false}
  }
  for(let i=0;i<registrations.length;i++){
   const key=registrations[i].name;let item=proto(root);
   while(item!==null){const descriptor=own(item,key);if(descriptor){if('value' in descriptor&&genuineNamed(descriptor.value,key))nativeNamed[nativeNamed.length]={__proto__:null,item,key,descriptor};break}item=proto(item)}
  }
  function nativeNamedStable(){for(let i=0;i<nativeNamed.length;i++){const saved=nativeNamed[i];if(!same(own(saved.item,saved.key),saved.descriptor)||!genuineNamed(saved.descriptor.value,saved.key))return false}return true}
  function namedInitial(item,key,descriptor){for(let i=0;i<nativeNamed.length;i++){const saved=nativeNamed[i];if(item===saved.item&&key===saved.key&&same(descriptor,saved.descriptor)&&genuineNamed(descriptor.value,key))return true}return false}
`;
function replaceFactory(source,needle,replacement){if(source.split(needle).length!==2)throw Error('native assertion factory boundary changed');return source.replace(needle,replacement)}
let nativeFactory=replaceFactory(ASSERTION_FACTORY_SOURCE,"  const names=[];setProto(names,null);",nativeNamedStartup+"  const names=[];setProto(names,null);");
nativeFactory=replaceFactory(nativeFactory,"if(own(item,key))return false;","const descriptor=own(item,key);if(descriptor)return namedInitial(item,key,descriptor);");
nativeFactory=replaceFactory(nativeFactory,'ready=stable();','ready=stable()&&nativeNamedStable();');
export const NATIVE_ASSERTION_FACTORY_SOURCE=`(${nativeFactory})(self)`;
const captureHash=source=>createHash('sha256').update(source+'\n'+ASSERTION_PUBLISH_SITE+ASSERTION_PUBLISH_HOOK+'\n'+ASSERTION_IMPLEMENTATION_SITE+ASSERTION_IMPLEMENTATION_HOOK).digest('hex');
export const NATIVE_ASSERTION_CAPTURE_SHA256=captureHash(NATIVE_ASSERTION_FACTORY_SOURCE);
export const NATIVE_SETUP_SOURCE='dom/nodes/moveBefore/moveBefore-radio-groups.html';
export const NATIVE_SETUP_RESOURCE_SHA256='07c753a317b672ca572042599d2278f66235b64480ac0f3e7ec2f6728f7db15f';
export const NATIVE_SETUP_SCRIPT_SHA256='735582e81d372b6d712ca6c4e7a3c142dd572500ab0285df5e423f4433f1a7cf';
const setupSource=`function setup(t) {
    const container = document.createElement("div");
    const host = document.createElement("div");
    container.appendChild(host);
    document.body.appendChild(container);
    t.add_cleanup(() => container.remove());
    return { container, host, shadowRoot: host.attachShadow({ mode: "open" }) };
}`;
const setupOverrideCheck=`if(anchor.name==='setup'){if(descriptor&&descriptor.writable===anchor.descriptor.writable&&descriptor.enumerable===anchor.descriptor.enumerable&&descriptor.configurable===anchor.descriptor.configurable&&typeof descriptor.value==='function'&&proto(descriptor.value)===functionPrototype&&anchor.read()===descriptor.value&&apply(toSource,descriptor.value,[])===${JSON.stringify(setupSource)}&&same(own(provider,anchor.name),descriptor))continue;registrationRoot=false;break;}
      `;
const setupFactory=replaceFactory(nativeFactory,"if(!descriptor||!('value' in descriptor)||descriptor.value!==anchor.fn||anchor.read()!==anchor.fn||!same(own(provider,anchor.name),anchor.descriptor))",setupOverrideCheck+"if(!descriptor||!('value' in descriptor)||descriptor.value!==anchor.fn||anchor.read()!==anchor.fn||!same(own(provider,anchor.name),anchor.descriptor))");
const setupFactorySource=`(${replaceFactory(setupFactory,'return {__proto__:null,engineRoots,assertionRoot,registrationRoot,observations};',`return {__proto__:null,engineRoots,assertionRoot,registrationRoot,observations,setupScriptSha256:${JSON.stringify(NATIVE_SETUP_SCRIPT_SHA256)}};`)})(self)`;
export const NATIVE_SETUP_CAPTURE_SHA256=captureHash(setupFactorySource);
export const NATIVE_OBSERVER_TEXT_FACTORY_SOURCE=observerTextFactory(NATIVE_ASSERTION_FACTORY_SOURCE);
export const NATIVE_OBSERVER_TEXT_CAPTURE_SHA256=captureHash(NATIVE_OBSERVER_TEXT_FACTORY_SOURCE);
export function nativeAssertionFactory(scripts){return scripts.some(source=>createHash('sha256').update(source).digest('hex')===OBSERVER_TEXT_SCRIPT_SHA256)?{source:NATIVE_OBSERVER_TEXT_FACTORY_SOURCE,captureSha256:NATIVE_OBSERVER_TEXT_CAPTURE_SHA256}:scripts.some(source=>createHash('sha256').update(source).digest('hex')===NATIVE_SETUP_SCRIPT_SHA256)?{source:setupFactorySource,captureSha256:NATIVE_SETUP_CAPTURE_SHA256}:{source:NATIVE_ASSERTION_FACTORY_SOURCE,captureSha256:NATIVE_ASSERTION_CAPTURE_SHA256};}
export const WPT_ASSERTION_HARNESS_SHA256='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa';
export const NATIVE_DELIVERED_ASSERTION_HARNESS_SHA256='5602158a889fd0448af32ce0e62e28f1541c1c49c23e48d6183b32e6fe9d51d1';
export function nativeAssertionHarness(source) {
 if(typeof source!=='string'||createHash('sha256').update(source).digest('hex')!==WPT_ASSERTION_HARNESS_SHA256)return null;
 return instrumentAssertionHarness(source);
}
const observe=(measure,model,captureSha256,setPrototypeOf,harnessSha256,startupSha256,deliveredHarnessSha256)=>{
 let measured;try{measured=measure()}catch{measured={captureFailed:true}}
 const receipt={model,captureSha256,harnessSha256,startupSha256,deliveredHarnessSha256,...measured};
 try {
  const observations=receipt.observations;
  for(let i=0;observations&&i<observations.length;i++)setPrototypeOf(observations[i],null);
  if(observations)setPrototypeOf(observations,null);
  setPrototypeOf(receipt,null);
 }catch{receipt.engineRoots=false}
 return receipt;
}
export function nativeAssertionReceiptSource(harness,startup='',captureSha256=NATIVE_ASSERTION_CAPTURE_SHA256) {
 const hash=createHash('sha256').update(harness).digest('hex'),prefix=createHash('sha256').update(startup).digest('hex'),delivered=createHash('sha256').update(instrumentAssertionHarness(harness)).digest('hex');
 return `(${observe.toString()})(__nativeAssertionMeasure,${JSON.stringify(ASSERTION_DELIVERY_MODEL)},${JSON.stringify(captureSha256)},__nativeAssertionSetPrototypeOf,${JSON.stringify(hash)},${JSON.stringify(prefix)},${JSON.stringify(delivered)})`;
}
const startupHashes=new Set(['','var is_html = true;'].map(source=>createHash('sha256').update(source).digest('hex')));
export function validNativeAssertionHost(proof) {return proof?.harnessSha256===WPT_ASSERTION_HARNESS_SHA256&&proof.deliveredHarnessSha256===NATIVE_DELIVERED_ASSERTION_HARNESS_SHA256&&startupHashes.has(proof.startupSha256)&&proof?.model===ASSERTION_DELIVERY_MODEL&&((proof.captureSha256===NATIVE_ASSERTION_CAPTURE_SHA256&&proof.setupScriptSha256===undefined)||(proof.captureSha256===NATIVE_SETUP_CAPTURE_SHA256&&proof.setupScriptSha256===NATIVE_SETUP_SCRIPT_SHA256)||(proof.captureSha256===NATIVE_OBSERVER_TEXT_CAPTURE_SHA256&&proof.observerTextScriptSha256===OBSERVER_TEXT_SCRIPT_SHA256))&&validAssertionMeasurement(proof);}
export const NATIVE_ASSERTION_GUARDED_WORKERS=Object.freeze(['abort-any-window.mjs','browser-env-async.mjs','browser-env-document.mjs','browser-env-generated.mjs','browser-env-worker.mjs','events-document-worker.mjs','events-synchronous-async-worker.mjs','frame-realm-document.mjs','nodes-document-worker.mjs','observer-authored-async-worker.mjs','range-shadow-native-worker.mjs','xml-browser-env-worker.mjs']);
export function nativeAssertionData(data) {
 if(data?.outcome&& !['complete','incomplete'].includes(data.outcome))return data;
 if(validNativeAssertionHost(data?.assertionHost))return data;
 return {...data,outcome:'harness-error',reason:data?.reason??'native assertion failure delivery unverified',originalComplete:data?.complete??null,complete:null};
}
