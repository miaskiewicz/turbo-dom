import {transportReport} from './transport.mjs';
import {readFileSync,writeFileSync,mkdtempSync,rmSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {tmpdir} from 'node:os';
import {spawn,spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {createServer} from 'node:http';
const args=Object.fromEntries(process.argv.slice(2).map(x=>{const i=x.indexOf('=');if(!x.startsWith('--')||i<0)throw Error('Use --key=value');return [x.slice(2,i),x.slice(i+1)];}));
const here=dirname(fileURLToPath(import.meta.url));
const root=resolve(args.wpt??'/private/tmp/wpt-e4262470');
const engine=args.engine??'npm',mode=args.mode??'strict';
if(!['npm','rust','chrome'].includes(engine)||!['strict','chrome'].includes(mode))throw Error('Bad engine or mode');
const revision=spawnSync('git',['-C',root,'rev-parse','HEAD'],{encoding:'utf8'}).stdout.trim();
if(revision!=='e4262470e942d456c363f674c6b5eec749845aca')throw Error('Expected pinned WPT e4262470');
const plan=JSON.parse(readFileSync(resolve(args.plan??join(here,'dom.json')),'utf8'));
const resources={};
function read(path){const bytes=readFileSync(join(root,path));const pinned=spawnSync('git',['-C',root,'show',`${revision}:${path}`],{maxBuffer:10*1024*1024});if(pinned.status!==0||!bytes.equals(pinned.stdout))throw Error(`WPT resource differs from pin: ${path}`);resources[path]=createHash('sha256').update(bytes).digest('hex');return bytes.toString();}
const scripts=[read('resources/testharness.js'),read('resources/webidl2/lib/webidl2.js'),read('resources/idlharness.js')];
let test='const idl = new IdlArray();\n';
for(const name of plan.tested)test+=`idl.add_idls(${JSON.stringify(read(`interfaces/${name}.idl`))});\n`;
for(const name of plan.untested)test+=`idl.add_dependency_idls(${JSON.stringify(read(`interfaces/${name}.idl`))});\n`;
test+=`idl.add_objects(${JSON.stringify(plan.objects)}); globalThis.__idlStage='before-test';idl.test();globalThis.__idlStage='after-test';`;
const sentinel="test(()=>assert_true(true),'harness control pass');test(()=>assert_true(false),'harness control fail');";
scripts.push(sentinel+'\n'+test);
const register="setup({explicit_done:true,output:false});globalThis.__idlResults=[];globalThis.__idlComplete=null;add_result_callback(t=>__idlResults.push({name:t.name,status:t.status,message:t.message??null}));add_completion_callback((_,s)=>__idlComplete={status:s.status,message:s.message??null});";
const scratch=mkdtempSync(join(tmpdir(),'turbo-webidl-'));
let data,host={};
try {
 if(engine==='npm'){
  const js=join(scratch,'scripts.json');writeFileSync(js,JSON.stringify(scripts));
  const run=spawnSync(process.execPath,[join(here,'npm-worker.mjs'),js,mode,register],{encoding:'utf8',timeout:120000,maxBuffer:40*1024*1024});
  try{const parsed=JSON.parse(run.stdout);host=parsed.host;delete parsed.host;data=transportReport(parsed,run,'npm',mode);}catch{data={results:[],complete:null,error:String(run.error??run.stderr),stdout:run.stdout};host={exit:run.status};}
 } else if(engine==='rust'){
  if(!args.probe)throw Error('Rust needs --probe=path to wpt_classic_probe');
  const js=join(scratch,'scripts.json'),html=join(scratch,'fixture.html');writeFileSync(js,JSON.stringify(scripts));writeFileSync(html,'<!doctype html><html><head></head><body></body></html>');
  const nativeEnv={...process.env};delete nativeEnv.TURBO_DOM_WPT_CHROME_VERSION;
  const run=spawnSync(args.probe,[js,html],{encoding:'utf8',timeout:120000,maxBuffer:40*1024*1024,env:{...nativeEnv,TURBO_DOM_WPT_CONFORMANCE:mode==='strict'?'spec':mode,...(mode==='chrome'?{TURBO_DOM_WPT_CHROME_VERSION:'158'}:{})}});
  host={probe:resolve(args.probe),stderr:run.stderr,exit:run.status};try{data=transportReport(JSON.parse(run.stdout),run,'rust',mode);}catch{data={results:[],complete:null,error:String(run.error??run.stderr??'Invalid probe output'),stdout:run.stdout};}
 } else {
  if(!args.chrome)throw Error('Chrome needs --chrome=path');
  const pageScripts=[scripts[0],register,...scripts.slice(1),'done();'];
  const html='<!doctype html><html><head></head><body>'+pageScripts.map(s=>'<script>'+s.replaceAll('</script','<\\/script')+'</script>').join('')+'</body></html>';
  const server=createServer((req,res)=>{res.setHeader('content-type','text/html');res.end(html);});await new Promise(r=>server.listen(0,'127.0.0.1',r));
  const child=spawn(args.chrome,['--headless=new','--remote-debugging-port=0',`--user-data-dir=${scratch}`,'about:blank'],{stdio:['ignore','ignore','pipe']});
  let stderr='';const endpoint=await new Promise((ok,bad)=>{const timer=setTimeout(()=>bad(Error('CDP start timeout')),20000);child.stderr.on('data',b=>{stderr+=b;const match=stderr.match(/DevTools listening on (ws:\/\/[^\s]+)/);if(match){clearTimeout(timer);ok(match[1]);}});child.on('error',bad);});
  try{
   const origin=new URL(endpoint);const tab=await (await fetch(`http://${origin.host}/json/new?${encodeURIComponent(`http://127.0.0.1:${server.address().port}/`)}`,{method:'PUT'})).json();
   const ws=new WebSocket(tab.webSocketDebuggerUrl);await new Promise((r,j)=>{ws.onopen=r;ws.onerror=j;});let serial=0;const waiting=new Map();ws.onmessage=e=>{const m=JSON.parse(e.data);if(m.id){waiting.get(m.id)?.(m);waiting.delete(m.id);}};const send=(method,params={})=>new Promise(r=>{const id=++serial;waiting.set(id,r);ws.send(JSON.stringify({id,method,params}));});
   host=await (await fetch(`http://${origin.host}/json/version`)).json();if(!host.Browser.startsWith('Chrome/158.'))throw Error('Expected Chrome 158');
   for(let n=0;n<200;n++){const result=await send('Runtime.evaluate',{expression:'JSON.stringify({results:globalThis.__idlResults,complete:globalThis.__idlComplete})',returnByValue:true});try{data=JSON.parse(result.result.result.value);}catch{}if(data?.complete)break;await new Promise(r=>setTimeout(r,50));}ws.close();
  }finally{child.kill();server.close();}
 }
 data??={results:[],complete:null,error:'No report'};
 const rows=data.results??[];const controls=rows.filter(r=>r.name?.startsWith('harness control '));const controlVerified=controls.some(r=>r.name==='harness control pass'&&r.status===0)&&controls.some(r=>r.name==='harness control fail'&&r.status===1);
 const measured=rows.filter(r=>!r.name?.startsWith('harness control '));
 const summary={total:measured.length,pass:measured.filter(r=>r.status===0).length,fail:measured.filter(r=>r.status===1).length,other:measured.filter(r=>r.status!==0&&r.status!==1).length};
 const report={schema:1,suite:plan.name,engine,mode:engine==='chrome'?'chrome158':mode,wptRevision:revision,resources,host,controlVerified,summary,...data};
 const output=JSON.stringify(report,null,2)+'\n';if(args.output)writeFileSync(resolve(args.output),output);else process.stdout.write(output);
 if(!controlVerified||!data.complete||data.complete.status!==0||data.error)process.exitCode=2;else if(summary.fail||summary.other)process.exitCode=1;
}finally{rmSync(scratch,{recursive:true,force:true,maxRetries:10,retryDelay:100});}
