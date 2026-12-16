import {nativeAssertionData} from './native-assertion-delivery.mjs';
import {CONFORMANCE_ENV,CHROME_VERSION_ENV,conformanceMode,canonicalConformanceMode,expectedPiAcceptance} from './conformance-mode.mjs';
// Audited WPT fixtures with one or two inert blank same-origin iframes.
// This does not model navigation, srcdoc, iframe lifecycle or cross-origin frames.
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve, sep } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { documentScripts } from './browser-env-document.mjs';
import { validChromeAsyncHelper } from './chrome-async-nodes.mjs';
import { makeGeneratedProbe } from './browser-env-generated.mjs';
import { assertSynchronousSource, gitBlobHash, UnsupportedGeneratedTest } from './generated-window.mjs';

export const SOURCE='dom/nodes/node-creation-realm.html';
export const BLOBS=Object.freeze({
  [SOURCE]:'91953b015003f3e1a245257a3ba5d863fd8155ef',
  'dom/nodes/moveBefore/moveBefore-child-list-selector-invalidation.html':'3fffdf5f2f2a94198abef558f99d5704760a95e4',
  'dom/nodes/moveBefore/moveBefore-selector-matching.html':'aae0b75d0c629fabb2c0225139ed22c6ca2f36d9',
  'dom/nodes/moveBefore/moveBefore-dir.html':'ea50e234e9da693f3c3de81978c0a862f70cdf7a',
  'dom/nodes/moveBefore/moveBefore-lang.html':'7ea13ad65a379ba6579f81175962969aced71366',
  'dom/nodes/moveBefore/nonce.html':'50bbdca2ecd510720cba09ade9f8f14a0d06c952',
  'dom/nodes/node-realm-preserved-across-adoption.html':'cc75af8477e33141bb969c2e54ed2cd475f1546e',
  'dom/nodes/node-realm-preserved-across-frameless-adoption.html':'b2f2b651a58436de4defa68572f7f3b0543cf2a6',
  'dom/nodes/node-realm-mixed-across-adoption.html':'c2cced88e2d9148ce219500b779cb6dccf00f0ec',
  'dom/abort/reason-constructor.html':'0515165a0f6788ff66526ff04414040e5d1c61ba',
  'dom/nodes/attach-shadow-realm-after-adoption.html':'6d7a4c04323c41361dd2be23a490e0d9d4f2861e',
  'dom/nodes/attr-realm-preserved-across-adoption.html':'ea54970bcac6d15ef56e7f2cbf85bbfc56e669ab',
  'dom/nodes/create-element-realm-after-adoption.html':'4599725ac275cbe7722c3fb9eeb922bde2b55290',
});
export function frameRequirements(file) {
  if (!Object.hasOwn(BLOBS, file)) return null;
  if (file.endsWith('/moveBefore-child-list-selector-invalidation.html')) return {ids:[], named:['container']};
  if (file.endsWith('/moveBefore-selector-matching.html')) return {ids:[], named:['new_parent','mv','target'],layoutFlush:'not-probed'};
  if (file.endsWith('/moveBefore-dir.html') || file.endsWith('/moveBefore-lang.html')) return {ids:[], named:['target','inner','dest']};
  if (file.endsWith('/nonce.html')) return {ids:[], named:['new_parent']};
  return { ids:file.endsWith('node-realm-mixed-across-adoption.html')?['a','b']:file==='dom/abort/reason-constructor.html'?['iframe']:[null],
    named:file==='dom/abort/reason-constructor.html'?['iframe']:[] };
}
export function validFrameEvidence(host, plan) {
  return Boolean(plan && (!plan.layoutFlush || host?.layoutFlush === plan.layoutFlush) && host?.model === (plan.ids.length ? 'native-same-origin-blank-frame' : 'native-document-named-globals') && Array.isArray(host.frames) && Array.isArray(host.namedGlobals) &&
    host.frames.length === plan.ids.length && host.frames.every((frame, i) => frame?.id === plan.ids[i] && typeof frame.replaced === 'boolean') &&
    JSON.stringify(host.namedGlobals) === JSON.stringify(plan.named));
}
export function validFrameModeEvidence(host, plan, mode) {
  return canonicalConformanceMode(mode) && validFrameEvidence(host,plan) &&
    host.conformance?.mode === mode && host.conformance.control === 'pi-replacement-character' &&
    host.conformance.rootAccepted === expectedPiAcceptance(mode) &&
    host.frames.every(frame => frame.conformanceAccepted === expectedPiAcceptance(mode));
}
export function makeFrameProbe(scripts, ids=[null], named=[], layoutFlush=null, mode=conformanceMode(process.env[CONFORMANCE_ENV],process.env[CHROME_VERSION_ENV])) {
  mode=conformanceMode(mode);
  if(!scripts.length)throw new Error('testharness missing');
  const stage=`(() => {
    const mode=${JSON.stringify(mode)},expectedAccepted=${JSON.stringify(expectedPiAcceptance(mode))};
    const check=doc=>{try{return doc.createProcessingInstruction('�','').target==='�'}catch(e){if(e.name!=='InvalidCharacterError')throw e;return false}};
    const rootAccepted=check(document);
    if(rootAccepted!==expectedAccepted)throw Error('root DOM conformance mismatch');
    const ids=${JSON.stringify(ids)}, named=${JSON.stringify(named)}, frames=document.querySelectorAll('iframe'), seen=[], staged=[];
    if(frames.length!==ids.length)throw Error('unexpected blank frame count');
    for(let i=0;i<ids.length;i++) {
      let frame=frames[i], id=ids[i];
      if(frame.attributes.length!==(id===null?0:1)||frame.getAttribute('id')!==id||frame.childNodes.length)
        throw Error('frame navigation or content unsupported');
      let child=frame.contentWindow, replaced=false;
      if(!child){
        const fresh=document.createElement('iframe');if(id!==null)fresh.setAttribute('id',id);
        frame.parentNode.replaceChild(fresh,frame);frame=fresh;child=frame.contentWindow;replaced=true;
      }
      if(!child||child===window||!child.document||child.document===document||
         typeof child.Node!=='function'||typeof child.Object!=='function'||typeof child.eval!=='function'||
         child.Node===Node||child.Object===Object||child.eval('Object')!==child.Object||
         child.document.defaultView!==child||child.frameElement!==frame||
         seen.some(other=>other===child||other.Node===child.Node||other.Object===child.Object))
        throw Error('real same-origin frame realm unavailable');
      if(named.includes(id)) {
        const descriptor=Object.getOwnPropertyDescriptor(globalThis,id);
        if(descriptor&&!descriptor.configurable)throw Error('named global cannot be staged');
        Object.defineProperty(globalThis,id,{value:frame,writable:true,configurable:true,enumerable:true});
      }
      const conformanceAccepted=check(child.document);
      if(conformanceAccepted!==expectedAccepted)throw Error('child frame DOM conformance mismatch');
      seen.push(child);staged.push({id,replaced,conformanceAccepted});
    }
    if(!ids.length) for(const id of named) {
      const descriptor=Object.getOwnPropertyDescriptor(globalThis,id);
      if(descriptor&&!descriptor.configurable)throw Error('named global cannot be staged');
      Object.defineProperty(globalThis,id,{get(){return document.getElementById(id) ?? undefined},configurable:true,enumerable:true});
    }
    globalThis.__wptFrameHost={model:ids.length?'native-same-origin-blank-frame':'native-document-named-globals',frames:staged,namedGlobals:named,conformance:{mode,control:'pi-replacement-character',rootAccepted},...(${JSON.stringify(layoutFlush)}?{layoutFlush:${JSON.stringify(layoutFlush)}}:{})};
  })();\n`;
  const probe=makeGeneratedProbe(scripts);
  return `(async()=>{const stringify=JSON.stringify,slice=String.prototype.slice,apply=Reflect.apply;${stage};const result=await ${probe};return apply(slice,result,[0,-1])+',\"frameHost\":'+stringify(globalThis.__wptFrameHost)+'}';})()`;
}
export function framePlan(rootArg,file,variant) {
  if(!Object.hasOwn(BLOBS,file)||variant!==`/${file}`)throw new UnsupportedGeneratedTest('unreviewed blank-frame fixture');
  const root=realpathSync(rootArg),read=path=>{
    const target=realpathSync(resolve(root,path));if(!target.startsWith(root+sep))throw new Error('resource outside WPT root');return readFileSync(target);
  };
  const htmlBytes=read(file),html=htmlBytes.toString('utf8');
  if(gitBlobHash(html)!==BLOBS[file])throw new UnsupportedGeneratedTest('frame fixture differs from reviewed WPT blob');
  const blocks=documentScripts(html);
  if(blocks.length!==3||blocks[0].source!=='/resources/testharness.js'||blocks[1].source!=='/resources/testharnessreport.js'||blocks[2].source)throw new UnsupportedGeneratedTest('unexpected frame fixture scripts');
  assertSynchronousSource(blocks[2].inline);
  const harness=read('resources/testharness.js'),report=read('resources/testharnessreport.js');
  if(!validChromeAsyncHelper('/resources/testharness.js',harness) || !validChromeAsyncHelper('/resources/testharnessreport.js',report)) throw new UnsupportedGeneratedTest('frame harness bytes changed');
  const resources=Object.fromEntries([[file,htmlBytes],['resources/testharness.js',harness],['resources/testharnessreport.js',report]].map(([path,bytes])=>[path,createHash('sha256').update(bytes).digest('hex')]));
  const {ids,named}=frameRequirements(file);
  return {file,variant,html,ids,named,...(file.endsWith('/moveBefore-selector-matching.html')?{layoutFlush:'not-probed'}:{}),scripts:[harness.toString('utf8'),blocks[2].inline],resources};
}
export function executeFrame(plan,executable,spawn=spawnSync) {
  const dir=mkdtempSync(join(tmpdir(),'wpt-frame-realm-'));
  try {
    const probe=join(dir,'probe.js'),fixture=join(dir,'fixture.html');
    writeFileSync(probe,makeFrameProbe(plan.scripts,plan.ids,plan.named,plan.layoutFlush??null));writeFileSync(fixture,plan.html);
    const run=spawn(executable,[probe,fixture],{encoding:'utf8',timeout:12000,maxBuffer:8*1024*1024});
    if(run.error?.code==='ETIMEDOUT')return {file:plan.file,variant:plan.variant,resources:plan.resources,outcome:'timeout',reason:'frame document probe timed out',results:[]};
    if(run.error||run.status!==0)throw new Error(run.error?.message||run.stderr||`exit ${run.status}`);
    return {file:plan.file,variant:plan.variant,host:run.stderr.trim(),resources:plan.resources,...nativeAssertionData(JSON.parse(run.stdout))};
  } finally {rmSync(dir,{recursive:true,force:true});}
}
function cli([root,file,variant,executable]) {
  if(!root||!file||!variant||!executable)throw new Error('usage: frame-realm-document.mjs WPT_ROOT SOURCE VARIANT DOCUMENT_PROBE');
  try {process.stdout.write(JSON.stringify(executeFrame(framePlan(root,file,variant),executable)));}
  catch(error) {if(!(error instanceof UnsupportedGeneratedTest))throw error;process.stdout.write(JSON.stringify({file,variant,outcome:'unsupported',reason:error.message,results:[],complete:null}));}
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url))cli(process.argv.slice(2));
