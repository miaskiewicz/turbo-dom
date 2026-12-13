// A single audited WPT fixture with one inert blank same-origin iframe.
// This does not model navigation, srcdoc, iframe lifecycle or cross-origin frames.
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve, sep } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { documentScripts } from './browser-env-document.mjs';
import { makeGeneratedProbe } from './browser-env-generated.mjs';
import { assertSynchronousSource, gitBlobHash, UnsupportedGeneratedTest } from './generated-window.mjs';

export const SOURCE='dom/nodes/node-creation-realm.html';
export const BLOB='91953b015003f3e1a245257a3ba5d863fd8155ef';
const STAGE=`(() => {
  const frames=document.querySelectorAll('iframe');
  if(frames.length!==1)throw Error('expected exactly one blank frame');
  let frame=frames[0];
  if(frame.attributes.length||frame.childNodes.length)throw Error('frame navigation or content unsupported');
  let child=frame.contentWindow;
  if(!child){
    const fresh=document.createElement('iframe');
    frame.parentNode.replaceChild(fresh,frame);
    frame=fresh;child=frame.contentWindow;
  }
  if(!child||child===window||!child.document||child.document===document||
     typeof child.Node!=='function'||typeof child.Object!=='function'||typeof child.eval!=='function'||
     child.Node===Node||child.Object===Object||child.eval('Object')!==child.Object||
     child.document.defaultView!==child||child.frameElement!==frame)
    throw Error('real same-origin frame realm unavailable');
})();\n`;
export function makeFrameProbe(scripts) {
  if(!scripts.length)throw new Error('testharness missing');
  return makeGeneratedProbe([STAGE+scripts[0],...scripts.slice(1)]);
}
export function framePlan(rootArg,file,variant) {
  if(file!==SOURCE||variant!==`/${SOURCE}`)throw new UnsupportedGeneratedTest('unreviewed blank-frame fixture');
  const root=realpathSync(rootArg),read=path=>{
    const target=realpathSync(resolve(root,path));if(!target.startsWith(root+sep))throw new Error('resource outside WPT root');return readFileSync(target);
  };
  const htmlBytes=read(SOURCE),html=htmlBytes.toString('utf8');
  if(gitBlobHash(html)!==BLOB)throw new UnsupportedGeneratedTest('frame fixture differs from reviewed WPT blob');
  const blocks=documentScripts(html);
  if(blocks.length!==3||blocks[0].source!=='/resources/testharness.js'||blocks[1].source!=='/resources/testharnessreport.js'||blocks[2].source)throw new UnsupportedGeneratedTest('unexpected frame fixture scripts');
  assertSynchronousSource(blocks[2].inline);
  const harness=read('resources/testharness.js'),report=read('resources/testharnessreport.js');
  const resources=Object.fromEntries([[SOURCE,htmlBytes],['resources/testharness.js',harness],['resources/testharnessreport.js',report]].map(([path,bytes])=>[path,createHash('sha256').update(bytes).digest('hex')]));
  return {file,variant,html,scripts:[harness.toString('utf8'),blocks[2].inline],resources};
}
export function executeFrame(plan,executable) {
  const dir=mkdtempSync(join(tmpdir(),'wpt-frame-realm-'));
  try {
    const probe=join(dir,'probe.js'),fixture=join(dir,'fixture.html');
    writeFileSync(probe,makeFrameProbe(plan.scripts));writeFileSync(fixture,plan.html);
    const run=spawnSync(executable,[probe,fixture],{encoding:'utf8',timeout:12000,maxBuffer:8*1024*1024});
    if(run.error||run.status!==0)throw new Error(run.error?.message||run.stderr||`exit ${run.status}`);
    return {file:plan.file,variant:plan.variant,host:run.stderr.trim(),resources:plan.resources,...JSON.parse(run.stdout)};
  } finally {rmSync(dir,{recursive:true,force:true});}
}
function cli([root,file,variant,executable]) {
  if(!root||!file||!variant||!executable)throw new Error('usage: frame-realm-document.mjs WPT_ROOT SOURCE VARIANT DOCUMENT_PROBE');
  try {process.stdout.write(JSON.stringify(executeFrame(framePlan(root,file,variant),executable)));}
  catch(error) {if(!(error instanceof UnsupportedGeneratedTest))throw error;process.stdout.write(JSON.stringify({file,variant,outcome:'unsupported',reason:error.message,results:[],complete:null}));}
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url))cli(process.argv.slice(2));
