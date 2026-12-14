import { heldListener } from './listener-held.mjs';
import { INIT_GUARD_SOURCES, initSentinel, validInitSentinel } from './cohorts/init-event-sentinel.mjs';
import { snapshotResources } from './resource-snapshot.mjs';
// Exact source-reviewed event fixtures whose async_test finishes synchronously.
import { mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { documentScripts } from './browser-env-document.mjs';
import { makeDocumentProbe } from './nodes-document-worker.mjs';
import { assertSynchronousSource, gitBlobHash } from './generated-window.mjs';
import { EVENT_SYNC_BLOBS, DOMCONTENT_SOURCE } from './cohorts/events-synchronous-async.mjs';

export function reviewedEventSource(file, source) {
  if (heldListener('browserEnv',file)) return false;
  if (!Object.hasOwn(EVENT_SYNC_BLOBS, file) || gitBlobHash(source) !== EVENT_SYNC_BLOBS[file]) return false;
  // Only async_test itself is admitted: no timer, task, promise, worker, or host API.
  try { assertSynchronousSource(source.replaceAll(/\basync_test\b/g, 'test')); return true; }
  catch { return false; }
}
function cli([rootArg, file, executable, expectedArg]) {
  if (!rootArg || !file || !executable) throw new Error('usage: events-synchronous-async-worker.mjs WPT_ROOT SOURCE DOCUMENT_PROBE');
  let snapshot;
  try { snapshot = snapshotResources(rootArg, file, JSON.parse(expectedArg)); }
  catch (error) {
    process.stdout.write(JSON.stringify({file,outcome:'harness-error',reason:`resource snapshot: ${error.message}`,resourceMismatch:true,observedResources:error.observedResources ?? {},resources:error.observedResources ?? {},results:[],complete:null}));
    return;
  }
  const {frozen,observed} = snapshot;
  const html=frozen.get('/'+file).toString('utf8');
  if(!reviewedEventSource(file,html)) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'event source is not reviewed at pinned blob',results:[]})); return; }
  let blocks;
  try { blocks=documentScripts(html); } catch(error) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:error.message,results:[]})); return; }
  const scripts=[];
  for(const {source,inline} of blocks) {
    if(source==='/resources/testharnessreport.js') continue;
    const item=!source?null:source.startsWith('/')?source.slice(1):join(dirname(file),source);
    // Reviewed sources have no additional helpers.
    if(item && source!=='/resources/testharness.js') { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'event helper unavailable',results:[]})); return; }
    const bytes=item?frozen.get('/'+item):null;
    if(item&&!bytes) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'script absent from preflight resource closure',results:[]})); return; }
    scripts.push(item?bytes.toString('utf8'):inline);
  }
  const dir=mkdtempSync(join(tmpdir(),'turbo-dom-wpt-event-sync-'));
  try {
    const probe=join(dir,'probe.js'), document=join(dir,'fixture.html');
    if (INIT_GUARD_SOURCES.includes(file)) {
      const harness=frozen.get('/resources/testharness.js');
      if (!harness) throw Error('harness absent from frozen resources');
      writeFileSync(probe,makeDocumentProbe([harness.toString('utf8'),initSentinel(file)]));
      writeFileSync(document,html);
      const guard=spawnSync(executable,[probe,document],{encoding:'utf8',timeout:12000,maxBuffer:8*1024*1024});
      if(guard.error?.code==='ETIMEDOUT') { process.stdout.write(JSON.stringify({file,outcome:'timeout',reason:'native sentinel timed out',resources:observed,results:[]})); return; }
      let passed=false; try { passed=!guard.error && guard.status===0 && validInitSentinel(file,JSON.parse(guard.stdout)); } catch {}
      if(!passed) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'init event listener assertion sentinel failed',resources:observed,results:[]})); return; }
    }
    let code=makeDocumentProbe(scripts);
    if(file===DOMCONTENT_SOURCE) {
      const marker='if(!topLevelError) done();';
      if(!code.includes(marker)) throw Error('document lifecycle probe shape changed');
      code=code.replace(marker, "if(!topLevelError) { document.dispatchEvent(new Event('DOMContentLoaded', {bubbles:true})); done(); }");
    }
    writeFileSync(probe,code); writeFileSync(document,html);
    const run=spawnSync(executable,[probe,document],{encoding:'utf8',timeout:process.env.TURBO_WPT_TIMEOUT_CLASS === 'long' ? 70000 : 12000,maxBuffer:8*1024*1024});
    if(run.error?.code==='ETIMEDOUT') { process.stdout.write(JSON.stringify({file,outcome:'timeout',reason:'native probe timed out',resources:observed,results:[]})); return; }
    if(run.error||run.status!==0) throw new Error(run.error?.message||run.stderr||`exit ${run.status}`);
    process.stdout.write(JSON.stringify({file,host:run.stderr.trim(),resources:observed,...(INIT_GUARD_SOURCES.includes(file)?{windowHost:{model:'init-event-assertion-probe',initAssertions:'captured-wpt-failures'}}:{}),...(file===DOMCONTENT_SOURCE?{loadHost:{model:'synthetic-dom-content-loaded'}}:{}),...JSON.parse(run.stdout)}));
  } finally { rmSync(dir,{recursive:true,force:true}); }
}
if(process.argv[1] && fileURLToPath(import.meta.url)===realpathSync(process.argv[1])) cli(process.argv.slice(2));
