import {spawnSync} from 'node:child_process';
import {writeFileSync,mkdirSync,readFileSync} from 'node:fs';
const dir='/private/tmp/turbo-dom-script-tree-review',root='/private/tmp/wpt-e4262470';
const {SCRIPT_TREE_SOURCES,SCRIPT_TREE_HELPERS,validScriptTreeHost}=await import(dir+'/harness/dom-wpt/next50-script-tree.mjs');
const native='/Users/grzegorz/github-flux/turbo-dom/.evidence/dom-next50-work/final-02b4cee6b-build/artifacts/wpt_async_probe';
const chrome='/private/tmp/pi-restored-oracles/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing';
const playwright='/Users/grzegorz/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright-core';
mkdirSync('/private/tmp/script-tree-review-evidence',{recursive:true});
let failed=false;const reports=[];
for(const [file,hash] of Object.entries(SCRIPT_TREE_SOURCES))for(const engine of ['npm','browserEnv','chrome'])for(const mode of engine==='chrome'?['chrome-158']:['chrome-158','spec']){
 const closure=JSON.stringify({[file]:hash,...SCRIPT_TREE_HELPERS});
 const args=engine==='chrome'?['harness/dom-wpt/chrome-worker.mjs',root,file,chrome,playwright,closure]:['harness/dom-wpt/next50-script-tree-worker.mjs',root,engine,file,native,closure];
 const run=spawnSync(process.execPath,args,{cwd:dir,env:{...process.env,TURBO_DOM_WPT_CONFORMANCE:mode},encoding:'utf8',timeout:30000,maxBuffer:16000000});
 const name=file.split('/').at(-1)+'.'+engine+'.'+mode;
 writeFileSync('/private/tmp/script-tree-review-evidence/'+name+'.json',run.stdout||'');writeFileSync('/private/tmp/script-tree-review-evidence/'+name+'.stderr',run.stderr||'');
 try{const row=JSON.parse(run.stdout);reports.push({file,engine,mode,row});if(run.status!==0||row.complete?.status!==0||!row.results?.length||row.results.some(x=>x.status!==0)||engine!=='chrome'&&!validScriptTreeHost(engine,{...row,file}))failed=true;console.log(name,run.status,row.complete,row.results?.map(x=>[x.name,x.status]),row.reason)}catch{failed=true;console.log(name,run.status,run.error?.message,run.stderr,run.stdout)}
}

for(const file of Object.keys(SCRIPT_TREE_SOURCES)){
 const chrome=reports.find(x=>x.file===file&&x.engine==='chrome');
 const names=JSON.stringify(chrome?.row.results.map(x=>x.name));
 for(const row of reports.filter(x=>x.file===file))if(JSON.stringify(row.row.results?.map(x=>x.name))!==names)failed=true;
}
const {createHash}=await import('node:crypto');
const sha=path=>createHash('sha256').update(readFileSync(path)).digest('hex');
writeFileSync('/private/tmp/script-tree-review-evidence/manifest.json',JSON.stringify({commit:spawnSync('git',['rev-parse','HEAD'],{cwd:dir,encoding:'utf8'}).stdout.trim(),wptRevision:'e4262470e942d456c363f674c6b5eec749845aca',nativeProbe:{path:native,sha256:sha(native)},parserSha256:sha(dir+'/turbo-dom-parser.darwin-arm64.node'),sourceFiles:Object.fromEntries(['harness/dom-wpt/next50-script-tree.mjs','harness/dom-wpt/next50-script-tree-worker.mjs'].map(p=>[p,sha(dir+'/'+p)])),cells:reports.length,assertions:reports.reduce((n,r)=>n+r.row.results.length,0),failed},null,2));
if(failed)process.exitCode=1;
