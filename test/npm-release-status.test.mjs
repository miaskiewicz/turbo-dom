import test from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,mkdirSync,writeFileSync,readFileSync,existsSync,rmSync,symlinkSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,delimiter} from 'node:path';
import {spawnSync} from 'node:child_process';
import {Worker} from 'node:worker_threads';
import {once} from 'node:events';
import {fileURLToPath} from 'node:url';
import {classifyNpmView,releaseStatus} from '../scripts/npm-release-status.mjs';
const result=(status,body)=>({status,signal:null,stdout:JSON.stringify(body),stderr:''});

test('only successful exact version identity means already published',()=>{
  assert.equal(classifyNpmView(result(0,'0.8.11'),'0.8.11'),'published');
  for(const body of ['0.8.10',['0.8.11'],{version:'0.8.11'},{error:{code:'E404'}}])assert.throws(()=>classifyNpmView(result(0,body),'0.8.11'));
});
test('only structured E404 from a failed normal exit means absent',()=>{
  assert.equal(classifyNpmView(result(1,{error:{code:'E404',summary:'No match found',detail:'not in registry'}}),'0.8.11'),'absent');
  for(const code of ['E401','E403','E500','ENOTFOUND','ECONNRESET','EAI_AGAIN','ETIMEDOUT','UNKNOWN'])assert.throws(()=>classifyNpmView(result(1,{error:{code}}),'0.8.11'),code);
  for(const value of [{...result(1,{error:{code:'E404'}}),error:{code:'ENOENT'}},{...result(1,{error:{code:'E404'}}),signal:'SIGTERM'},{...result(1,{error:{code:'E404'}}),status:null},result(1,{error:{code:'E404'},version:'0.8.11'}),result(1,{code:'E404'}),{status:1,stdout:'',stderr:'npm error code E404'},{status:1,stdout:'not JSON',stderr:''}])assert.throws(()=>classifyNpmView(value,'0.8.11'));
});
test('read-only query pins registry and package and never invokes publisher',()=>{
  let calls=0;
  const run=(command,args,options)=>{calls++;assert.equal(command,'npm');assert.deepEqual(args,['view','@miaskiewicz/turbo-dom@0.8.11','version','--json','--registry=https://registry.npmjs.org','--@miaskiewicz:registry=https://registry.npmjs.org']);assert.equal(options.timeout,60000);assert.equal(options.encoding,'utf8');return result(1,{error:{code:'E404'}});};
  assert.deepEqual(releaseStatus({name:'@miaskiewicz/turbo-dom',version:'0.8.11'},run),{name:'@miaskiewicz/turbo-dom',version:'0.8.11',status:'absent'});assert.equal(calls,1);
  for(const info of [null,{}, {name:'other',version:'0.8.11'},{name:'@miaskiewicz/turbo-dom',version:'--force'}])assert.throws(()=>releaseStatus(info,run));assert.equal(calls,1);
});
test('real helper CLI and symlink entry keep tagged source identity and fail closed',{skip:process.platform==='win32'},()=>{
  const dir=mkdtempSync(join(tmpdir(),'npm-status-cli-'));try{
    const bin=join(dir,'bin');mkdirSync(bin);writeFileSync(join(dir,'package.json'),JSON.stringify({name:'@miaskiewicz/turbo-dom',version:'0.8.8'}));
    const npm=join(bin,'npm');writeFileSync(npm,'#!'+process.execPath+'\n'+`const fs=require('node:fs');const f=JSON.parse(process.env.NPM_STATUS_FIXTURE);fs.writeFileSync(process.env.NPM_STATUS_CALLS,JSON.stringify(process.argv.slice(2)));process.stdout.write(f.stdout??'');process.stderr.write(f.stderr??'');process.exit(f.status);\n`,{mode:0o755});
    const cases=[{run:result(0,'0.8.8'),skip:true},{run:result(1,{error:{code:'E404'}}),skip:false},{run:result(1,{error:{code:'E401'}})},{run:result(1,{error:{code:'ECONNRESET'}})},{run:{status:1,stdout:'',stderr:'npm error code E404'}},{run:result(0,'0.8.11')}];
    const actual=fileURLToPath(new URL('../scripts/npm-release-status.mjs',import.meta.url)),alias=join(dir,'status-alias.mjs');symlinkSync(actual,alias);
    for(const [entryIndex,entry]of [actual,alias].entries())for(const [index,item]of cases.entries()){
      const output=join(dir,'output-'+entryIndex+'-'+index),calls=join(dir,'calls-'+entryIndex+'-'+index);const child=spawnSync(process.execPath,[entry,'--package-json','package.json'],{cwd:dir,encoding:'utf8',env:{...process.env,PATH:bin+delimiter+process.env.PATH,GITHUB_OUTPUT:output,NPM_STATUS_CALLS:calls,NPM_STATUS_FIXTURE:JSON.stringify(item.run)}});
      assert.equal(JSON.parse(readFileSync(calls,'utf8'))[1],'@miaskiewicz/turbo-dom@0.8.8');
      if(item.skip!==undefined){assert.equal(child.status,0,child.stderr);assert.equal(readFileSync(output,'utf8'),'skip='+String(item.skip)+'\n');}else{assert.notEqual(child.status,0);assert.equal(existsSync(output),false);}
    }
  }finally{rmSync(dir,{recursive:true,force:true});}
});
test('actual npm routing overrides project, user and environment scope registries',{skip:process.platform==='win32'},async()=>{
  const dir=mkdtempSync(join(tmpdir(),'npm-status-routing-'));
  const worker=new Worker(`const http=require('node:http'),{parentPort}=require('node:worker_threads');let goodCount=0,badCount=0;const good=http.createServer((req,res)=>{goodCount++;res.setHeader('content-type','application/json');res.end(JSON.stringify({name:'@miaskiewicz/turbo-dom',versions:{'0.8.11':{name:'@miaskiewicz/turbo-dom',version:'0.8.11'}},'dist-tags':{latest:'0.8.11'}}))});const bad=http.createServer((req,res)=>{badCount++;res.statusCode=404;res.setHeader('content-type','application/json');res.end(JSON.stringify({error:'wrong registry'}))});good.listen(0,'127.0.0.1',()=>bad.listen(0,'127.0.0.1',()=>parentPort.postMessage({good:'http://127.0.0.1:'+good.address().port,bad:'http://127.0.0.1:'+bad.address().port})));parentPort.on('message',()=>parentPort.postMessage({goodCount,badCount}));`,{eval:true});
  try{
    const [ports]=await once(worker,'message');writeFileSync(join(dir,'package.json'),JSON.stringify({name:'@miaskiewicz/turbo-dom',version:'0.8.11'}));
    writeFileSync(join(dir,'.npmrc'),'@miaskiewicz:registry='+ports.bad+'\n');writeFileSync(join(dir,'user.npmrc'),'@miaskiewicz:registry='+ports.bad+'\n');writeFileSync(join(dir,'global.npmrc'),'');
    const run=(removeScope)=>(command,args,options)=>{
      assert.equal(command,'npm');assert.ok(args.includes('--@miaskiewicz:registry=https://registry.npmjs.org'));
      args=args.filter(arg=>!removeScope||!arg.startsWith('--@miaskiewicz:registry='));
      args=args.map(arg=>arg.startsWith('--registry=')?'--registry='+ports.good:arg.startsWith('--@miaskiewicz:registry=')?'--@miaskiewicz:registry='+ports.good:arg);
      return spawnSync(command,args,{...options,cwd:dir,env:{...process.env,NO_UPDATE_NOTIFIER:'1',npm_config_update_notifier:'false',NPM_CONFIG_USERCONFIG:join(dir,'user.npmrc'),NPM_CONFIG_GLOBALCONFIG:join(dir,'global.npmrc'),npm_config_registry:ports.bad,'npm_config_@miaskiewicz:registry':ports.bad,npm_config_cache:join(dir,removeScope?'cache-before':'cache-after'),npm_config_fetch_retries:'0',npm_config_fetch_timeout:'2000'}});
    };
    assert.equal(releaseStatus({name:'@miaskiewicz/turbo-dom',version:'0.8.11'},run(true)).status,'absent','generic-only control must demonstrate wrong-registry E404');
    assert.equal(releaseStatus({name:'@miaskiewicz/turbo-dom',version:'0.8.11'},run(false)).status,'published');
    const counts=once(worker,'message');worker.postMessage('counts');const [value]=await counts;assert.ok(value.goodCount>0);assert.equal(value.badCount,1,'pinned production query must not add another wrong-registry request');
  }finally{await worker.terminate();rmSync(dir,{recursive:true,force:true});}
});

test('both release workflows share fail-closed status tool without changing tagged package source',()=>{
  for(const name of ['publish.yml','publish-resume.yml']){
    const source=readFileSync(new URL('../.github/workflows/'+name,import.meta.url),'utf8');assert.doesNotMatch(source,/if npm view/);assert.match(source,/npm-release-status\.mjs --package-json package\.json/);
    if(name==='publish-resume.yml'){const block=source.slice(source.indexOf('  npm:'));assert.match(block,/ref: \$\{\{ needs\.source\.outputs\.source_sha \}\}/);assert.match(block,/ref: \$\{\{ github\.sha \}\}\n          path: \.release-publisher/);assert.match(block,/node \.release-publisher\/scripts\/npm-release-status\.mjs/);}
  }
});
