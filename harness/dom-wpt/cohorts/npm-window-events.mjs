import {NEXT50_EVENT_SOURCES,validNext50EventHost} from '../next50-events.mjs';
import {validExactVmAssertionEvidence} from '../npm-exact-vm-assertion-guard.mjs';
import {validCanceledAssertionEvidence} from '../canceled-assertion-guard.mjs';
import {validTakeRecordsAssertionEvidence} from '../takerecords-assertion-guard.mjs';
import {validPassiveAssertionEvidence} from '../passive-assertion-guard.mjs';
import {validXmlAssertionEvidence,SVG_XML_ASSERTION_SOURCES} from '../npm-xml-assertion-guard.mjs';
import {OWNED_GLOBAL_SOURCES,validOwnedGlobalEvidence} from '../npm-owned-global-host.mjs';
import {XML_NODE_MAIN_MODEL,validXmlNodeMainEvidence} from '../npm-xml-node-main.mjs';
import {NODE_SAME_REALM_SOURCES} from '../node-same-realm-program.mjs';
import {validNodeMainEvidence} from '../npm-node-same-realm.mjs';
import {ErrorEvent as RuntimeErrorEvent} from '../../../src/runtime/error-reporting.mjs';
import {Event as RuntimeEvent,isEventTarget,eventCreationWindow,eventWindowOwnsDocument} from '../../../src/runtime/events.mjs';
import {Document as RuntimeDocument} from '../../../src/runtime/dom.mjs';
import {SAME_REALM_COLLECTION_SOURCES,validCollectionNodeEvidence} from '../npm-collection-same-realm.mjs';
import {SAME_REALM_TREEWALKER_SOURCES,validTreeWalkerNodeEvidence} from '../npm-treewalker-same-realm.mjs';
import {validTokenListNodeEvidence} from '../npm-tokenlist-same-realm.mjs';
import {expectsGeneratedVm,validGeneratedVm} from '../npm-generated-host.mjs';
import {expectsAuthoredVm,validAuthoredVm} from '../npm-authored-host.mjs';
import { SAME_REALM_OBSERVABLE_SOURCES, validObservableEvidence } from '../npm-observable-same-realm.mjs';
import { SAME_REALM_EVENT_SOURCES, SAME_REALM_CUSTOM_PROOF, validSameRealmEvidence } from '../npm-event-same-realm.mjs';
import { FORM_DATA_HOST_SOURCE, validFormDataHostEvidence } from '../form-data-host-proof.mjs';
import {titleFor,validTitleEvidence} from '../generated-title-proof.mjs';
import {CREATEDOC_GENERATION_SOURCE, validCreatedocEvidence} from '../createdocument-generation-proof.mjs';
import {DOCTYPE_GENERATION_SOURCE,validDoctypeEvidence} from '../doctype-generation-proof.mjs';
import {FEATURE_GENERATION_SOURCE,validFeatureEvidence} from '../feature-generation-proof.mjs';
import { COLLECTION_ITERABLE_SOURCE, validCollectionEvidence } from '../collection-iteration-proof.mjs';
import {TOKENLIST_ITERATION_SOURCE,validTokenListEvidence} from '../tokenlist-iteration-proof.mjs';
import {OBSERVABLE_MAP_SOURCE,OBSERVABLE_MAP_GUARD} from '../observable-map-guard.mjs';
import {OBSERVABLE_PASSIVE_SOURCE,OBSERVABLE_PASSIVE_GUARD} from '../observable-passive-guard.mjs';
import { NODELIST_ITERABLE_SOURCE, validNodeListEvidence } from '../nodelist-iteration-proof.mjs';
import { XML_CLONE_SOURCE, XML_CLONE_MODEL, validNativeXmlCloneEvidence } from './npm-xml-clone.mjs';
import { HISTORICAL_PROOF_MODEL } from '../historical-mutation-proof.mjs';
import { SIGNAL_GUARD_SOURCE,SIGNAL_GUARD } from '../signal-listener-guard.mjs';
import { THIS_SOURCE,THIS_GUARD } from '../npm-listener-this-guard.mjs';

