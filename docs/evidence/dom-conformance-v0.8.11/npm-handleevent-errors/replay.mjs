import {readFileSync,writeFileSync,mkdirSync,existsSync} from 'node:fs';
import {execFileSync,spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {gunzipSync} from 'node:zlib';
import assert from 'node:assert/strict';
const [repo,wpt,out]=process.argv.slice(2),hash=bytes=>createHash('sha256').update(bytes).digest('hex');
const git=(...args)=>execFileSync('git',['-C',repo,...args],{encoding:'utf8'}).trim();
assert.equal(git('status','--porcelain'),'');assert.equal(existsSync(out),false);
const sourceCommit=git('rev-parse','HEAD'),sourceTree=git('rev-parse','HEAD^{tree}');
const binaries={'turbo-dom-parser.darwin-arm64.node':'4fde401f26e1b00eba73623087eb89c8a5a1ab52045112ad12e170bb0754e937','native-css/turbo-dom-css.darwin-arm64.node':'93b399664495458358e2e0f25ad11ac9ff4572e16a0c945a6124bd98c84a0553','native-promise/promise-host.node-v147.darwin-arm64.node':'0588fa358e552c98bdc4bd1f49f95fc32a5d4169b29b663894a2839953a0b25e'};
for(const[name,sha]of Object.entries(binaries))assert.equal(hash(readFileSync(repo+'/'+name)),sha);
const sourceFiles=git('ls-files','src/runtime','src/environment','harness/dom-wpt','test/event-noncallable-operation.test.mjs','test/owned-global-window.test.mjs','package.json','index.js').split('\n').filter(name=>/\.(?:mjs|js|json)$/.test(name)),sourceSha256={};for(const name of sourceFiles)sourceSha256[name]=hash(readFileSync(repo+'/'+name));
const baselinePath='docs/evidence/dom-conformance-v0.8.11/full-mode-bc12ae6ec/raw-files.json.gz',archiveBytes=readFileSync(repo+'/'+baselinePath),archive=JSON.parse(gunzipSync(archiveBytes)),chrome=JSON.parse(archive['chrome-report.json']);
const target='dom/events/EventListener-handleEvent-not-callable-after-caught-exception.html',files=[target,'dom/window-extends-event-target.html','dom/events/event-global-set-before-handleEvent-lookup.window.js'];
mkdirSync(out);const records=[],chromeRows=chrome.reports.filter(row=>files.includes(row.file));assert.equal(chromeRows.length,3);
for(const mode of ['chrome-158','spec'])for(const file of files){
 const control=chromeRows.find(row=>row.file===file),variant=control.variant;
 for(const[name,sha]of Object.entries(control.resources))assert.equal(hash(readFileSync(wpt+'/'+name)),sha);
 const args=['harness/dom-wpt/battery-run.mjs','--execute','--wpt',wpt,'--engine','npm','--dom-conformance',mode,'--only',variant];
 const run=spawnSync(process.execPath,args,{cwd:repo,encoding:'utf8',timeout:15000,maxBuffer:16000000});assert.equal(run.status,0,run.stderr);
 const report=JSON.parse(run.stdout);assert.equal(report.sourceState.dirty,false);assert.equal(report.implementation,sourceCommit);assert.equal(report.reports.length,1);
 const row=report.reports[0];assert.equal(row.outcome,'complete',row.reason);assert.equal(row.complete.status,0);assert.equal(row.execution.status,0);assert.equal(row.execution.signal,null);assert.equal(row.execution.errorCode,null);assert.equal(row.execution.traceTruncated,false);assert.deepEqual(row.resources,control.resources);assert.deepEqual(row.results.map(item=>item.name),control.results.map(item=>item.name));
 if(mode==='chrome-158')assert.deepEqual(row.results,control.results);else assert.ok(row.results.every(item=>item.status===0));
 if(file===target){assert.equal(row.windowHost.cleanup,'terminal-process-disposal');assert.equal(row.windowHost.cleanupError,'Owned global Window cleanup failed');assert.equal(row.windowHost.privateEventAndReportAuthorityRevoked,true);}else assert.equal(row.windowHost.cleanup,'restored');
 const receipts=row.execution.trace.filter(item=>item.stage==='dom-conformance');assert.equal(receipts.length,1);assert.equal(receipts[0].mode,mode);assert.equal(receipts[0].accepted,mode==='spec');
 records.push({sourceCommit,sourceTree,mode,file,args,run});
}
writeFileSync(out+'/records.json',JSON.stringify(records,null,2)+'\n',{flag:'wx'});
writeFileSync(out+'/chrome-rows.json',JSON.stringify({baselinePath,archiveSha256:hash(archiveBytes),reportSha256:hash(archive['chrome-report.json']),revision:chrome.revision,reports:chromeRows},null,2)+'\n',{flag:'wx'});
for(const[name,args,env]of [['controls',['--test','harness/dom-wpt/npm-owned-global-host.test.mjs'],{...process.env,WPT_TEST_ROOT:wpt,WPT_HOST_CONTROL_OUTPUT:out+'/controls'}],['runtime',['--test','test/event-noncallable-operation.test.mjs','test/dom-deviation-registry.test.mjs'],process.env]]){
 const run=spawnSync(process.execPath,args,{cwd:repo,encoding:'utf8',timeout:20000,maxBuffer:16000000,env});writeFileSync(out+'/'+name+'.log',run.stdout+run.stderr,{flag:'wx'});assert.equal(run.status,0,run.stderr);
}
assert.equal(git('status','--porcelain'),'');assert.equal(git('rev-parse','HEAD'),sourceCommit);for(const[name,sha]of Object.entries(sourceSha256))assert.equal(hash(readFileSync(repo+'/'+name)),sha);for(const[name,sha]of Object.entries(binaries))assert.equal(hash(readFileSync(repo+'/'+name)),sha);
const metadata={sourceCommit,sourceTree,sourceSha256,binaries,baselinePath,baselineArchiveSha256:hash(archiveBytes),baselineChromeReportSha256:hash(archive['chrome-report.json']),wptRevision:chrome.revision,node:{path:process.execPath,sha256:hash(readFileSync(process.execPath)),version:process.version,v8:process.versions.v8,platform:process.platform,arch:process.arch},nativeSourceChangesFromBuild:git('diff','bc12ae6ec3988a9a7b1d0eb2c55c0d9cb55a2530',sourceCommit,'--name-only','--','crates','src/lib.rs').split('\n').filter(Boolean)};
writeFileSync(out+'/metadata.json',JSON.stringify(metadata,null,2)+'\n',{flag:'wx'});console.log(JSON.stringify({sourceCommit,sourceTree,runs:6,originalRows:12,controls:JSON.parse(readFileSync(out+'/controls/owned-global-controls.json')).length,sourceFiles:sourceFiles.length,mode:'Chromeexact[1,1],spec[0,0];old2routesunchanged'}));
