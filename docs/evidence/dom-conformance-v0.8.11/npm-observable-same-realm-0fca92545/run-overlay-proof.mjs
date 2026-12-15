import {readFileSync,writeFileSync,readdirSync}from'node:fs';
import{createHash}from'node:crypto';
import{spawnSync,execFileSync}from'node:child_process';
import{resolve,join}from'node:path';
const hostRoot='/Users/grzegorz/.codex/worktrees/npm-observable-same-realm/turbo-dom';
const root='/private/tmp/observable-same-realm-integration-overlay-v2',wpt='/private/tmp/wpt-e4262470';
const commit='fb220a6bfd45c3db717e9a5ceefff4d7f19f7981';
const hash=bytes=>createHash('sha256').update(bytes).digest('hex');
const {SAME_REALM_OBSERVABLE_SOURCES}=await import(root+'/harness/dom-wpt/npm-observable-same-realm.mjs');
const {SAME_REALM_HARNESS,SAME_REALM_REPORTER}=await import(root+'/harness/dom-wpt/npm-event-same-realm.mjs');
const overlay=JSON.parse(readFileSync(root+'/overlay-manifest-v2.json'));
const runtimeFiles=new Set(execFileSync('git',['-C',hostRoot,'ls-tree','-r','--name-only',commit,'src/runtime'],{encoding:'utf8'}).trim().split('\n'));
for(const file of Object.keys(overlay.files))if(file.startsWith('src/runtime/'))runtimeFiles.add(file);
const runtimeSources=[];
for(const file of [...runtimeFiles].sort()){
 const bytes=readFileSync(join(root,file)),expected=overlay.files[file]??hash(execFileSync('git',['-C',hostRoot,'show',commit+':'+file],{maxBuffer:10_000_000}));
 if(hash(bytes)!==expected)throw Error('runtime source mismatch: '+file);
 runtimeSources.push({file,sha256:hash(bytes),bytes:bytes.length,claim:overlay.files[file]?'author-overlay-manifest':'git-archive'});
}
const hostInputs=[];
function walk(directory,prefix=''){
 for(const ent of readdirSync(directory,{withFileTypes:true}).sort((a,b)=>a.name.localeCompare(b.name))){
  const name=prefix+ent.name,path=join(directory,ent.name);if(ent.isDirectory())walk(path,name+'/');
  else if(/\.(mjs|json)$/.test(name)){const bytes=readFileSync(path);hostInputs.push({file:name,sha256:hash(bytes),bytes:bytes.length});}
 }
}
walk(root+'/harness/dom-wpt');
const reports=[];
for(const[file,entry]of Object.entries(SAME_REALM_OBSERVABLE_SOURCES)){
 const resources={[file]:entry.sha256,'resources/testharness.js':SAME_REALM_HARNESS,'resources/testharnessreport.js':SAME_REALM_REPORTER};
 const child=spawnSync(process.execPath,[root+'/harness/dom-wpt/npm-event-same-realm-worker.mjs',wpt,file,JSON.stringify(resources)],{encoding:'utf8',timeout:15000,maxBuffer:4_000_000});
 if(child.status!==0)throw Error(child.stderr||String(child.error));const row=JSON.parse(child.stdout);row.variant='/'+file.replace(/\.js$/,'.html');
 if(row.complete?.status!==0||row.results.length!==entry.count)throw Error('incomplete '+file);reports.push({...row,workerStderr:child.stderr});
}
const referencePath='/private/tmp/npm-observable-chrome-targeted.json',referenceBytes=readFileSync(referencePath),reference=JSON.parse(referenceBytes);
const controls=new Map(reference.reports.map(row=>[row.file,row]));let matched=0;const differences=[];
for(const row of reports){const other=controls.get(row.file);if(JSON.stringify(Object.entries(row.resources).sort())!==JSON.stringify(Object.entries(other.resources).sort()))throw Error('resource difference '+row.file);const names=new Map(other.results.map(t=>[t.name,t.status]));for(const test of row.results){if(names.get(test.name)===test.status)matched++;else differences.push({file:row.file,...test,chromeStatus:names.get(test.name)});names.delete(test.name)}if(names.size)throw Error('omitted named subtests')}
const artifactFiles=['turbo-dom-parser.darwin-arm64.node','native-css/turbo-dom-css.darwin-arm64.node','pkg/turbo_dom_parser_bg.wasm','css-wasm/turbo_dom_css_bg.wasm'];
const artifacts=artifactFiles.map(file=>{try{const bytes=readFileSync(join(root,file));return{file,sha256:hash(bytes),bytes:bytes.length}}catch{return{file,present:false}}});
const report={kind:'small same-realm host integration proof; no full battery',node:process.version,nodeExecutable:process.execPath,nodeExecutableSha256:hash(readFileSync(process.execPath)),v8:process.versions.v8,hostBaseCommit:'e045032c7',hostSourceCommit:'053515078',runtime:{baseCommit:commit,overlayStatus:'UNCOMMITTED AUTHOR OVERLAY; NOT RELEASE OR MERGE APPROVAL',overlayManifest:overlay,checkedSourceFiles:runtimeSources.length,sources:runtimeSources,sourceIdentityLimit:'Hashes match named git archive and author overlay manifest; this does not prove runtime correctness or source-to-binary reproducibility.'},harnessInputs:hostInputs,artifacts,wptRevision:execFileSync('git',['-C',wpt,'rev-parse','HEAD'],{encoding:'utf8'}).trim(),chromeReference:{path:referencePath,sha256:hash(referenceBytes),versions:[...new Set(reference.reports.map(row=>row.browserVersion))],limit:'Prior targeted Chrome report used as raw status reference; no current Chrome delivery-evidence claim.'},summary:{variants:reports.length,cases:reports.reduce((n,r)=>n+r.results.length,0),pass:reports.flatMap(r=>r.results).filter(t=>t.status===0).length,fail:reports.flatMap(r=>r.results).filter(t=>t.status===1).length,rawStatusMatches:matched,differences,allRowsProvisional:true},reports};
writeFileSync('/private/tmp/observable-same-realm-overlay-v2-host053515078-proof.json',JSON.stringify(report,null,2)+'\n');console.log(JSON.stringify(report.summary,null,2));
