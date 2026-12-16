import {createHash} from 'node:crypto';
import {instrumentAssertionHarness,ASSERTION_FACTORY_SOURCE,ASSERTION_CAPTURE_SHA256,ASSERTION_DELIVERY_MODEL,validAssertionDelivery} from './assertion-delivery-proof.mjs';

// Initialize before any authored or pre-harness script.
export const NATIVE_ASSERTION_FACTORY_SOURCE=`(${ASSERTION_FACTORY_SOURCE})(self)`;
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
export function nativeAssertionReceiptSource(harness,startup='') {
 const hash=createHash('sha256').update(harness).digest('hex'),prefix=createHash('sha256').update(startup).digest('hex'),delivered=createHash('sha256').update(instrumentAssertionHarness(harness)).digest('hex');
 return `(${observe.toString()})(__nativeAssertionMeasure,${JSON.stringify(ASSERTION_DELIVERY_MODEL)},${JSON.stringify(ASSERTION_CAPTURE_SHA256)},__nativeAssertionSetPrototypeOf,${JSON.stringify(hash)},${JSON.stringify(prefix)},${JSON.stringify(delivered)})`;
}
const startupHashes=new Set(['','var is_html = true;'].map(source=>createHash('sha256').update(source).digest('hex')));
export function validNativeAssertionHost(proof) {return proof?.harnessSha256===WPT_ASSERTION_HARNESS_SHA256&&proof.deliveredHarnessSha256===NATIVE_DELIVERED_ASSERTION_HARNESS_SHA256&&startupHashes.has(proof.startupSha256)&&validAssertionDelivery(proof);}
export const NATIVE_ASSERTION_GUARDED_WORKERS=Object.freeze(['abort-any-window.mjs','browser-env-async.mjs','browser-env-document.mjs','browser-env-generated.mjs','browser-env-worker.mjs','events-document-worker.mjs','events-synchronous-async-worker.mjs','frame-realm-document.mjs','nodes-document-worker.mjs','observer-authored-async-worker.mjs','range-shadow-native-worker.mjs','xml-browser-env-worker.mjs']);
export function nativeAssertionData(data) {
 if(data?.outcome&& !['complete','incomplete'].includes(data.outcome))return data;
 if(validNativeAssertionHost(data?.assertionHost))return data;
 return {...data,outcome:'harness-error',reason:data?.reason??'native assertion failure delivery unverified',originalComplete:data?.complete??null,complete:null};
}
