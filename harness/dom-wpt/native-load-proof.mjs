import {createHash} from 'node:crypto';
import {CLASSIC_ASSERTION_SCRIPT} from './npm-classic-assertion-proof.mjs';
import {splitNativeClassicAssertions,validNativeClassicAssertion,NATIVE_CLASSIC_ASSERTION_MODEL,NATIVE_CLASSIC_ASSERTION_SHA256} from './native-classic-assertion-proof.mjs';
export const NATIVE_LOAD_MODEL='captured-native-load-event-v1';
const prefix=`
    const __loadGlobal=globalThis,__loadApply=Reflect.apply,__loadOwn=Object.getOwnPropertyDescriptor;
    const __loadEventConstructor=Event,__loadAdd=addEventListener,__loadRemove=removeEventListener,__loadDispatch=dispatchEvent;
    const __loadPrototype=Event.prototype,__loadTarget=__loadOwn(__loadPrototype,'target')?.get,__loadType=__loadOwn(__loadPrototype,'type')?.get,__loadStamp=__loadOwn(__loadPrototype,'timeStamp')?.get,__loadPath=__loadPrototype.composedPath;
    const __loadStringify=JSON.stringify,__loadFinite=Number.isFinite,__loadEval=eval;
    if([__loadEventConstructor,__loadAdd,__loadRemove,__loadDispatch,__loadTarget,__loadType,__loadStamp,__loadPath].some(value=>typeof value!=='function'))return __loadStringify({outcome:'harness-error',reason:'native load event ABI unavailable',results:[],complete:null});
    let __loadEvent=null,__loadSeen=0,__loadTargetOK=false,__loadTypeOK=false,__loadPathOK=false,__loadStampOK=false,__loadFailed=false;
    const __loadObserve=event=>{
      if(event!==__loadEvent)return;
      __loadSeen++;
      try {
        __loadTargetOK=__loadApply(__loadTarget,event,[])===__loadGlobal;
        __loadTypeOK=__loadApply(__loadType,event,[])==='load';
        const path=__loadApply(__loadPath,event,[]);__loadPathOK=path.length===1&&path[0]===__loadGlobal;
        __loadStampOK=__loadFinite(__loadApply(__loadStamp,event,[]));
      } catch {__loadFailed=true;}
    };
    __loadApply(__loadAdd,__loadGlobal,['load',__loadObserve]);
`;
const dispatch=`
    __loadEvent=new __loadEventConstructor('load');
    try {__loadApply(__loadDispatch,__loadGlobal,[__loadEvent]);}catch{__loadFailed=true;}
    __loadApply(__loadRemove,__loadGlobal,['load',__loadObserve]);
    (0,__loadEval)(${JSON.stringify(CLASSIC_ASSERTION_SCRIPT)});
`;
export const NATIVE_LOAD_SOURCE_SHA256=createHash('sha256').update(prefix+dispatch).digest('hex');
function replaceHost(source,needle,value) {
  if(source.split(needle).length!==2)throw Error('native load host source boundary changed');
  return source.replace(needle,value);
}
export function verifiedNativeLoadProbe(source,scripts) {
  if(scripts.some(script=>script.includes('__npm_classic_')||script.includes('__loadObserve')))throw Error('authored source conflicts with reserved host proof namespace');
  let delivered=replaceHost(source,'(async()=>{\n','(async()=>{\n'+prefix);
  delivered=replaceHost(delivered,"dispatchEvent(new Event('load'));",dispatch);
  return replaceHost(delivered,'return __nativeAssertionStringify({__proto__:null,results:__wptResults,complete:__wptComplete',`return __loadStringify({__proto__:null,nativeLoadProof:{__proto__:null,model:${JSON.stringify(NATIVE_LOAD_MODEL)},sourceSha256:${JSON.stringify(NATIVE_LOAD_SOURCE_SHA256)},observed:__loadSeen,targetWindow:__loadTargetOK,typeLoad:__loadTypeOK,inFlightWindowPath:__loadPathOK,finiteTimeStamp:__loadStampOK,failed:__loadFailed},results:__wptResults,complete:__wptComplete`);
}
export function validNativeLoadObservation(proof) {
  return proof?.model===NATIVE_LOAD_MODEL&&proof.sourceSha256===NATIVE_LOAD_SOURCE_SHA256&&proof.observed===1&&proof.targetWindow===true&&proof.typeLoad===true&&proof.inFlightWindowPath===true&&proof.finiteTimeStamp===true&&proof.failed===false;
}
export function nativeLoadData(data) {
  const {nativeLoadAssertions:ignored,...observed}=data;
  const split=splitNativeClassicAssertions(data.results);
  const host={assertion:NATIVE_CLASSIC_ASSERTION_MODEL,assertionSourceSha256:NATIVE_CLASSIC_ASSERTION_SHA256,assertionResults:split.assertions};
  if(!validNativeLoadObservation(data.nativeLoadProof)||!split.valid)return {...observed,outcome:'harness-error',reason:data.reason??'native load or assertion delivery unverified',results:split.fixture,hostAssertionResults:split.assertions,originalComplete:data.originalComplete??data.complete??null,complete:null};
  return {...observed,results:split.fixture,nativeLoadAssertions:host};
}
export function validNativeLoadData(data) {return validNativeLoadObservation(data?.nativeLoadProof)&&validNativeClassicAssertion(data?.nativeLoadAssertions);}
