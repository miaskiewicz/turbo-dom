// Exact fixtures use the runtime's real, single-use JavaScript global Window.
import vm from 'node:vm';
import {createHash} from 'node:crypto';
import {createEnvironment,Node,readDocumentNodeConstructor} from './npm-conformance-runtime.mjs';
import {withOwnedGlobalWindow} from '../../src/runtime/owned-global-window.mjs';
import {Event,EventTarget,originalEventTargetOperations,isWindowEventTarget,eventCreationWindow,readWindowCurrentEvent} from '../../src/runtime/events.mjs';
import {documentConformance} from '../../src/runtime/conformance.mjs';
import {runtimeEventBrandError} from './runtime-event-error-proof.mjs';
import {snapshotResources} from './resource-snapshot.mjs';
import {createHarnessTimeoutOwner} from './harness-timeout-owner.mjs';
import {CLASSIC_ASSERTION_SCRIPT} from './npm-classic-assertion-proof.mjs';
import {OWNED_GLOBAL_MODEL,OWNED_GLOBAL_SOURCES,validOwnedGlobalResources,validOwnedGlobalAssertions} from './npm-owned-global-host.mjs';
const host=globalThis,apply=Reflect.apply,own=Object.getOwnPropertyDescriptor,prototypeOf=Object.getPrototypeOf,ownKeys=Reflect.ownKeys,same=Object.is,assign=Object.assign,hasOwn=Object.hasOwn;
const toSource=Function.prototype.toString,MapCtor=Map,mapSet=Map.prototype.set,mapGet=Map.prototype.get,mapHas=Map.prototype.has;
const stringify=JSON.stringify,write=process.stdout.write.bind(process.stdout),exit=process.exit.bind(process),NativeTypeError=TypeError,NativeArray=Array,NativeFunction=Function,NativePromise=Promise,schedule=setTimeout,cancel=clearTimeout;
const run=vm.runInThisContext,operations=originalEventTargetOperations(),targetGetter=own(Event.prototype,'target').get,path=Event.prototype.composedPath;
const digest=value=>createHash('sha256').update(value).digest('hex');
const [root,file,expectedArg]=process.argv.slice(2);
let lease,timers,deadline,canonicalWindow,globalBefore,environment,ownershipProbe,reportOperation,resources,complete=null,results=[],hostRows=[],executedSourceSha256;
function healthy(env) {
  const error=runtimeEventBrandError(env.window),prototype=prototypeOf(host),window=env.window;
  const target=new EventTarget,order=[];
  apply(operations.add,target,['__owned_policy',()=>order.push('bubble')]);apply(operations.add,target,['__owned_policy',()=>order.push('capture'),true]);apply(operations.dispatch,target,[new Event('__owned_policy')]);
  return host.window===host&&host.self===host&&host.parent===host&&host.top===host&&host.globalThis===host&&stringify(order)===stringify(documentConformance(env.document)==='spec'?['capture','bubble']:['bubble','capture'])&&eventCreationWindow(target)===host&&window===host&&run('this')===host&&NativeFunction('return this')()===host&&window.document===env.document&&env.document.defaultView===host&&isWindowEventTarget(host)&&
    host.EventTarget===EventTarget&&host.Node===readDocumentNodeConstructor(env.document)&&host.Event===Event&&host.Window===canonicalWindow&&own(prototype,'constructor')?.value===canonicalWindow&&prototypeOf(canonicalWindow)===EventTarget&&prototype===host.Window.prototype&&prototypeOf(prototype)===EventTarget.prototype&&
    prototypeOf(Node.prototype)===EventTarget.prototype&&own(EventTarget.prototype,'constructor')?.value===EventTarget&&
    host.addEventListener===operations.add&&host.removeEventListener===operations.remove&&host.dispatchEvent===operations.dispatch&&
    own(EventTarget.prototype,'addEventListener')?.value===operations.add&&own(EventTarget.prototype,'removeEventListener')?.value===operations.remove&&own(EventTarget.prototype,'dispatchEvent')?.value===operations.dispatch&&
    host.TypeError===NativeTypeError&&host.Array===NativeArray&&host.Function===NativeFunction&&prototypeOf(error)===NativeTypeError.prototype&&eventCreationWindow(new EventTarget)===host;
}
function captureGlobal() {
  const keys=ownKeys(host),descriptors=new MapCtor();
  for(const key of keys){const raw=own(host,key),copy={__proto__:null};for(const field of ownKeys(raw))copy[field]=raw[field];apply(mapSet,descriptors,[key,copy]);}
  return {keys,descriptors,prototype:prototypeOf(host)};
}
function descriptorEquals(left,right) {
  if(!left||!right)return false;
  const fields=ownKeys(left);if(fields.length!==ownKeys(right).length)return false;
  for(const field of fields)if(!same(left[field],right[field]))return false;
  return true;
}
function terminalRemainder(entry) {
  const declaration=entry?.terminalDeclaration;
  if(!declaration||!globalBefore||prototypeOf(host)!==globalBefore.prototype)return false;
  const keys=ownKeys(host);if(keys.length!==globalBefore.keys.length+1)return false;
  for(const key of globalBefore.keys)if(!descriptorEquals(own(host,key),apply(mapGet,globalBefore.descriptors,[key])))return false;
  for(const key of keys)if(!apply(mapHas,globalBefore.descriptors,[key])&&key!==declaration.name)return false;
  const descriptor=own(host,declaration.name);
  return !!descriptor&&hasOwn(descriptor,'value')&&descriptor.configurable===false&&descriptor.enumerable===true&&descriptor.writable===true&&typeof descriptor.value==='function'&&prototypeOf(descriptor.value)===NativeFunction.prototype&&digest(apply(toSource,descriptor.value,[]))===declaration.sourceSha256;
}
function eventAuthorityRevoked() {
  const view=own(environment.document,'defaultView');
  if(isWindowEventTarget(host)||eventCreationWindow(ownershipProbe)!==undefined||!view||!hasOwn(view,'value')||view.value!==null)return false;
  for(const probe of [()=>readWindowCurrentEvent(host),()=>apply(operations.add,host,['__closed_owned_probe',()=>{}]),()=>apply(reportOperation,host,['closed-owned-report'])]){
    try{probe();return false;}catch(error){if(prototypeOf(error)!==NativeTypeError.prototype)return false;}
  }
  return true;
}
let output;
try {
  if(!Object.hasOwn(OWNED_GLOBAL_SOURCES,file))throw Error('unreviewed owned-global fixture');
  const snapshot=snapshotResources(root,file,JSON.parse(expectedArg));resources=snapshot.observed;
  if(!validOwnedGlobalResources(file,resources))throw Error('owned-global resource closure changed');
  if(digest(Function.prototype.toString.call(run))!=='e0a40e743d1b2edf83830a89363050d4ea89c9d14031798645fd534af0443914')throw Error('owned-global execution provider changed');
  const source=snapshot.frozen.get('/'+file).toString('utf8'),harness=snapshot.frozen.get('/resources/testharness.js').toString('utf8');
  const scripts=file.endsWith('.js')?[source]:[...source.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)].filter(([,attrs])=>!/\bsrc\s*=/i.test(attrs)).map(([,attrs,script])=>script);
  if(scripts.length!==1||digest(scripts[0])!==OWNED_GLOBAL_SOURCES[file].scriptSha256)throw Error('owned-global executed script changed');
  const entry=OWNED_GLOBAL_SOURCES[file];
  globalBefore=captureGlobal();
  if(entry.terminalDeclaration&&own(host,entry.terminalDeclaration.name)!==undefined)throw Error('owned-global terminal declaration already exists');
  lease=withOwnedGlobalWindow(()=>createEnvironment(file.endsWith('.js')?'<!doctype html><body></body>':source));
  const env=lease.environment;environment=env;canonicalWindow=env.window.Window;ownershipProbe=new EventTarget;reportOperation=env.window.reportError;
  if(!healthy(env))throw Error('owned-global private identity failed');
  const foreign=vm.runInNewContext('new TypeError("owned-global-foreign")');
  if(foreign instanceof NativeTypeError)throw Error('owned-global foreign error realm failed');
  timers=createHarnessTimeoutOwner();host.setTimeout=timers.setTimeout;host.clearTimeout=timers.clearTimeout;
  timers.capture(()=>run(harness,{filename:'testharness.js',timeout:5000}));
  host.setup({explicit_done:true,output:false,allow_uncaught_exception:true});
  host.add_result_callback(test=>results.push({name:test.name,status:test.status,message:test.message}));
  let finish;const completion=new NativePromise(resolve=>{finish=resolve;});
  host.add_completion_callback((_,status)=>{complete={status:status.status,message:status.message};finish();});
  run(scripts[0],{filename:file,timeout:5000});executedSourceSha256=digest(scripts[0]);
  if(!healthy(env))throw Error('owned-global public identities changed');
  if(stringify(results.map(row=>row.name))!==stringify(OWNED_GLOBAL_SOURCES[file].names))throw Error('owned-global original subtest inventory changed');
  const before=results.length;
  host.__ownedForeignError=foreign;
  host.__ownedEventWitness=(event,target)=>{try {const active=apply(path,event,[]);return apply(targetGetter,event,[])===target&&active.length===1&&active[0]===target;}catch{return false;}};
  run(CLASSIC_ASSERTION_SCRIPT+`
test(()=>assert_throws_js(TypeError,()=>{throw __ownedForeignError}),'__owned_global_foreign__');
test(function(){var target=new EventTarget;target.addEventListener('__owned_listener',this.step_func(function(event){assert_true(__ownedEventWitness(event,target));assert_unreached('owned listener proof');}));target.dispatchEvent(new Event('__owned_listener'));},'__owned_global_listener__');`,{filename:'owned-global-assertion-proof.js',timeout:5000});
  hostRows=results.splice(before);
  if(!validOwnedGlobalAssertions(hostRows))throw Error('owned-global assertion delivery proof failed');
  if(!healthy(env))throw Error('owned-global final identities changed');
  let loadSeen=0;
  const load=new Event('load'),loaded=event=>{const active=apply(path,event,[]);if(event===load&&apply(targetGetter,event,[])===host&&active.length===1&&active[0]===host&&event.isTrusted===false)loadSeen++;};
  apply(operations.add,host,['load',loaded]);
  try{host.done();host.dispatchEvent(load);}finally{apply(operations.remove,host,['load',loaded]);}
  if(loadSeen!==1)throw Error('owned-global synthetic load delivery failed');
  await NativePromise.race([completion,new NativePromise(resolve=>{deadline=schedule(resolve,1000);})]);
  if(complete?.status!==0)throw Error('owned-global harness did not complete');
  output={file,domConformance:documentConformance(env.document),resources,executedSourceSha256,results,complete,outputSuppressed:true,windowHost:{__proto__:null,model:OWNED_GLOBAL_MODEL,scope:'provisional',windowIsActualGlobal:true,privateWindowBrand:true,intrinsics:'node-main-unaltered',methodIdentity:'original-eventtarget-operations',dedicatedIsolate:true,load:'synthetic-untrusted-after-scripts',nodePrototype:'unchanged',runtimePolicy:documentConformance(env.document),assertionResults:hostRows}};
} catch(error) {
  output={file,outcome:'harness-error',reason:String(error?.message??error),resources,executedSourceSha256,results,hostAssertionResults:hostRows,complete:null,observedComplete:complete};
} finally {
  if(deadline!==undefined)cancel(deadline);
  timers?.complete();
  try {
    lease?.close();
    if(output?.windowHost){if(OWNED_GLOBAL_SOURCES[file]?.terminalDeclaration)throw Error('owned-global terminal declaration missing');output.windowHost.cleanup='restored';}
  } catch(error) {
    const entry=OWNED_GLOBAL_SOURCES[file],message=String(error?.message??error);
    if(output?.windowHost&&!output.outcome&&prototypeOf(error)===NativeTypeError.prototype&&message==='Owned global Window cleanup failed'&&terminalRemainder(entry)&&eventAuthorityRevoked()){
      assign(output.windowHost,{cleanup:'terminal-process-disposal',cleanupError:message,privateEventAndReportAuthorityRevoked:true,remainingGlobal:entry.terminalDeclaration.name,remainingGlobalSourceSha256:entry.terminalDeclaration.sourceSha256});
    }else output={...output,outcome:'harness-error',reason:'owned-global cleanup: '+message,observedComplete:complete,complete:null};
  }
}
write(stringify(output),()=>exit(0));
