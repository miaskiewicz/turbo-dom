import {nativeAssertionData} from './native-assertion-delivery.mjs';
import { CAPTURE_SOURCE,CAPTURE_GUARD,CAPTURE_SENTINEL,guardCapture } from './capture-listener-guard.mjs';
import { CANCEL_SOURCE,CANCEL_GUARD,CANCEL_SENTINEL,validCancelSentinel,guardCancelBubble } from './cancel-bubble-guard.mjs';
import { heldListener } from './listener-held.mjs';
import { WINDOW_ERROR_SOURCE, WINDOW_ERROR_MODEL, WINDOW_ERROR_SENTINEL, validWindowErrorSentinel, validWindowErrorResources } from './window-error-guard.mjs';
import { PRESTOP_SOURCES, PRESTOP_MODEL, PRESTOP_SENTINEL, validPrestopSentinel } from './prestopped-sentinel.mjs';
import { WINDOW_PATH_SOURCE, WINDOW_PATH_SHA, WINDOW_PATH_MODEL, PATH_SENTINEL, validNativePath } from './window-path-guard.mjs';
import { DETACHED_SOURCE, DETACHED_MODEL, DETACHED_SENTINEL, validDetachedResources, validDetachedSentinel } from './detached-activation-guard.mjs';
import { SRC_ELEMENT_SOURCE, SRC_ELEMENT_SHA, SRC_SENTINEL, nativeSrcEvidence } from './cohorts/src-element-sentinel.mjs';
import { probeTimeoutResult } from './probe-timeout.mjs';
import { INTERFACE_OBJECTS_MODEL, guardInterfaceObjectsScript, validInterfaceResources, INTERFACE_OBJECTS } from './cohorts/interface-objects.mjs';
import { EVENT_WINDOW_BLOBS, CHANNEL_SOURCE, WHEEL_HANDLER_SOURCE, WHEEL_HANDLER_SHA, CUSTOM_EVENT_SOURCE, LISTENER_THIS_SOURCE, LISTENER_THIS_SHA } from './cohorts/npm-window-events.mjs';
import { snapshotResources } from './resource-snapshot.mjs';
// Run only reviewed synchronous event fixtures with their authored HTML in the
// native browser-env document probe. Parser-time-sensitive files remain unsupported.
import { mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { documentScripts } from './browser-env-document.mjs';
import { makeGeneratedProbe } from './browser-env-generated.mjs';
import { assertSynchronousSource } from './generated-window.mjs';
import { CASES } from './cohorts/events.mjs';
import { EVENT_PATH_REMOVED, WINDOW_EXTENDS_EVENT_TARGET } from './cohorts/event-path-removed.mjs';

// The source's test scripts run after its authored DOM. Files depending on
// parser-time lifecycle or asynchronous callbacks remain outside this adapter.
export const EVENT_DOCUMENT_CASES = Object.freeze([EVENT_PATH_REMOVED, WINDOW_EXTENDS_EVENT_TARGET, INTERFACE_OBJECTS, ...CASES.filter(row => row.support.browserEnv === 'reviewed' && row.path.endsWith('.html')).map(row => row.path)]);
const allowed = new Set(EVENT_DOCUMENT_CASES);
export function validReviewedEvent(file, resources) { if (PRESTOP_SOURCES.includes(file)) return resources[file] === EVENT_WINDOW_BLOBS[file] && resources['resources/testharness.js'] === '7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa' && resources['resources/testharnessreport.js'] === '3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae'; if (file === SRC_ELEMENT_SOURCE) return resources[file] === SRC_ELEMENT_SHA; if (file === WHEEL_HANDLER_SOURCE) return resources[file] === WHEEL_HANDLER_SHA; if (file === LISTENER_THIS_SOURCE) return resources[file] === LISTENER_THIS_SHA; return ![CUSTOM_EVENT_SOURCE, CHANNEL_SOURCE, INTERFACE_OBJECTS, 'dom/events/Event-dispatch-throwing.html', 'dom/events/EventListener-handleEvent-not-callable-after-caught-exception.html', 'dom/events/window-event-restored-after-throwing-onerror.html', 'dom/events/EventTarget-add-listener-platform-object.html', 'dom/events/Event-subclasses-constructors.html'].includes(file) || resources[file] === EVENT_WINDOW_BLOBS[file]; }
export const LISTENER_ASSERTION_GUARD = `globalThis.__wptListenerErrors=[];window.addEventListener('error',e=>__wptListenerErrors.push(e.message));test(()=>{const nodes=[document.createElement('p'),document.createTextNode('x'),document.createDocumentFragment(),document.createComment('x'),document.createProcessingInstruction('x','x')];for(let i=0;i<nodes.length;i++)for(let k=0;k<2;k++){const n=nodes[i],name='__wpt_listener_'+i+'_'+k,fn=function(){assert_unreached(name)};n.addEventListener(name,k?{handleEvent:fn}:fn);n.dispatchEvent(new CustomEvent(name));}},'__wpt_listener_guard');`;
export function validListenerAssertionEvidence(evidence) {
  const expected=[];for(let i=0;i<5;i++)for(let k=0;k<2;k++)expected.push(`Uncaught Error: assert_unreached: __wpt_listener_${i}_${k} Reached unreachable code`);
  return evidence.complete?.status===1 && evidence.complete?.message===expected[9] && JSON.stringify(evidence.listenerErrors)===JSON.stringify(expected);
}
function unsupported(file, reason) {
  process.stdout.write(JSON.stringify({ file, outcome: 'unsupported', reason, results: [] }));
}
function cli([rootArg, file, executable, expectedArg]) {
  if (!rootArg || !file || !executable) throw new Error('usage: events-document-worker.mjs WPT_ROOT SOURCE DOCUMENT_PROBE');
  if (heldListener('browserEnv',file)) { unsupported(file, 'listener delivery is not verified'); return; }
  if (!allowed.has(file)) { unsupported(file, 'fixture has not been reviewed for the event document adapter'); return; }
  let snapshot;
  try { snapshot = snapshotResources(rootArg, file, JSON.parse(expectedArg)); }
  catch (error) {
    process.stdout.write(JSON.stringify({file,outcome:'harness-error',reason:`resource snapshot: ${error.message}`,resourceMismatch:true,observedResources:error.observedResources ?? {},resources:error.observedResources ?? {},results:[],complete:null}));
    return;
  }
  const {frozen,observed} = snapshot;
  if(file===INTERFACE_OBJECTS && !validInterfaceResources(observed)) { unsupported(file,'interface objects resources changed'); return; }
  if(file===WINDOW_PATH_SOURCE && (observed[file]!==WINDOW_PATH_SHA || observed['resources/testharness.js']!=='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa' || observed['resources/testharnessreport.js']!=='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae' || Object.keys(observed).length!==3)) return unsupported(file,'window path fixture or harness bytes not reviewed');
  if (file===WINDOW_ERROR_SOURCE && !validWindowErrorResources(observed)) return unsupported(file,'nested window error fixture or harness bytes not reviewed');
  if (file===DETACHED_SOURCE && !validDetachedResources(observed)) return unsupported(file, 'attached input fixture or harness bytes not reviewed');
  if (!validReviewedEvent(file, observed)) return unsupported(file, 'event fixture bytes not reviewed');
  const html = frozen.get('/'+file).toString('utf8');
  let blocks;
  try { blocks = documentScripts(html); }
  catch (error) { unsupported(file, error.message); return; }
  const scripts = [];
  for (const { source, inline } of blocks) {
    if (source === '/resources/testharnessreport.js') continue;
    const item = !source ? null : source.startsWith('/') ? source.slice(1) : join(dirname(file), source);
    const bytes = item ? frozen.get('/'+item) : null;
    if (item && !bytes) { unsupported(file, 'script absent from preflight resource closure'); return; }
    const script = item ? bytes.toString('utf8') : inline;
    if (source !== '/resources/testharness.js') {
      // The pinned fixture only constructs a port for synchronous dispatch.
      try { assertSynchronousSource(file === CHANNEL_SOURCE ? script.replace(/\bMessageChannel\b/g, 'ReviewedMessagePortConstructor') : script); }
      catch (error) { unsupported(file, error.message); return; }
    }
    scripts.push(script);
  }
  if(file===INTERFACE_OBJECTS){try{if(scripts.length!==2)throw Error('interface inline script count');scripts[1]=guardInterfaceObjectsScript(scripts[1]);}catch(error){unsupported(file,error.message);return;}}
  if(file===CAPTURE_SOURCE){try{if(scripts.length!==2)throw Error('capture inline script count');scripts[1]=guardCapture(html,scripts[1],observed);}catch(error){unsupported(file,error.message);return;}}
  if(file===CANCEL_SOURCE){try{if(scripts.length!==2)throw Error('cancelBubble inline script count');scripts[1]=guardCancelBubble(html,scripts[1],observed);}catch(error){unsupported(file,error.message);return;}}
  if (file === CHANNEL_SOURCE) scripts.splice(1, 0, "(()=>{if(typeof MessageChannel!=='function'||typeof MessagePort!=='function')throw Error('MessageChannel provider unavailable');const c=new MessageChannel(),p=new MessageChannel(),b=new ArrayBuffer(1);if(!(p.port1 instanceof MessagePort))throw Error('MessagePort provider unavailable');c.port2.postMessage({b,p:p.port1},[b,p.port1]);let moved=false;try{c.port2.postMessage(0,[p.port1])}catch(e){moved=e.name==='DataCloneError'}if(b.byteLength!==0||!moved)throw Error('MessageChannel transfer provider unavailable')})();");
  const dir = mkdtempSync(join(tmpdir(), 'turbo-dom-wpt-events-'));
  try {
    const probe = join(dir, 'probe.js'), document = join(dir, 'fixture.html');
    if(file===WINDOW_PATH_SOURCE){
      writeFileSync(document,html);writeFileSync(probe,makeGeneratedProbe([scripts[0],PATH_SENTINEL]));
      const check=spawnSync(executable,[probe,document],{encoding:'utf8',timeout:12000,maxBuffer:8*1024*1024});
      const timeout=probeTimeoutResult(check,file,observed);if(timeout){process.stdout.write(JSON.stringify(timeout));return;}
      if(check.error||check.status!==0) throw Error(check.error?.message||check.stderr||`exit ${check.status}`);
      if(!validNativePath(JSON.parse(check.stdout))){unsupported(file,'window listener assertion guard failed');return;}
    }
    if(file===WINDOW_ERROR_SOURCE){
      writeFileSync(document,html);writeFileSync(probe,makeGeneratedProbe([scripts[0],WINDOW_ERROR_SENTINEL]));
      const check=spawnSync(executable,[probe,document],{encoding:'utf8',timeout:12000,maxBuffer:8*1024*1024});
      const timeout=probeTimeoutResult(check,file,observed);if(timeout){process.stdout.write(JSON.stringify(timeout));return;}
      if(check.error||check.status!==0) throw Error(check.error?.message||check.stderr||`exit ${check.status}`);
      if(!validWindowErrorSentinel(JSON.parse(check.stdout))){unsupported(file,'nested window error sentinel failed');return;}
    }
    if(file===DETACHED_SOURCE){
      writeFileSync(document,html);writeFileSync(probe,makeGeneratedProbe([scripts[0],DETACHED_SENTINEL]));
      const check=spawnSync(executable,[probe,document],{encoding:'utf8',timeout:12000,maxBuffer:8*1024*1024});
      const timeout=probeTimeoutResult(check,file,observed);if(timeout){process.stdout.write(JSON.stringify(timeout));return;}
      if(check.error||check.status!==0) throw Error(check.error?.message||check.stderr||`exit ${check.status}`);
      if(!validDetachedSentinel(JSON.parse(check.stdout))){unsupported(file,'attached input activation guard failed');return;}
    }
    if (file===LISTENER_THIS_SOURCE) {
      writeFileSync(document, html);

      writeFileSync(probe,makeGeneratedProbe([scripts[0],LISTENER_ASSERTION_GUARD],{listenerErrorProbe:true}));
      const check=spawnSync(executable,[probe,document],{encoding:'utf8',timeout:12000,maxBuffer:8*1024*1024});
      const timeout=probeTimeoutResult(check,file,observed);if(timeout){process.stdout.write(JSON.stringify(timeout));return;}
      if(check.error||check.status!==0) throw new Error(check.error?.message||check.stderr||`exit ${check.status}`);
      const evidence=JSON.parse(check.stdout);
      if(!validListenerAssertionEvidence(evidence)) { unsupported(file,'listener assertion reporting probe failed');return; }
    }
    if(file===CAPTURE_SOURCE){
      writeFileSync(document,html);writeFileSync(probe,makeGeneratedProbe([scripts[0],CAPTURE_SENTINEL]));
      const check=spawnSync(executable,[probe,document],{encoding:'utf8',timeout:12000,maxBuffer:8*1024*1024});
      const timeout=probeTimeoutResult(check,file,observed);if(timeout){process.stdout.write(JSON.stringify(timeout));return;}
      if(check.error||check.status!==0) throw Error(check.error?.message||check.stderr||`exit ${check.status}`);
      const evidence=JSON.parse(check.stdout);if(evidence.complete?.status!==0 || !validCancelSentinel(evidence)){unsupported(file,'capture assertion sentinel failed');return;}
    }
    if(file===CANCEL_SOURCE){
      writeFileSync(document,html);writeFileSync(probe,makeGeneratedProbe([scripts[0],CANCEL_SENTINEL]));
      const check=spawnSync(executable,[probe,document],{encoding:'utf8',timeout:12000,maxBuffer:8*1024*1024});
      const timeout=probeTimeoutResult(check,file,observed);if(timeout){process.stdout.write(JSON.stringify(timeout));return;}
      if(check.error||check.status!==0) throw Error(check.error?.message||check.stderr||`exit ${check.status}`);
      const evidence=JSON.parse(check.stdout);if(evidence.complete?.status!==0 || !validCancelSentinel(evidence)){unsupported(file,'cancelBubble assertion sentinel failed');return;}
    }
    if(PRESTOP_SOURCES.includes(file)){
      writeFileSync(document,html);writeFileSync(probe,makeGeneratedProbe([scripts[0],PRESTOP_SENTINEL]));
      const check=spawnSync(executable,[probe,document],{encoding:'utf8',timeout:12000,maxBuffer:8*1024*1024});
      const timeout=probeTimeoutResult(check,file,observed);if(timeout){process.stdout.write(JSON.stringify(timeout));return;}
      if(check.error||check.status!==0) throw Error(check.error?.message||check.stderr||`exit ${check.status}`);
      const evidence=JSON.parse(check.stdout);if(evidence.complete?.status!==0 || !validPrestopSentinel(evidence)){unsupported(file,'unstopped foo path sentinel failed');return;}
    }
    if(file===SRC_ELEMENT_SOURCE){
      writeFileSync(document,html);writeFileSync(probe,makeGeneratedProbe([scripts[0],SRC_SENTINEL]));
      const check=spawnSync(executable,[probe,document],{encoding:'utf8',timeout:12000,maxBuffer:8*1024*1024});
      const timeout=probeTimeoutResult(check,file,observed);if(timeout){process.stdout.write(JSON.stringify(timeout));return;}
      if(check.error||check.status!==0) throw Error(check.error?.message||check.stderr||`exit ${check.status}`);
      if(!nativeSrcEvidence(JSON.parse(check.stdout))){unsupported(file,'srcElement assertion probe failed');return;}
    }
    let code=makeGeneratedProbe(scripts, {output:file !== INTERFACE_OBJECTS && file !== 'dom/events/Event-subclasses-constructors.html' && file !== CHANNEL_SOURCE,interfaceObjectsProof:file===INTERFACE_OBJECTS,wheelSentinel:file === WHEEL_HANDLER_SOURCE,customEventSentinel:file === CUSTOM_EVENT_SOURCE});
    if(file===INTERFACE_OBJECTS) {
      const marker="done();dispatchEvent(new Event('load'));";
      if(!code.startsWith('(async()=>{') || !code.includes(marker)) throw Error('load event probe shape changed');
      code=code.replace('(async()=>{',"(async()=>{const __wptLoadEvent=new Event('load');").replace(marker,'done();dispatchEvent(__wptLoadEvent);');
    }
    writeFileSync(probe, code);
    writeFileSync(document, html);
    const run = spawnSync(executable, [probe, document], { encoding: 'utf8', timeout: 12000, maxBuffer: 8 * 1024 * 1024 });
    const timeout = probeTimeoutResult(run, file, observed);
    if (timeout) { process.stdout.write(JSON.stringify(timeout)); return; }
    if (run.error || run.status !== 0) throw new Error(run.error?.message || run.stderr || `exit ${run.status}`);
    const data = nativeAssertionData(JSON.parse(run.stdout));
    process.stdout.write(JSON.stringify({ file, host: run.stderr.trim(), resources:observed, ...((file==='dom/events/Event-subclasses-constructors.html' || file===CHANNEL_SOURCE) ? {classicHost:{model:'preparsed-document-output-suppressed',...(file===CHANNEL_SOURCE ? {messageChannelProvider:'native-paired-ports',transfer:'arraybuffer-and-guarded-ports',queuedCrossRealm:'not-probed',queuedTransferredPorts:'not-probed',queueBudget:'post-serialization'} : {})}} : {}), ...(file===INTERFACE_OBJECTS && data.outcome === undefined ? {outputSuppressed:true,loadHost:{model:INTERFACE_OBJECTS_MODEL,assertion:'captured-wpt-failure',rows:'23-names',enumeration:'counted-sentinel'}} : {}), ...(PRESTOP_SOURCES.includes(file) ? {windowHost:{model:PRESTOP_MODEL}} : {}), ...(file===LISTENER_THIS_SOURCE ? {windowHost:{model:'listener-assertion-probe',assertions:'ten-reported'}} : {}), ...(file===DETACHED_SOURCE ? {windowHost:{model:DETACHED_MODEL}} : file===CAPTURE_SOURCE ? {windowHost:{model:'capture-listener-guard',assertion:CAPTURE_GUARD}} : file===CANCEL_SOURCE ? {windowHost:{model:'cancel-bubble-guard',assertion:CANCEL_GUARD}} : file===SRC_ELEMENT_SOURCE ? {windowHost:{model:'src-element-assertion-probe',assertion:'harness-error'}} : {}), ...(file===WINDOW_PATH_SOURCE ? {windowHost:{model:WINDOW_PATH_MODEL,assertion:'harness-error'}} : {}), ...(file===WINDOW_ERROR_SOURCE ? {windowHost:{model:WINDOW_ERROR_MODEL,assertion:'captured-wpt-failure'}} : {}), ...data }));
  } finally { rmSync(dir, { recursive: true, force: true }); }
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) cli(process.argv.slice(2));