import { CAPTURE_SOURCE,CAPTURE_GUARD } from '../capture-listener-guard.mjs';
import { CANCEL_SOURCE,CANCEL_GUARD } from '../cancel-bubble-guard.mjs';
import { PRESTOP_SOURCES, PRESTOP_MODEL } from '../prestopped-sentinel.mjs';
import { CONSTRUCTIBLE_SOURCE, CONSTRUCTIBLE_GUARD } from '../constructible-listener-guard.mjs';
import { LEGACY_ACTIVATION_SOURCE } from '../legacy-activation-sentinel.mjs';
import { heldListener } from '../listener-held.mjs';
import { CLASSLIST_SOURCE, CLASSLIST_MODEL } from '../classlist-observer-proof.mjs';
import { WINDOW_ERROR_SOURCE, WINDOW_ERROR_MODEL } from '../window-error-guard.mjs';
import { NPM_TAGNAME, TAGNAME_MODEL } from './npm-tagname.mjs';
import { WINDOW_PATH_MODEL } from '../window-path-guard.mjs';
import { ABORT_PROOF_SOURCES, ABORT_PROOF_MODEL } from '../abort-listener-proof.mjs';
import { DETACHED_SOURCE, DETACHED_MODEL } from '../detached-activation-guard.mjs';
import { INIT_GUARD_SOURCES, INIT_WHILE_SOURCE } from './init-event-sentinel.mjs';
import { NPM_OBSERVER_ASYNC, validObserverEvidence } from '../observer-npm-evidence.mjs';
// A real npm Window is exposed to reviewed event fixtures inside a separate VM
// global. This host is provisional: top-level `this` is not that Window.
import { NPM_XML_CASES, XML_CONTAINS_SOURCE, XML_PARSER_SHA256, XML_DEPENDENCY_SHA256 } from './npm-xml.mjs';
import { DOMCONTENT_SOURCE } from './events-synchronous-async.mjs';
export const INIT_EVENT_SOURCE = 'dom/events/Event-initEvent.html';
export const NAMED_SELECTOR_SOURCES = Object.freeze({
  'dom/nodes/querySelector-empty-id.html':Object.freeze({id:'root',hash:'38cdd8e2090ffcb67f89c605ac56b68ebae810a1e65d861b4b28ef761db90ff4',names:Object.freeze(['querySelector attribute matching empty id'])}),
  'dom/nodes/querySelector-id-nth-child.html':Object.freeze({id:'target',hash:'b6a580f97d930bbf601b6c80ff194ea4ad3960565f058e1d2b950f82c4026b46',names:Object.freeze(['querySelector matching #id + constant nth-child()','querySelectorAll matching #id + constant nth-child()'])}),
});
export const NAMED_SELECTOR_PROOF = 'named-selector-assertion-v1';
export const EVENT_WINDOW_BLOBS = Object.freeze({
  'dom/nodes/moveBefore/moveBefore-dir.html':'d5dde1db6083d1c13994fe18021f1eb58bc816f032e67a9588a32de4e55d471a',
  ...Object.fromEntries(Object.entries(NAMED_SELECTOR_SOURCES).map(([file,v])=>[file,v.hash])),
  'dom/nodes/moveBefore/moveBefore-lang.html':'462f134566092d3dc599965c85fcc01c033f36935bd1b339b8afb042b094558e',
  'dom/historical-mutation-events.html':'4cfe12b5d7c145797869312f95b2aeed89a9a172740a35219d757c124056fb93',
  [INIT_EVENT_SOURCE]:'053c70ec17a994c038eb91f11952258a9198aa823fd9af0b439aad3b457287c2',
  [INIT_WHILE_SOURCE]:'e7632d0f6684b38aadbfde9591d48618eab05e68cddfd64498ecd4c436899542',
  [DOMCONTENT_SOURCE]:'eab3c16fe04011aab013c4454f80bd56b7117e4d6e01c3b182dd18a2386b0bbf',
  'dom/events/Event-stopImmediatePropagation.html':'ac5c519602c7ce47d2827c2a06d448c934e73daf3af807287b471782df371bff',
  'dom/events/window-composed-path.html':'7c3e2ffb7330aa1dc73808cedcbfbbf39853d80906f84785dcc1d64a3ad2c734',
  'dom/events/Event-dispatch-order-at-target.html':'bd71385b4ba37db435e2abd4dfb2a1f63824e63ccba3e08d010abc812eb47e68',
  'dom/events/Event-subclasses-constructors.html':'a8f6483d991ba5e6cefef9e7a3e599d04c4855a8ba93633992e83c4ac2ae7e98',
  'dom/events/non-cancelable-when-passive/synthetic-events-cancelable.html':'3f352f06442c0b58b95bf2dcfe856d8fbeda2f45d7b9dc8a107f0b390067afc9',
  'dom/events/event-global-replaceable.html':'0777d7f303939ad0d658cc23af93e2d6268559bbae7b796354722e61eb620bf7',
  'dom/events/EventTarget-window-constructor.html':'174831ca7588de119336348f92b82f1358543d2cad100d2ecfcf08ee2855e17f',
  'dom/events/CustomEvent.html':'4aaf8d6fdedafb2522239727d463734e0053546f858dd346c643ef83936d7bf5',
  'dom/events/EventTarget-add-listener-platform-object.html':'154c5d4765e20ed038833b12a3edacecfbd118343d1f6f2d5f7b3daa7a2b6efe',
  'dom/events/window-event-restored-after-throwing-onerror.html':'30bf27ef66f64e8a518abb41e192a60ea83e3b2f05cb7674e625b3254a8859eb',
  'dom/events/EventListener-handleEvent-not-callable-after-caught-exception.html':'3a6a644cff8bc37f6d7d7cb4d5eaaa96775707dbd0f46533010727904139528d',
  'dom/events/Event-dispatch-throwing.html':'3dfd628b864a8d187819b8e3bb62a5c65d6d617af7478eecd449b64034a4eb7f',
  'dom/interface-objects.html':'2b52960303d690575a6ba5c9305cdc1b5344ecd6a5ca4bbc80a8f74e1c26aff8',
  'dom/window-extends-event-target.html':'01ca793370c6ab64a875d3e3408b16fa96c2a264a2eb6bf2b37b8fe3104bd849',
  'dom/events/Event-dispatch-bubble-canceled.html':'afa7b61cd7cc2ebd6dea7ae6c0412006bab1665ae1b1c21298e543a1430af193',
  'dom/events/Event-dispatch-bubbles-false.html':'f4a5214354110d1618aa10935c0f8449439ee5f22dd5bb840b9e2c9dba207682',
  'dom/events/Event-dispatch-bubbles-true.html':'5b5dd38907cb8edda62a2c4ec909009c9648e6fd586a5ebc4e5fadc24ca400eb',
  'dom/events/Event-dispatch-handlers-changed.html':'e82c9bfe361197b9f5133be216ede190e2f7b54c09c804529251d06ea59e3864',
  'dom/events/Event-dispatch-multiple-cancelBubble.html':'cffd6288cfd153d28dda1eed4e8777dd80f126547e8a57bbb79f6dff84a32769',
  'dom/events/Event-dispatch-multiple-stopPropagation.html':'6d01d79dbeae450e1fa86d5feba1605f7024feb434d9825a2fe3a57172adc16f',
  'dom/events/Event-dispatch-omitted-capture.html':'b19131d2ddd6ec92e2f6407fb9d37579727b6b88d6f4ed82a6fcef54c1dcaf80',
  'dom/events/Event-dispatch-propagation-stopped.html':'c6fb9c7d4bbaf127cf1cd64f8447486af52013c75f7b3f06ab38e015c7aee78f',
  'dom/events/Event-dispatch-reenter.html':'f0da38c1b27415c9f374b0923b766ab4e416cf0539f1d734a9aaebd45aa06483',
  'dom/events/Event-dispatch-target-moved.html':'4bea9c1e8d599aa06d6f833d35a6dc60fb94c6a0be34301b0a961cc94ec4a8ce',
  'dom/events/Event-dispatch-target-removed.html':'b5c3166a0ec16ffc4a482e83f416f3ad01ef4acd7b46f045c5486bfbed08d189',
});
export const HISTORICAL_MUTATION_SOURCE = 'dom/historical-mutation-events.html';
export function historicalTimeout(file, complete) { return file === HISTORICAL_MUTATION_SOURCE && !complete ? {outcome:'timeout',reason:'historical mutation test did not complete before deadline'} : {}; }
export const NAMED_WINDOW_IDS = Object.freeze({
  ...Object.fromEntries(Object.entries(NAMED_SELECTOR_SOURCES).map(([file,v])=>[file,Object.freeze([v.id])])),
  'dom/nodes/moveBefore/moveBefore-dir.html':Object.freeze(['target','inner','dest']),
  'dom/nodes/moveBefore/moveBefore-lang.html':Object.freeze(['target','inner','dest']),
});
export const NAMED_WINDOW_PROVIDER = 'runtime-window-live-delegates-v1';
const namedQuery=RuntimeDocument.prototype.querySelectorAll,namedApply=Reflect.apply,namedGet=Reflect.get,namedSet=Reflect.set,namedOwn=Object.getOwnPropertyDescriptor,namedPrototype=Object.getPrototypeOf,namedDefine=Object.defineProperty;
export function stageNamedGlobals(file, context, window, document) {
  const names=NAMED_WINDOW_IDS[file];
  if(!names) return undefined;
  if(!eventWindowOwnsDocument(window,document))throw Error('named global cannot be staged: invalid runtime Window/document pair');
  const prototype=namedPrototype(window);
  for(const name of names) {
    const matches=namedApply(namedQuery,document,[`[id="${name}"]`]);
    if(matches.length!==1 || name in context || namedOwn(window,name) || prototype && name in prototype || namedGet(window,name,window)!==matches[0]) throw Error('named global cannot be staged');
  }
  // The separate VM delegates reads/writes; the runtime Window owns the names.
  // This bridge does not model WindowProxy has/delete semantics.
  for(const name of names) {
    namedDefine(context,name,{configurable:true,enumerable:true,
      get(){return namedGet(window,name,window);},
      set(value){if(!namedSet(window,name,value,window))throw TypeError('runtime Window named assignment failed');},
    });
  }
  return names;
}
export const CHANNEL_SOURCE = 'dom/events/Event-dispatch-order-at-target.html';
export const CHANNEL_PROVIDER = 'npm-runtime-message-channel-bindings-v2';
export {validRuntimeChannelProvider} from '../runtime-channel-provider.mjs';
export const SINGLE_ERROR_SOURCE = 'dom/events/Event-stopImmediatePropagation.html';
export function shouldForwardSingleTestError(file, error) { return file === SINGLE_ERROR_SOURCE && error?.code !== 'ERR_SCRIPT_EXECUTION_TIMEOUT'; }
export function singleTestTimeout(file, error, results) { return file === SINGLE_ERROR_SOURCE && error?.code === 'ERR_SCRIPT_EXECUTION_TIMEOUT' ? {file,outcome:'timeout',reason:'VM script timed out',results,complete:null,windowHost:{model:WINDOW_HOST_MODEL,errorForwarding:'synthetic-error-event',listenerThrowProbe:'passed'}} : null; }
export const WINDOW_PATH_SOURCE = 'dom/events/window-composed-path.html';
const errorValue=Object.getOwnPropertyDescriptor(RuntimeErrorEvent.prototype,'error')?.get;
const errorTarget=Object.getOwnPropertyDescriptor(RuntimeEvent.prototype,'target')?.get;
const errorPath=RuntimeEvent.prototype.composedPath, errorApply=Reflect.apply;
export function listenerThrowReachesHost(env, target = env.window) {
  const marker = new Error('listener sentinel'),type='__wpt_listener_throw_probe__';
  if(!isEventTarget(target)||typeof errorValue!=='function'||typeof errorTarget!=='function'||typeof errorPath!=='function')return false;
  const owned=eventCreationWindow(target)!==undefined;
  let reported=false,continued=false,escaped=false;
  const listener=()=>{throw marker;},after=()=>{continued=true;};
  const report=event=>{
    try {const path=errorApply(errorPath,event,[]);if(errorApply(errorValue,event,[])===marker&&errorApply(errorTarget,event,[])===env.window&&path.length===1&&path[0]===env.window&&event.isTrusted===true){reported=true;event.preventDefault();}}catch{}
  };
  try {
    env.window.addEventListener('error',report);
    target.addEventListener(type,listener);target.addEventListener(type,after);
    try {target.dispatchEvent(new env.window.Event(type));}catch(error){escaped=error===marker;}
    return owned?reported&&continued&&!escaped:escaped;
  } catch{return false;}
  finally {try {target.removeEventListener(type,listener);target.removeEventListener(type,after);env.window.removeEventListener('error',report);}catch{}}
}
export const WINDOW_HOST_MODEL = 'split-vm-global-real-window';
export const HELD_WINDOW_ERROR_SOURCE = 'dom/events/window-event-restored-after-throwing-onerror.html';
export const SRC_ELEMENT_EVIDENCE_SOURCE = 'dom/events/event-src-element-nullable.html';
export const LISTENER_THIS_SOURCE = 'dom/events/EventTarget-this-of-listener.html';
export const LISTENER_THIS_SHA = 'e972d5d702242bb7219dd91476bdd9fe6aecb21c372ce88317d314b2364da086';
export const CUSTOM_EVENT_SOURCE = 'dom/events/CustomEvent.html';
export function consumeCustomEventSentinel(results, before) { if (results.length !== before+1 || results[before].name !== '__wpt_custom_sentinel__' || results[before].status !== 1 || results[before].message !== 'assert_unreached: custom sentinel assertion Reached unreachable code') return false; results.pop(); return true; }
export const CUSTOM_EVENT_SENTINEL = `test(function(){var type='__wpt_custom_sentinel__',target=document.createElement('div');target.addEventListener(type,this.step_func(function(evt){assert_unreached('custom sentinel assertion');}),true);var event=document.createEvent('CustomEvent');event.initEvent(type,true,true);target.dispatchEvent(event);},'__wpt_custom_sentinel__');`;
export const WHEEL_HANDLER_SOURCE = 'dom/events/event-handler-attribute-replace-preserves-passive.html';
export const WHEEL_HANDLER_SHA = '4d141747ee8757eeacb40cb4059a09fd2736ce0ed2774d5579ba62ec8fafb7fb';
export const REMOVED_IMAGE_SOURCE = 'dom/nodes/ParentNode-querySelectorAll-removed-elements.html';
export const HANDLE_LOOKUP_SOURCE = 'dom/events/event-global-set-before-handleEvent-lookup.window.js';
export const HANDLE_LOOKUP_BLOB = '8f934bcea97fe10a4195d18ab11066bb2c655084';
export const SIGNAL_SOURCE = 'dom/events/AddEventListenerOptions-signal.any.js';
export const SIGNAL_BLOB = 'e6a34261594bcaf43057fc46ed734bcf105d68ee';
export const EVENT_CTOR_SOURCE = 'dom/events/Event-constructors.any.js';
export const EVENT_CTOR_BLOB = 'faa623ea92991b72742477a18471449f5382f1a8';
export const EVENT_CTOR_TITLE = 'Event constructors';
export const NATIVE_TOUCH_MODEL='native-touch-feature-v1';
export const TOUCH_SOURCE = 'dom/nodes/Document-createEvent-touchevent.window.js';
export const TOUCH_BLOB = '6523ac5a023fc46cfbd87fb87dcadbd1b59eb55c';
export const HOST_ABORT_SOURCE = 'dom/abort/event.any.js';
export const HOST_ABORT_ASYNC = Object.freeze(['dom/abort/AbortSignal.any.js','dom/abort/timeout.any.js','dom/abort/abort-signal-any.any.js']);
export const HOST_ABORT_BLOB = '00ff74af05b9eb4e2c342637c5ada6bdedadf58a';
export const HOST_ABORT_PROVIDER = 'runtime-abort-algorithms-v1';
function expectsReviewedWindowHost(engine, file) { if(engine==='npm' && Object.hasOwn(NODE_SAME_REALM_SOURCES,file))return true; if(engine==='npm' && Object.hasOwn(SAME_REALM_COLLECTION_SOURCES,file))return true; if(engine==='npm' && Object.hasOwn(SAME_REALM_TREEWALKER_SOURCES,file))return true; if(engine==='npm' && Object.hasOwn(SAME_REALM_OBSERVABLE_SOURCES,file)) return true; if (['npm','browserEnv'].includes(engine) && file === 'dom/nodes/name-validation.html') return true; return (engine === 'npm' && Object.hasOwn(SAME_REALM_EVENT_SOURCES,file)) || (engine === 'browserEnv' && file === FORM_DATA_HOST_SOURCE) || (['npm','browserEnv'].includes(engine) && !!titleFor(file)) || (['npm','browserEnv'].includes(engine) && file===CREATEDOC_GENERATION_SOURCE) || (['npm','browserEnv'].includes(engine) && file===DOCTYPE_GENERATION_SOURCE) || (['npm','browserEnv'].includes(engine) && file===FEATURE_GENERATION_SOURCE) || (['npm','browserEnv'].includes(engine) && file===COLLECTION_ITERABLE_SOURCE) || (['npm','browserEnv'].includes(engine) && file===TOKENLIST_ITERATION_SOURCE) || (['npm','browserEnv'].includes(engine) && file===NODELIST_ITERABLE_SOURCE) || (['npm','browserEnv'].includes(engine) && file===OBSERVABLE_MAP_SOURCE) || (['npm','browserEnv'].includes(engine) && file===OBSERVABLE_PASSIVE_SOURCE) || (['npm','browserEnv'].includes(engine) && file===XML_CLONE_SOURCE) || (['npm','browserEnv'].includes(engine) && file===DETACHED_SOURCE) || (['npm','browserEnv'].includes(engine) && file===CLASSLIST_SOURCE) || (engine==='browserEnv' && file===WINDOW_ERROR_SOURCE) || (engine==='browserEnv' && file===TOUCH_SOURCE) || (['npm','browserEnv'].includes(engine) && file===NPM_TAGNAME) || (engine==='npm' && file===THIS_SOURCE) || (engine === 'browserEnv' && file === HISTORICAL_MUTATION_SOURCE) || (['npm','browserEnv'].includes(engine) && file===WINDOW_PATH_SOURCE) || (['npm','browserEnv'].includes(engine) && file === SIGNAL_GUARD_SOURCE) || (['npm','browserEnv'].includes(engine) && PRESTOP_SOURCES.includes(file)) || (engine === 'browserEnv' && ABORT_PROOF_SOURCES.includes(file)) || (['npm','browserEnv'].includes(engine) && file === CAPTURE_SOURCE) || (['npm','browserEnv'].includes(engine) && file === CANCEL_SOURCE) || (['npm','browserEnv'].includes(engine) && file === LEGACY_ACTIVATION_SOURCE) || (['npm','browserEnv'].includes(engine) && file === CONSTRUCTIBLE_SOURCE) || (['npm','browserEnv'].includes(engine) && INIT_GUARD_SOURCES.includes(file)) || (engine === 'npm' && (Object.hasOwn(EVENT_WINDOW_BLOBS, file) || (file === HOST_ABORT_SOURCE || HOST_ABORT_ASYNC.includes(file)) || file === TOUCH_SOURCE || file === SIGNAL_SOURCE || file === HANDLE_LOOKUP_SOURCE || NPM_XML_CASES.includes(file) || NPM_OBSERVER_ASYNC.includes(file))) || (['npm','browserEnv'].includes(engine) && file === EVENT_CTOR_SOURCE) || (['npm','browserEnv'].includes(engine) && (file === REMOVED_IMAGE_SOURCE || file === SRC_ELEMENT_EVIDENCE_SOURCE)) || (engine === 'browserEnv' && [WHEEL_HANDLER_SOURCE,CUSTOM_EVENT_SOURCE,LISTENER_THIS_SOURCE].includes(file)); }
export function expectsWindowHost(engine,file) {return expectsReviewedWindowHost(engine,file)||expectsAuthoredVm(engine,file)||expectsGeneratedVm(engine,file);}
export function validWindowHost(engine, row) { if(engine==='npm'&&(!validExactVmAssertionEvidence(row)||!validXmlAssertionEvidence(row)||!validPassiveAssertionEvidence(row)||!validTakeRecordsAssertionEvidence(row)||!validCanceledAssertionEvidence(row)))return false; if(Object.hasOwn(NEXT50_EVENT_SOURCES,row.file))return validNext50EventHost(engine,row); if(engine==='npm' && Object.hasOwn(NODE_SAME_REALM_SOURCES,row.file))return !row.authoredHost && validNodeMainEvidence(row); if(engine==='npm' && Object.hasOwn(SAME_REALM_COLLECTION_SOURCES,row.file))return !row.authoredHost && validCollectionNodeEvidence(row); if(engine==='npm' && row.file===XML_CONTAINS_SOURCE)return row.windowHost?.model===XML_NODE_MAIN_MODEL && validXmlNodeMainEvidence(row); if(engine==='npm'&&Object.hasOwn(OWNED_GLOBAL_SOURCES,row.file))return validOwnedGlobalEvidence(row); if(engine==='npm' && NPM_OBSERVER_ASYNC.includes(row.file))return !row.authoredHost && validGeneratedVm(row) && row.windowHost?.model===WINDOW_HOST_MODEL && validObserverEvidence(row.windowHost); if(row.authoredHost && (engine!=='npm' || !validAuthoredVm(row)))return false; if(expectsAuthoredVm(engine,row.file) && !validAuthoredVm(row))return false; if(expectsGeneratedVm(engine,row.file) && (row.generatedHost!==undefined || !expectsReviewedWindowHost(engine,row.file)) && !validGeneratedVm(row))return false; if((expectsAuthoredVm(engine,row.file)||expectsGeneratedVm(engine,row.file)) && !expectsReviewedWindowHost(engine,row.file))return true; if(engine==='npm' && Object.hasOwn(SAME_REALM_TREEWALKER_SOURCES,row.file))return validTreeWalkerNodeEvidence(row); if(engine==='npm' && row.file===TOKENLIST_ITERATION_SOURCE) return validTokenListNodeEvidence(row); if(engine==='npm' && Object.hasOwn(SAME_REALM_OBSERVABLE_SOURCES,row.file)) return validObservableEvidence(row); if (['npm','browserEnv'].includes(engine) && row.file === 'dom/nodes/name-validation.html') return row.outputSuppressed === true; if (engine === 'browserEnv' && ['dom/nodes/DOMImplementation-createHTMLDocument.html','dom/nodes/Element-classlist.html','dom/nodes/Element-matches-active-pseudo-class.html','dom/nodes/Node-cloneNode.html'].includes(row.file) && row.outputSuppressed !== true) return false; if (engine === 'npm' && Object.hasOwn(NAMED_SELECTOR_SOURCES,row.file) && row.windowHost?.namedSelectorProof !== NAMED_SELECTOR_PROOF) return false; if (engine === 'npm' && Object.hasOwn(SAME_REALM_EVENT_SOURCES,row.file)) return validSameRealmEvidence(row.windowHost) && (row.file!==SIGNAL_GUARD_SOURCE || row.windowHost?.abortProvider===HOST_ABORT_PROVIDER && row.windowHost?.listenerGuard===SIGNAL_GUARD) && (!SAME_REALM_EVENT_SOURCES[row.file].customSentinel || row.windowHost?.customEventSentinel===SAME_REALM_CUSTOM_PROOF); if (engine === 'browserEnv' && row.file === FORM_DATA_HOST_SOURCE) return row.fileHostProof === true && validFormDataHostEvidence(row.windowHost); if (['npm','browserEnv'].includes(engine) && titleFor(row.file)) return row.outputSuppressed===true && validTitleEvidence(row.file,row.windowHost); if (['npm','browserEnv'].includes(engine) && row.file===CREATEDOC_GENERATION_SOURCE) return row.outputSuppressed===true && validCreatedocEvidence(row.windowHost); if (['npm','browserEnv'].includes(engine) && row.file===DOCTYPE_GENERATION_SOURCE) return row.outputSuppressed===true && validDoctypeEvidence(row.windowHost); if (['npm','browserEnv'].includes(engine) && row.file===FEATURE_GENERATION_SOURCE) return row.outputSuppressed===true && validFeatureEvidence(row.windowHost); if (['npm','browserEnv'].includes(engine) && row.file===COLLECTION_ITERABLE_SOURCE) return row.outputSuppressed===true && validCollectionEvidence(row.windowHost); if (['npm','browserEnv'].includes(engine) && row.file===TOKENLIST_ITERATION_SOURCE) return row.outputSuppressed===true && validTokenListEvidence(row.windowHost); if (heldListener(engine,row.file)) return false; if (['npm','browserEnv'].includes(engine) && row.file===NODELIST_ITERABLE_SOURCE) return row.outputSuppressed===true && validNodeListEvidence(row.windowHost); if (['npm','browserEnv'].includes(engine) && row.file===OBSERVABLE_MAP_SOURCE) return row.windowHost?.model==='observable-map-guard' && row.windowHost?.assertion===OBSERVABLE_MAP_GUARD; if (['npm','browserEnv'].includes(engine) && row.file===OBSERVABLE_PASSIVE_SOURCE) return row.windowHost?.model==='observable-passive-guard' && row.windowHost?.assertion===OBSERVABLE_PASSIVE_GUARD; if (engine==='npm' && row.file===XML_CLONE_SOURCE) return row.windowHost?.model===XML_CLONE_MODEL; if (engine==='browserEnv' && row.file===XML_CLONE_SOURCE) return validNativeXmlCloneEvidence(row); if (['npm','browserEnv'].includes(engine) && row.file===DETACHED_SOURCE) return row.windowHost?.model===DETACHED_MODEL; if (['npm','browserEnv'].includes(engine) && row.file===CLASSLIST_SOURCE) return row.windowHost?.model===CLASSLIST_MODEL; if (engine==='browserEnv' && row.file===WINDOW_ERROR_SOURCE) return row.windowHost?.model===WINDOW_ERROR_MODEL && row.windowHost?.assertion==='captured-wpt-failure'; if (engine==='browserEnv' && row.file===TOUCH_SOURCE) return row.windowHost?.model===NATIVE_TOUCH_MODEL && typeof row.windowHost?.touchFeature==='boolean'; if (['npm','browserEnv'].includes(engine) && row.file===NPM_TAGNAME) return row.windowHost?.model===TAGNAME_MODEL; if (engine==='npm' && row.file===THIS_SOURCE) return row.windowHost?.model==='listener-this-assertion-probe' && row.windowHost?.assertion===THIS_GUARD; if (['npm','browserEnv'].includes(engine) && row.file===WINDOW_PATH_SOURCE) return row.windowHost?.model===WINDOW_PATH_MODEL && row.windowHost?.assertion===(engine==='npm'?'failed-subtest':'harness-error'); if (engine==='browserEnv' && row.file===SIGNAL_GUARD_SOURCE) return row.windowHost?.model==='signal-listener-guard' && row.windowHost?.assertion===SIGNAL_GUARD; if (['npm','browserEnv'].includes(engine) && PRESTOP_SOURCES.includes(row.file)) return row.windowHost?.model === PRESTOP_MODEL; if (['npm','browserEnv'].includes(engine) && row.file===CAPTURE_SOURCE) return row.windowHost?.model==='capture-listener-guard' && row.windowHost?.assertion===CAPTURE_GUARD; if (['npm','browserEnv'].includes(engine) && row.file===CANCEL_SOURCE) return row.windowHost?.model==='cancel-bubble-guard' && row.windowHost?.assertion===CANCEL_GUARD; if (['npm','browserEnv'].includes(engine) && row.file === LEGACY_ACTIVATION_SOURCE) return row.windowHost?.model === 'legacy-activation-sentinel' && row.windowHost?.assertion === 'captured-wpt-failure' && row.windowHost?.binding === (engine === 'npm' ? 'split-vm-global' : 'native-window'); if (['npm','browserEnv'].includes(engine) && row.file===CONSTRUCTIBLE_SOURCE) return row.windowHost?.model==='constructible-listener-guard' && row.windowHost?.assertion===CONSTRUCTIBLE_GUARD; if (['npm','browserEnv'].includes(engine) && [HELD_WINDOW_ERROR_SOURCE].includes(row.file)) return false; if (['npm','browserEnv'].includes(engine) && INIT_GUARD_SOURCES.includes(row.file)) return row.windowHost?.model === (engine === 'npm' ? WINDOW_HOST_MODEL : 'init-event-assertion-probe') && row.windowHost?.initAssertions === 'captured-wpt-failures' && (engine !== 'npm' || row.file !== INIT_EVENT_SOURCE || row.windowHost?.exceptionRealm === 'vm-runtime-split'); if (['npm','browserEnv'].includes(engine) && row.file === SRC_ELEMENT_EVIDENCE_SOURCE) return row.windowHost?.model === 'src-element-assertion-probe' && row.windowHost?.assertion === (engine === 'npm' ? 'failed-subtest' : 'harness-error'); return !expectsWindowHost(engine, row.file) || (engine === 'browserEnv' && row.file === HISTORICAL_MUTATION_SOURCE ? row.windowHost?.model === 'historical-mutation-sentinel' && row.windowHost?.historicalMutationProof === HISTORICAL_PROOF_MODEL : engine === 'browserEnv' && ABORT_PROOF_SOURCES.includes(row.file) ? row.windowHost?.model === 'abort-listener-sentinel' && row.windowHost?.abortSentinel === ABORT_PROOF_MODEL : row.file === LISTENER_THIS_SOURCE && engine === 'browserEnv' ? row.windowHost?.model === 'listener-assertion-probe' && row.windowHost?.assertions === 'ten-reported' : row.file === CUSTOM_EVENT_SOURCE && engine === 'browserEnv' ? row.windowHost?.model === 'custom-event-sentinel' && row.windowHost?.assertion === 'captured-wpt-failure' : row.file === WHEEL_HANDLER_SOURCE && engine === 'browserEnv' ? row.windowHost?.model === 'inline-handler-sentinel' && row.windowHost?.body === 'passed' && row.windowHost?.root === 'passed' : row.file === REMOVED_IMAGE_SOURCE ? row.windowHost?.model === 'inert-image-document' && row.windowHost?.imageHost === 'unavailable' : row.file === EVENT_CTOR_SOURCE ? row.windowHost?.model === 'generated-title' && row.windowHost?.title === EVENT_CTOR_TITLE && typeof row.windowHost?.eventTypeErrorMatchesVm === 'boolean' : (row.windowHost?.model === WINDOW_HOST_MODEL && (row.file !== HISTORICAL_MUTATION_SOURCE || row.windowHost?.historicalMutationProof === HISTORICAL_PROOF_MODEL) && (![SINGLE_ERROR_SOURCE, WINDOW_PATH_SOURCE].includes(row.file) || row.windowHost?.listenerThrowProbe === 'passed') && (row.file !== CUSTOM_EVENT_SOURCE || row.windowHost?.customSentinel === 'captured-wpt-failure') && (row.file !== SINGLE_ERROR_SOURCE || row.windowHost?.errorForwarding === 'synthetic-error-event') && (!Object.hasOwn(NAMED_WINDOW_IDS,row.file) || JSON.stringify(row.windowHost?.namedGlobals) === JSON.stringify(NAMED_WINDOW_IDS[row.file]) && row.windowHost?.namedProvider === NAMED_WINDOW_PROVIDER) && (row.file !== CHANNEL_SOURCE || row.windowHost?.messageChannelProvider === CHANNEL_PROVIDER) && (row.file !== INIT_EVENT_SOURCE || row.windowHost?.exceptionRealm === 'vm-runtime-split') && (row.file !== DOMCONTENT_SOURCE || row.windowHost?.domContentLoaded === 'synthetic-after-scripts') && (!([HOST_ABORT_SOURCE,...HOST_ABORT_ASYNC].includes(row.file)) || row.windowHost?.abortProvider === HOST_ABORT_PROVIDER) && (!ABORT_PROOF_SOURCES.includes(row.file) || row.windowHost?.abortSentinel === ABORT_PROOF_MODEL) && (row.file !== TOUCH_SOURCE || typeof row.windowHost?.touchFeature === 'boolean') && (row.file !== HANDLE_LOOKUP_SOURCE || (row.windowHost?.listenerThrowProbe === 'passed' && row.windowHost?.windowBinding === 'runtime-window')) && (row.file !== SIGNAL_SOURCE || (row.windowHost?.abortProvider === HOST_ABORT_PROVIDER && row.windowHost?.listenerThrowProbe === 'passed' && ['vm','other','none'].includes(row.windowHost?.signalErrorRealm) && row.windowHost?.listenerGuard===SIGNAL_GUARD)) && (!NPM_OBSERVER_ASYNC.includes(row.file) || validObserverEvidence(row.windowHost)) && (row.file !== XML_CONTAINS_SOURCE || row.windowHost?.contextualFragment === 'present') && (!NPM_XML_CASES.includes(row.file) || row.windowHost?.xmlParser === 'saxes-6.0.0-preparsed' && row.windowHost?.namespaceAttributes === 'namespace-aware' && row.windowHost?.parserSha256 === XML_PARSER_SHA256 && row.windowHost?.inputEncoding === 'not-modeled' && row.windowHost?.mime === (Object.hasOwn(SVG_XML_ASSERTION_SOURCES,row.file) ? 'image/svg+xml' : row.file.endsWith('.xml') ? 'application/xml' : 'application/xhtml+xml') && Object.entries(XML_DEPENDENCY_SHA256).every(([name,hash])=>row.windowHost?.parserDependencies?.[name]===hash)))); }



export const CASES = Object.freeze([]);
