// Source-pinned host inventory. This is not a host certification.
import {createHash} from 'node:crypto';
import {readFileSync,realpathSync,writeFileSync,readdirSync,lstatSync} from 'node:fs';
import {execFileSync} from 'node:child_process';
import {isAbsolute,join,relative,resolve,sep} from 'node:path';
import {fileURLToPath,pathToFileURL} from 'node:url';
import {selectedListDigest,validateFrozenSelection} from './common-selection.mjs';
import {loadOfficialManifest,WPT_REVISION} from './official-manifest.mjs';
import {plan,readCohorts,provisionalHost} from './battery-plan.mjs';
import {dispatch} from './dispatch.mjs';
import {preflightResource} from './battery-run.mjs';
import {NODE_DOCUMENT_CASES} from './nodes-document-worker.mjs';

const engines=['npm','browserEnv','chrome'];
const suppliedArtifacts=['npmParser','npmCss','native','nativeDocument','nativeClassic','nativeAsync','chrome','playwright'];
const requiredArtifacts=[...suppliedArtifacts,'node'];
const expectedSelection='2a3bf3127e6f7b9f613343575af7e1a3c84dcf49a84ec6f905dbd7c4712722c3';
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const pair=(source,url)=>JSON.stringify([source,url]);
function sameMap(a,b) {
  if(!a || !b || typeof a!=='object' || typeof b!=='object') return false;
  const keys=Object.keys(a).sort();return JSON.stringify(keys)===JSON.stringify(Object.keys(b).sort()) && keys.every(key=>a[key]===b[key]);
}
function validHash(value) {return typeof value==='string' && /^[a-f0-9]{64}$/.test(value);}

// The caller supplies independent route, preflight, file, and artifact readers.
// Evidence is deliberately unproven even when resource preflight is ready.
export function buildHostManifest({frozen,preflight,identity,rows,routeFor,preflightFor,resourceHash,workerHash,artifacts,inputHashes,expectedCount=401,expectedDigest=expectedSelection}) {
  if(!identity || identity.wptRevision!==WPT_REVISION || !/^[a-f0-9]{40}$/.test(identity.implementation??'') || !/^[a-f0-9]{40}$/.test(identity.sourceTree??'') || identity.trackedDiffSha256!==sha('')) throw Error('clean source identity required');
  if(!preflight || preflight.kind!=='WPT execution plan; no tests executed' || preflight.preflight!==true || preflight.revision!==identity.wptRevision || preflight.implementation!==identity.implementation || preflight.trackedDiffSha256!==identity.trackedDiffSha256 || !Array.isArray(preflight.preflightResults)) throw Error('preflight source identity mismatch');
  if(!frozen || frozen.count!==expectedCount || frozen.selectionSha256!==expectedDigest || !Array.isArray(frozen.variants) || frozen.variants.length!==expectedCount || selectedListDigest(frozen.variants)!==expectedDigest) throw Error('frozen selection mismatch');
  validateFrozenSelection(frozen,frozen.variants,identity.wptRevision);
  if(!validHash(inputHashes?.frozenSha256) || !validHash(inputHashes?.preflightSha256)) throw Error('missing input file identity');
  for(const name of requiredArtifacts) if(!artifacts?.[name] || !validHash(artifacts[name].sha256) || typeof artifacts[name].path!=='string') throw Error('missing artifact identity: '+name);
  if(Object.keys(artifacts).length!==requiredArtifacts.length) throw Error('unexpected artifact identity');
  const rowMap=new Map();for(const row of rows) {const key=pair(row.source,row.url);if(rowMap.has(key))throw Error('duplicate plan variant');rowMap.set(key,row);}
  const preMap=new Map();for(const item of preflight.preflightResults) {const key=JSON.stringify([item.source,item.variant,item.engine]);if(preMap.has(key))throw Error('duplicate preflight result');preMap.set(key,item);}
  const variants=[];
  for(const selected of frozen.variants) {
    const row=rowMap.get(pair(selected.source,selected.url));if(!row || row.type!=='testharness')throw Error('selected variant missing from current plan');
    const hosts={};
    for(const engine of engines) {
      const route=routeFor(row,engine), saved=preMap.get(JSON.stringify([row.source,row.url,engine]));
      if(!route || row.support?.[engine]!=='reviewed' || !saved || saved.status!=='ready' || !saved.resources)throw Error('host route or preflight unavailable: '+engine+' '+row.url);
      const current=preflightFor(row,engine);
      if(current?.status!=='ready' || !sameMap(saved.resources,current.resources))throw Error('resource closure drift: '+engine+' '+row.url);
      const names=Object.keys(saved.resources).sort();
      if(!names.includes(row.source))throw Error('source absent from closure: '+row.url);
      const resources={};for(const name of names) {const digest=saved.resources[name];if(!validHash(digest) || resourceHash(name)!==digest)throw Error('resource drift: '+name);resources[name]=digest;}
      if(typeof route.script!=='string' || !/^[a-zA-Z0-9_-]+\.mjs$/.test(route.script) || !Array.isArray(route.args))throw Error('invalid worker route');
      const worker=workerHash(route.script);if(!validHash(worker))throw Error('missing worker identity: '+route.script);
      hosts[engine]={status:'unproven',route:{script:route.script,args:route.args},workerSha256:worker,resources,preflight:'ready',adaptation:provisionalHost(engine,route) ?? null};
    }
    variants.push({source:row.source,url:row.url,features:{format:/\.(?:any|window)\.js$/.test(row.source)?'generated':/\.(?:xml|xhtml|xht)$/.test(row.source)?'xml':'authored-or-other',routeGroup:engines.map(engine=>hosts[engine].route.script).join('|')},hosts});
  }
  variants.sort((a,b)=>pair(a.source,a.url)<pair(b.source,b.url)?-1:pair(a.source,a.url)>pair(b.source,b.url)?1:0);
  return {schema:1,kind:'source-pinned host inventory; not certification',identity,inputs:inputHashes,selection:{count:variants.length,sha256:expectedDigest},artifacts:Object.fromEntries(requiredArtifacts.map(name=>[name,{...artifacts[name],sourceProvenance:'unverified'}])),variants};
}

