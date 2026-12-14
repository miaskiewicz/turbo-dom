// Separate Surf frame-host evidence. This is not a standalone browser-env route.
// Only the audited fixture and exact harness bytes may run.
import { createHash } from 'node:crypto';
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { readFileSync, realpathSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { snapshotResources } from './resource-snapshot.mjs';
import { gitBlobHash } from './generated-window.mjs';

const BLOBS = Object.freeze({
  'dom/ranges/Range-extractContents-dynamic-end.html':'71fcc9d7a4072dda74efa29f131600fad4e74622',
  'resources/testharness.js':'dd841a084662637b32b7f064b1816ab0b35f89d1',
  'resources/testharnessreport.js':'405a2d8b06f00fe8292e0e9d5b917e193cfd416c',
});
const HARNESS = '/resources/testharness.js';
const CAPTURE = '\n;add_result_callback(t=>globalThis.__surfWpt.results.push({name:t.name,status:t.status,message:t.message}));add_completion_callback((_,s)=>globalThis.__surfWpt.complete={status:s.status,message:s.message});\n';
const PREFIX = 'globalThis.__surfWpt={results:[],complete:null};\n';
const sha256 = bytes => createHash('sha256').update(bytes).digest('hex');

export function prepareSurfResources(root, file, expected) {
  if (!Object.hasOwn(BLOBS,file) || JSON.stringify(Object.keys(expected ?? {}).sort()) !== JSON.stringify(Object.keys(BLOBS).sort())) throw Error('unreviewed fixture or resource closure');
  const {frozen,observed} = snapshotResources(root,file,expected);
  for (const [name,blob] of Object.entries(BLOBS)) {
    if (gitBlobHash(frozen.get('/'+name)) !== blob) throw Error(`unreviewed WPT bytes: ${name}`);
  }
  const served = new Map(frozen);
  served.set(HARNESS,Buffer.concat([Buffer.from(PREFIX), frozen.get(HARNESS), Buffer.from(CAPTURE)]));
  return {frozen,served,observed,servedHarnessSha256:sha256(served.get(HARNESS))};
}

export function rpcClient(child, timeoutMs = 15000) {
  let input='', id=0, closed=false;
  const waiting=new Map();
  const fail=error=>{ if(closed)return; closed=true; for(const item of waiting.values()){clearTimeout(item.timer);item.reject(error)} waiting.clear(); };
  child.on('error',fail);child.stdin.on('error',fail);child.on('exit',()=>fail(Error('Surf process exited')));
  child.stdout.on('data',chunk=>{ input+=chunk; if(input.length>16*1024*1024){fail(Error('Surf output limit'));child.kill();return} let end;while((end=input.indexOf('\n'))>=0){const line=input.slice(0,end);input=input.slice(end+1);let msg;try{msg=JSON.parse(line)}catch{fail(Error('invalid Surf protocol'));child.kill();return}const item=waiting.get(msg.id);if(!item)continue;waiting.delete(msg.id);clearTimeout(item.timer);msg.error?item.reject(Error(msg.error.message)):item.resolve(msg.result)}});
  const send=(method,params)=>new Promise((resolve,reject)=>{if(closed){reject(Error('Surf process closed'));return}const key=++id,timer=setTimeout(()=>{waiting.delete(key);reject(Error(`Surf ${method} timed out`));child.kill()},timeoutMs);waiting.set(key,{resolve,reject,timer});child.stdin.write(JSON.stringify({jsonrpc:'2.0',id:key,method,params})+'\n')});
  const notify=(method,params={})=>child.stdin.write(JSON.stringify({jsonrpc:'2.0',method,params})+'\n');
  return {send,notify};
}

function toolValue(result) {
  if (result?.isError) throw Error(result.content?.[0]?.text || 'Surf tool error');
  const text=result?.content?.find(item=>item.type==='text')?.text;
  if(typeof text!=='string')throw Error('missing Surf tool result');
  return JSON.parse(text);
}
async function waitForExit(child, ms) {
  if(child.exitCode!==null || child.signalCode!==null) return true;
  return new Promise(resolve=>{
    const timer=setTimeout(()=>{child.off('exit',done);resolve(false)},ms);
    function done(){clearTimeout(timer);resolve(true)}
    child.once('exit',done);
  });
}
export async function stopChild(child) {
  if(child.exitCode!==null || child.signalCode!==null) return true;
  child.kill('SIGTERM');
  if(await waitForExit(child,1000)) return true;
  child.kill('SIGKILL');
  return waitForExit(child,1000);
}
export async function closeServer(server) {
  server.closeAllConnections();
  return new Promise(resolve=>{
    const timer=setTimeout(()=>resolve(false),1000);
    server.close(()=>{clearTimeout(timer);resolve(true)});
  });
}
export function finishSurfEvidence(report, unexpected, unexpectedRequests, cleanupFailed) {
  report.surfHost.unexpectedRequest=unexpected;
  report.surfHost.unexpectedRequests=[...unexpectedRequests];
  if(cleanupFailed) {
    report.outcome='harness-error';report.reason='Surf worker cleanup timed out';report.surfHost.cleanupFailed=true;
  } else if(unexpected) {
    report.outcome='harness-error';report.reason='unexpected resource request';
  }
  return report;
}
export async function executeSurf({root,file,expected,binary}) {
  const plan=prepareSurfResources(root,file,expected), executable=realpathSync(binary);
  const binarySha256=sha256(readFileSync(executable));
  let unexpected=false;const unexpectedRequests=[];
  const server=createServer((req,res)=>{
    const request=new URL(req.url,'http://127.0.0.1'), path=request.pathname;
    if(req.method==='GET' && path==='/favicon.ico' && !request.search){res.writeHead(204);res.end();return}
    const body=req.method==='GET' && !request.search?plan.served.get(path):undefined;
    if(!body){unexpected=true;if(unexpectedRequests.length<20)unexpectedRequests.push(`${req.method} ${request.pathname}${request.search}`);res.writeHead(404);res.end();return}
    res.setHeader('content-type',path.endsWith('.js')?'text/javascript':'text/html; charset=utf-8');
    res.setHeader('Permissions-Policy','unload=(*)');
    res.end(body);
  });
  await new Promise((ok,fail)=>{server.once('error',fail);server.listen(0,'127.0.0.1',ok)});
  const child=spawn(executable,[],{stdio:['pipe','pipe','pipe']});
  child.stderr.resume();
  const rpc=rpcClient(child);let results=[],complete=null, report;
  const evidence=()=>({binarySha256,servedHarnessSha256:plan.servedHarnessSha256,capture:'harness-append',permissionsPolicy:'unload=(*)',favicon:'empty-204',lifecycle:'unverified',unexpectedRequest:unexpected,unexpectedRequests});
  try {
    await rpc.send('initialize',{protocolVersion:'2024-11-05',capabilities:{},clientInfo:{name:'surf-wpt',version:'1'}});
    rpc.notify('notifications/initialized');
    const call=async(name,args)=>toolValue(await rpc.send('tools/call',{name,arguments:args}));
    const url=`http://127.0.0.1:${server.address().port}/${file}`;
    await call('create_page',{url,timeout_ms:15000});
    await call('wait_for_load_state',{state:'networkidle',timeout_ms:5000});
    const value=await call('eval_js',{timeout_ms:5000,script:'JSON.stringify(globalThis.__surfWpt)'});
    const capture=typeof value==='string'?JSON.parse(value):value;
    results=Array.isArray(capture?.results)?capture.results:[];complete=capture?.complete??null;
    const binaryChanged=sha256(readFileSync(executable))!==binarySha256;
    const outcome=unexpected||binaryChanged||!results.length||complete?.status!==0?'harness-error':'incomplete';
    const reason=binaryChanged?'Surf binary changed during execution':unexpected?'unexpected resource request':complete?.status!==0?'WPT harness did not complete':'Surf lifecycle and build provenance are unverified';
    report={file,outcome,reason,results,complete,resources:plan.observed,surfHost:{...evidence(),binaryChanged}};
  } catch(error) {
    report={file,outcome:'harness-error',reason:String(error.message||error),results,complete,resources:plan.observed,surfHost:evidence()};
  } finally {
    const stopped=await stopChild(child);
    const closed=await closeServer(server);
    finishSurfEvidence(report,unexpected,unexpectedRequests,!stopped || !closed);
  }
  return report;
}
async function main(){
  const [root,file,binary,expected]=process.argv.slice(2);
  if(!root||!file||!binary||!expected)throw Error('usage: surf-frame-worker.mjs WPT_ROOT FILE SURF_BINARY RESOURCE_HASHES_JSON');
  process.stdout.write(JSON.stringify(await executeSurf({root,file,binary,expected:JSON.parse(expected)})));
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url))main().catch(error=>{process.stderr.write(String(error.stack||error));process.exitCode=1});
