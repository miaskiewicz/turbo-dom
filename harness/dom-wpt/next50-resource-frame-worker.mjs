import { createHash } from 'node:crypto';
import { mkdtempSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { spawnSync } from 'node:child_process';
import vm from 'node:vm';
import { snapshotResources } from './resource-snapshot.mjs';
import { documentScripts } from './browser-env-document.mjs';
import { makeAsyncProbe } from './browser-env-async.mjs';
import { nativeAssertionData } from './native-assertion-delivery.mjs';
import {createFrameDocumentEnvironment} from './npm-frame-document.mjs';
import {bindDocumentRealmTypeError} from '../../src/runtime/dom.mjs';
import { createEnvironment } from './npm-conformance-runtime.mjs';
import { setHyperlinkActivationHost } from '../../src/runtime/dom.mjs';
import { dispatchTrustedEvent } from '../../src/runtime/events.mjs';
import { initializeAssertionFactory, executeAssertionHarness } from './npm-assertion-execution.mjs';
import { assertionDeliveryObservation, validAssertionDelivery } from './assertion-delivery-proof.mjs';
import {validNext50ResourceFrameResources,NEXT50_FRAME_NAVIGATIONS} from './next50-resource-frames.mjs';
import {BLANK_FRAME_PROOF_SOURCE} from './blank-frame-proof.mjs';
import {nativeResourceFrameHostSource} from './native-blank-frame-host.mjs';
import {installBlankFrameHost} from './npm-blank-frame-host.mjs';

const [root, engine, file, executable, expectedJson] = process.argv.slice(2);
const write = data => process.stdout.write(JSON.stringify(data), () => process.exit(0));
let snapshot;
try { snapshot = snapshotResources(root, file, JSON.parse(expectedJson)); }
catch (error) { write({file, outcome:'harness-error', reason:error.message, resources:error.observedResources ?? {}, results:[], complete:null}); await new Promise(() => {}); }
const resources = snapshot.observed;
if (!validNext50ResourceFrameResources(file, resources)) { write({file, outcome:'unsupported', reason:'unreviewed next50 resource frame closure', resources, results:[], complete:null}); await new Promise(() => {}); }
const source = snapshot.frozen.get('/' + file).toString('utf8');
const documentUrl='http://wpt.invalid/'+file;
const rootMime=file.endsWith('.xhtml')?'application/xhtml+xml':'text/html';
const responseTable=Object.fromEntries(Object.entries(NEXT50_FRAME_NAVIGATIONS[file]).map(([path,record])=>['/'+path,{...record,source:snapshot.frozen.get('/'+path).toString('utf8')}]));
const generated = file.endsWith('.js');
const blocks = generated ? [{inline:source}] : documentScripts(source);
const program = [];
for (const block of blocks) {
  if (block.source === '/resources/testharness.js' || block.source === '/resources/testharnessreport.js') continue;
  const name = block.source ? block.source.startsWith('/') ? block.source.slice(1) : join(dirname(file), block.source) : file;
  const script = block.source ? snapshot.frozen.get('/' + name)?.toString('utf8') : block.inline;
  if (typeof script !== 'string') throw Error('script is absent from frozen resources');
  program.push({name, script});
}
const harness = snapshot.frozen.get('/resources/testharness.js').toString('utf8');
if (engine === 'browserEnv') {
  const dir = mkdtempSync(join(tmpdir(), 'turbo-dom-wpt-next50-event-'));
  try {
    const probe = join(dir, 'probe.js'), document = join(dir, 'fixture.html');
    const scripts = [harness, 'setup({output:false});', nativeResourceFrameHostSource(responseTable), BLANK_FRAME_PROOF_SOURCE, ...program.map(step => step.script)];
    const made=makeAsyncProbe(scripts,{deferRootLoad:true});
    writeFileSync(probe, `(async()=>{const result=await ${made};return result.slice(0,-1)+',\"frameHost\":'+JSON.stringify({model:'native-same-origin-resource-frame',proof:globalThis.__wptBlankFrameProof,loadOrder:globalThis.__wptFrameLoadOrder,responses:globalThis.__wptBlankFrameHost?.responses,rootDocument:{mimeType:document.contentType,documentURL:document.URL,namespace:document.documentElement.namespaceURI,constructorName:document.constructor.name,compatMode:document.compatMode}})+'}';})()`);
    writeFileSync(document, generated ? '<!doctype html>' : source);
    const frozen=join(dir,'responses.json');
    writeFileSync(frozen,JSON.stringify({documentUrl,resources:responseTable}));
    const run = spawnSync(executable, [probe, document], {env:{...process.env,TURBO_DOM_WPT_FRAME_RESOURCES_PATH:frozen,TURBO_DOM_WPT_DOCUMENT_URL:documentUrl,TURBO_DOM_WPT_DOCUMENT_MIME:rootMime},encoding:'utf8', timeout:12000, maxBuffer:16 * 1024 * 1024});
    if (run.error?.code === 'ETIMEDOUT') write({file, outcome:'timeout', resources, results:[], complete:null});
    else if (run.error || run.status !== 0) write({file, outcome:'harness-error', reason:run.error?.message || run.stderr, resources, results:[], complete:null});
    else write({file, variant:'/' + file.replace(/\.js$/, '.html'), resources, clock:'virtual', host:run.stderr.trim(), ...nativeAssertionData(JSON.parse(run.stdout))});
  } finally { rmSync(dir, {recursive:true, force:true}); }
} else if (engine === 'npm') {
  const nativeTimeout = setTimeout, nativeImmediate = setImmediate;
  const env = createFrameDocumentEnvironment(source,rootMime,{observable:true,url:documentUrl});
  const host = globalThis;
  for(const key of ['Object','Array','Function','Promise','Symbol','TypeError','Error','RangeError','SyntaxError','ReferenceError','EvalError','URIError','AggregateError','Reflect'])env.window[key]=host[key];
  bindDocumentRealmTypeError(env.document,host.TypeError);
  const excluded = new Set(['globalThis', 'TypeError', 'Error', 'RangeError', 'SyntaxError', 'ReferenceError', 'EvalError', 'URIError', 'AggregateError', 'Object', 'Array', 'Function', 'Promise', 'Symbol', 'Reflect']);
  for (const key of env.globalKeys) if (typeof key === 'string' && !excluded.has(key)) {
    try { Object.defineProperty(host, key, {value:env.window[key], writable:true, configurable:true, enumerable:true}); } catch {}
  }
  host.window = host.self = host.parent = host.top = env.window;
  if (file === 'dom/events/Event-dispatch-click.html') setHyperlinkActivationHost(env.document, element => {
    const href = element.href;
    if (!/^javascript:/i.test(href)) return;
    nativeTimeout(() => vm.compileFunction('with (window) { return eval(source); }', ['window', 'source'])(env.window, decodeURIComponent(href.slice(11))), 0);
  });
  const rejections = [];
  const onRejection = (reason, promise) => {
    rejections.push({message:String(reason)});
    const event = new env.window.Event('unhandledrejection', {cancelable:true});
    Object.assign(event, {reason, promise});
    dispatchTrustedEvent(env.window, event);
  };
  process.on('unhandledRejection', onRejection);
  const frames = installBlankFrameHost(env, env.window,{},frame=>{
    const url=new URL(frame.getAttribute('src'),documentUrl);
    if(url.origin!==new URL(documentUrl).origin||url.search)throw Error('Frame request outside frozen origin');
    const record=responseTable[url.pathname];
    if(!record)throw Error('Frame response absent from frozen resources');
    return {...record,url:url.href};
  });
  host.frames = env.window;
  Object.defineProperty(host,'length',{get:()=>env.window.length,configurable:true});
  vm.runInThisContext(BLANK_FRAME_PROOF_SOURCE,{filename:'blank-frame-proof.js',timeout:5000});
  const factory = initializeAssertionFactory(host, env.window, {main:true});
  const measure = executeAssertionHarness(harness, host, factory, {main:true, filename:'resources/testharness.js'});
  for (const key of Object.getOwnPropertyNames(env.window)) if (!(key in host)) {
    try { host[key] = env.window[key]; } catch {}
  }
  if (!validAssertionDelivery(assertionDeliveryObservation(measure))) throw Error('canonical assertion proof failed');
  let results = [], complete = null, finish;
  const completion = new Promise(resolve => { finish = resolve; });
  host.setup({explicit_done:true, output:false});
  host.add_result_callback(t => results.push({name:t.name, status:t.status, message:t.message}));
  host.add_completion_callback((_, status) => { complete = {status:status.status, message:status.message}; finish(); });
  try { for (const step of program) vm.runInThisContext(step.script, {filename:step.name, timeout:5000}); }
  catch (error) { write({file, outcome:'harness-error', reason:String(error?.stack || error), resources, results, complete:null}); await new Promise(() => {}); }
  vm.runInThisContext(`(() => { const t=async_test('__next50_listener_assertion');const target=document.createElement('p');target.addEventListener('proof',t.step_func(()=>assert_unreached('next50 listener proof')));target.dispatchEvent(new Event('proof'));t.done(); })();`, {filename:'next50-listener-proof.js', timeout:5000});
  const proofRows = results.filter(row => row.name === '__next50_listener_assertion');
  if (proofRows.length !== 1 || proofRows[0].status !== 1 || !proofRows[0].message?.includes('next50 listener proof')) throw Error('listener assertion proof failed');
  results = results.filter(row => row.name !== '__next50_listener_assertion');
  frames.scan();
  await frames.waitForLoads();
  host.done();
  env.window.dispatchEvent(new env.window.Event('load'));
  await Promise.race([completion, new Promise(resolve => nativeTimeout(resolve, 10000))]);
  await new Promise(resolve => nativeImmediate(resolve));
  process.removeListener('unhandledRejection', onRejection);
  const assertionHost = assertionDeliveryObservation(measure);
  if (!validAssertionDelivery(assertionHost)) write({file, outcome:'harness-error', reason:'canonical assertion proof changed', resources, results, complete:null});
  else write({file, variant:'/' + file.replace(/\.js$/, '.html'), resources, results, complete, assertionHost, clock:'node-real', executedProgram:program.map(step => ({name:step.name, sha256:createHash('sha256').update(step.script).digest('hex')})), windowHost:{model:'npm-next50-native-node-realm', windowIsGlobal:false, listenerAssertion:'captured-wpt-failure'},frameHost:{model:frames.model,proof:host.__wptBlankFrameProof,loadOrder:frames.loadOrder,responses:frames.responses(),rootDocument:{mimeType:env.document.contentType,documentURL:env.document.URL,namespace:env.document.documentElement.namespaceURI,constructorName:env.document.constructor.name,compatMode:env.document.compatMode}}});
} else throw Error('unsupported next50 event engine');
await new Promise(() => {});