// Cheap drift checks precede full independent route and closure recomputation.
export function precheckHostManifest(saved,{identity,inputHashes,artifacts,preflight,resourceHash,workerHash,expectedCount=401,expectedDigest=expectedSelection}) {
  if(!saved || saved.schema!==1 || saved.kind!=='source-pinned host inventory; not certification' || JSON.stringify(saved.identity)!==JSON.stringify(identity) || JSON.stringify(saved.inputs)!==JSON.stringify(inputHashes))throw Error('host inventory source or input drift');
  if(saved.selection?.count!==expectedCount || saved.selection?.sha256!==expectedDigest || !Array.isArray(saved.variants) || saved.variants.length!==expectedCount || selectedListDigest(saved.variants)!==expectedDigest)throw Error('host inventory selection drift');
  if(Object.keys(saved.artifacts??{}).length!==requiredArtifacts.length)throw Error('host inventory artifact drift');
  for(const name of requiredArtifacts) {const a=saved.artifacts[name],b=artifacts[name];if(!a || !b || a.path!==b.path || a.sha256!==b.sha256 || a.sourceProvenance!=='unverified')throw Error('host inventory artifact drift: '+name);}
  const checks=new Map();for(const item of preflight.preflightResults) {const key=JSON.stringify([item.source,item.variant,item.engine]);if(checks.has(key))throw Error('duplicate preflight result');checks.set(key,item);}
  const seen=new Set(),resourceCache=new Map(),workerCache=new Map();
  for(const row of saved.variants) {
    const key=pair(row.source,row.url);if(seen.has(key))throw Error('duplicate inventory variant');seen.add(key);
    if(Object.keys(row.hosts??{}).length!==engines.length)throw Error('host inventory route drift');
    for(const engine of engines) {
      const host=row.hosts[engine],current=checks.get(JSON.stringify([row.source,row.url,engine]));
      if(!host || host.status!=='unproven' || host.preflight!=='ready' || !current || current.status!=='ready' || !sameMap(host.resources,current.resources) || !Object.hasOwn(host.resources,row.source))throw Error('host inventory resource drift: '+row.url);
      if(!host.route || typeof host.route.script!=='string' || !/^[a-zA-Z0-9_-]+\.mjs$/.test(host.route.script) || !Array.isArray(host.route.args))throw Error('host inventory route drift');
      if(!workerCache.has(host.route.script))workerCache.set(host.route.script,workerHash(host.route.script));
      if(workerCache.get(host.route.script)!==host.workerSha256)throw Error('host inventory worker drift: '+host.route.script);
      for(const [name,digest] of Object.entries(host.resources)) {if(!resourceCache.has(name))resourceCache.set(name,resourceHash(name));if(!validHash(digest) || resourceCache.get(name)!==digest)throw Error('host inventory resource drift: '+name);}
    }
  }
  return true;
}

