import {nativeAssertionData} from './native-assertion-delivery.mjs';
import {nativeLoadData} from './native-load-proof.mjs';
// This exact fixture needs location.search and a load event. The native probe
// has neither browser navigation nor parser-time script execution, so this
// adapter supplies a URL stand-in and dispatches load after preparsing.
import { mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { documentScripts } from './browser-env-document.mjs';
import { gitBlobHash } from './generated-window.mjs';
import { makeVerifiedRangeProbe } from './ranges-load-worker.mjs';
import { snapshotResources } from './resource-snapshot.mjs';
import { SOURCE, BLOB, isShadowQuery } from './range-shadow-query.mjs';

export function shadowQueryPrelude(variant) {
  if (!isShadowQuery(SOURCE, variant)) throw new Error('unreviewed shadow query variant');
  const url = new URL(variant, 'http://wpt.invalid');
  return `Object.assign(globalThis.location,${JSON.stringify({href:url.href,origin:url.origin,protocol:url.protocol,host:url.host,hostname:url.hostname,port:url.port,pathname:url.pathname,search:url.search,hash:url.hash})});Object.defineProperty(document,'location',{value:globalThis.location,configurable:true});`;
}
export function nativeShadowResult(run, file, variant, resources) {
  if (!isShadowQuery(file,variant)) throw new Error('unreviewed shadow query variant');
  const evidence={file,resources,classicHost:{model:'preparsed-document-output-suppressed'},queryHost:{model:'synthetic-location-search',variant}};
  if (run.error?.code === 'ETIMEDOUT') return {...evidence,outcome:'timeout',reason:'native probe timed out',results:[],complete:null};
  if (run.error || run.status !== 0) throw new Error(run.error?.message || run.stderr || `exit ${run.status}`);
  const data=nativeLoadData(nativeAssertionData(JSON.parse(run.stdout)));
  return {...data,...evidence,queryHost:{...evidence.queryHost,nativeLoadProof:data.nativeLoadProof,nativeLoadAssertions:data.nativeLoadAssertions},host:run.stderr.trim()};
}
function cli([root, file, variant, executable, expectedArg]) {
  if (!isShadowQuery(file, variant) || !root || !executable) throw new Error('unreviewed shadow query variant');
  let snapshot;
  try { snapshot = snapshotResources(root, file, JSON.parse(expectedArg)); }
  catch (error) {
    process.stdout.write(JSON.stringify({file,outcome:'harness-error',reason:`resource snapshot: ${error.message}`,resourceMismatch:true,observedResources:error.observedResources ?? {},resources:error.observedResources ?? {},results:[],complete:null}));
    return;
  }
  const {frozen, observed} = snapshot, html = frozen.get('/'+file).toString('utf8');
  if (gitBlobHash(html) !== BLOB) throw new Error('unreviewed shadow query source');
  const blocks = documentScripts(html), scripts=[];
  for (const {source,inline} of blocks) {
    if (source === '/resources/testharnessreport.js') continue;
    if (source && source !== '/resources/testharness.js') throw new Error('unreviewed script');
    scripts.push(source ? frozen.get(source).toString('utf8') : inline);
  }
  if (scripts.length !== 2) throw new Error('unexpected script count');
  scripts.splice(1,0,shadowQueryPrelude(variant));
  const dir=mkdtempSync(join(tmpdir(),'turbo-dom-wpt-shadow-query-'));
  try {
    const probe=join(dir,'probe.js'), document=join(dir,'fixture.html');
    writeFileSync(probe,makeVerifiedRangeProbe(scripts,{suppressOutput:true}));writeFileSync(document,html);
    const run=spawnSync(executable,[probe,document],{encoding:'utf8',timeout:12000,maxBuffer:8*1024*1024});
    process.stdout.write(JSON.stringify(nativeShadowResult(run,file,variant,observed)));
  } finally { rmSync(dir,{recursive:true,force:true}); }
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) cli(process.argv.slice(2));