export function verifyHostManifestBytes(saved, rebuilt) {
  if(typeof saved!=='string' || typeof rebuilt!=='string' || saved!==rebuilt)throw Error('host inventory drift');
  return true;
}

function within(root,name) {
  if(typeof name!=='string' || isAbsolute(name))throw Error('invalid resource path');
  const file=realpathSync(resolve(root,name)),rel=relative(root,file);
  if(!rel || rel==='..' || rel.startsWith('..'+sep) || isAbsolute(rel))throw Error('resource outside root');
  return file;
}
function git(dir,...args){return execFileSync('git',['-C',dir,...args],{encoding:'utf8'}).trim();}
function directoryHash(root) {
  const entries=[];
  function visit(path,prefix) {
    for(const name of readdirSync(path).sort()) {
      const full=join(path,name),key=prefix ? prefix+'/'+name : name,stat=lstatSync(full);
      if(stat.isSymbolicLink())throw Error('symlink in playwright package: '+key);
      if(stat.isDirectory())visit(full,key);
      else if(stat.isFile())entries.push([key,sha(readFileSync(full))]);
      else throw Error('unsupported playwright package entry: '+key);
    }
  }
  visit(root,'');if(!entries.length)throw Error('empty playwright package');return sha(JSON.stringify(entries));
}
function verifyTrackedModules(repo) {
  const tracked=new Set(git(repo,'ls-files','--','harness/dom-wpt','src/runtime').split('\n'));
  function visit(path,rel) {
    for(const name of readdirSync(path).sort()) {
      const full=join(path,name),key=rel+'/'+name,stat=lstatSync(full);
      if(stat.isSymbolicLink())throw Error('symlink in source inventory: '+key);
      if(stat.isDirectory())visit(full,key);
      else if(stat.isFile() && /\.(?:mjs|js|cjs|json|wasm|node)$/.test(name) && !tracked.has(key))throw Error('untracked runtime module: '+key);
    }
  }
  visit(join(repo,'harness/dom-wpt'),'harness/dom-wpt');visit(join(repo,'src/runtime'),'src/runtime');
  if(!tracked.has('harness/dom-wpt/host-manifest.mjs'))throw Error('host inventory generator is not tracked');
}
async function cli(args) {
  const arg=name=>{const i=args.indexOf(name);if(i<0 || !args[i+1] || args[i+1].startsWith('--'))throw Error('missing '+name);return args[i+1];};
  const repo=realpathSync(fileURLToPath(new URL('../..',import.meta.url))),root=realpathSync(arg('--wpt'));
  if(git(repo,'status','--porcelain','--untracked-files=no') || git(root,'status','--porcelain','--untracked-files=no'))throw Error('tracked source or WPT checkout is dirty');
  if(git(root,'rev-parse','HEAD')!==WPT_REVISION)throw Error('WPT revision mismatch');
  verifyTrackedModules(repo);
  const identity={implementation:git(repo,'rev-parse','HEAD'),sourceTree:git(repo,'rev-parse','HEAD^{tree}'),trackedDiffSha256:sha(''),wptRevision:WPT_REVISION};
  const frozenBytes=readFileSync(arg('--frozen')),preflightBytes=readFileSync(arg('--preflight'));
  const frozen=JSON.parse(frozenBytes),preflight=JSON.parse(preflightBytes),inputHashes={frozenSha256:sha(frozenBytes),preflightSha256:sha(preflightBytes)};
  const paths=JSON.parse(readFileSync(arg('--artifacts'),'utf8')),artifacts={};
  for(const name of suppliedArtifacts) {if(typeof paths[name]!=='string')throw Error('missing artifact path: '+name);const path=realpathSync(paths[name]);artifacts[name]={path,sha256:name==='playwright'?directoryHash(path):sha(readFileSync(path))};}
  if(Object.keys(paths).length!==suppliedArtifacts.length)throw Error('unexpected artifact path');
  const node=realpathSync(process.execPath);artifacts.node={path:node,sha256:sha(readFileSync(node))};
  const files=loadOfficialManifest(join(repo,'harness/dom-wpt/official-dom-manifest.json'),root),rows=plan(files,await readCohorts(join(repo,'harness/dom-wpt/cohorts'))),tracked=new Set(files.map(x=>x.path));
  const tools={chrome:artifacts.chrome.path,playwright:artifacts.playwright.path,probe:artifacts.native.path,documentProbe:artifacts.nativeDocument.path,classicProbe:artifacts.nativeClassic.path,asyncProbe:artifacts.nativeAsync.path};
  const output=args.indexOf('--output'),verify=args.indexOf('--verify');
  if((output>=0)===(verify>=0))throw Error('choose exactly one of --output or --verify');
  const resourceHash=name=>sha(readFileSync(within(root,name))),workerHash=name=>sha(readFileSync(within(join(repo,'harness/dom-wpt'),name)));
  if(verify>=0) precheckHostManifest(JSON.parse(readFileSync(arg('--verify'),'utf8')),{identity,inputHashes,artifacts,preflight,resourceHash,workerHash});
  const manifest=buildHostManifest({frozen,preflight,identity,rows,artifacts,inputHashes,routeFor:(row,engine)=>dispatch(row,engine,tools,NODE_DOCUMENT_CASES),preflightFor:(row,engine)=>preflightResource(root,row,engine,tracked),resourceHash,workerHash});
  if(git(repo,'status','--porcelain','--untracked-files=no') || git(repo,'rev-parse','HEAD')!==identity.implementation || git(root,'status','--porcelain','--untracked-files=no') || git(root,'rev-parse','HEAD')!==identity.wptRevision)throw Error('source changed during inventory');
  verifyTrackedModules(repo);
  if(sha(readFileSync(arg('--frozen')))!==inputHashes.frozenSha256 || sha(readFileSync(arg('--preflight')))!==inputHashes.preflightSha256)throw Error('inventory input changed during collection');
  for(const name of requiredArtifacts) {const item=artifacts[name],digest=name==='playwright'?directoryHash(item.path):sha(readFileSync(item.path));if(digest!==item.sha256)throw Error('artifact changed during inventory: '+name);}
  const bytes=JSON.stringify(manifest,null,2)+'\n';
  if(verify>=0) verifyHostManifestBytes(readFileSync(arg('--verify'),'utf8'),bytes);
  else writeFileSync(arg('--output'),bytes);
  process.stderr.write('Host inventory SHA-256: '+sha(bytes)+'; all entries unproven.\n');
}
if(process.argv[1] && import.meta.url===pathToFileURL(realpathSync(process.argv[1])).href) cli(process.argv.slice(2)).catch(error=>{process.stderr.write('Host inventory failed: '+error.message+'\n');process.exitCode=1;});
