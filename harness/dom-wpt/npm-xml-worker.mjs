import {initializeAssertionFactory,executeAssertionHarness} from './npm-assertion-execution.mjs';
import {assertionDeliveryObservation,validAssertionDelivery} from './assertion-delivery-proof.mjs';
import {requiresXmlAssertion} from './npm-xml-assertion-guard.mjs';
import {executeXmlNodeMain,XML_NODE_MAIN_MODEL} from './npm-xml-node-main.mjs';
// Reviewed post-parse XML DOM fixtures in a bounded, adapted npm host.
import { createHash } from 'node:crypto';
import { readFileSync, realpathSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';
import vm from 'node:vm';
import { snapshotResources } from './resource-snapshot.mjs';
import { decodeXml, scriptsForXml } from './xml-browser-env-worker.mjs';
import { NODE_XML_BROWSER_ENV_BLOBS } from './cohorts/nodes-xml.mjs';
import { NPM_XML_CASES, NPM_XML_HELPERS, XML_CONTAINS_SOURCE, XML_PARSER_SHA256, XML_DEPENDENCY_SHA256 } from './cohorts/npm-xml.mjs';
import { WINDOW_HOST_MODEL } from './cohorts/npm-window-events.mjs';
import { createXmlEnvironment } from './npm-xml-host.mjs';

const HARNESS='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa';
const REPORTER='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae';
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const require=createRequire(import.meta.url);
export function parserFiles() {
  const parser=require.resolve('saxes'), relative=createRequire(parser);
  return {parser,ed5:relative.resolve('xmlchars/xml/1.0/ed5'),ed2:relative.resolve('xmlchars/xml/1.1/ed2'),xmlns:relative.resolve('xmlchars/xmlns/1.0/ed3')};
}
export function parserHashes(files) {
  return Object.fromEntries(Object.entries(files).map(([name,path])=>[name,sha(readFileSync(path))]));
}
export function validParserHashes(hashes) {
  return hashes?.parser===XML_PARSER_SHA256 && Object.entries(XML_DEPENDENCY_SHA256).every(([name,hash])=>hashes[name]===hash);
}
export async function waitCompletion(done,ms) {
  let timer;try{return await Promise.race([done.then(()=>true),new Promise(resolve=>{timer=setTimeout(()=>resolve(false),ms)})])}finally{clearTimeout(timer)}
}
export function completionResult({file,variant,resources,results,complete,windowHost},completed) {
  if(!completed) return {file,variant,outcome:'timeout',reason:'XML harness did not complete',resources,results,complete:null,windowHost};
  return {file,variant,resources,results,complete,windowHost};
}
export function contextualFragmentEvidence(document) {
  try { return 'createContextualFragment' in document.createRange() ? 'present' : 'absent'; }
  catch { return 'error'; }
}
export async function executeXml({root,file,variant,expected}) {
  if(!NPM_XML_CASES.includes(file)||variant!==`/${file}`) return {file,variant,outcome:'unsupported',reason:'unreviewed XML variant',results:[],complete:null};
  let snapshot;
  try { snapshot=snapshotResources(root,file,expected); }
  catch(error) { return {file,variant,outcome:'harness-error',reason:`resource snapshot: ${error.message}`,resourceMismatch:true,resources:error.observedResources??{},observedResources:error.observedResources??{},results:[],complete:null}; }
  const {frozen,observed:resources}=snapshot;
  const helper=NPM_XML_HELPERS[file];
  if(Object.keys(resources).length!==(helper?4:3) || (helper && resources[helper.path]!==helper.sha256) || resources[file]!==NODE_XML_BROWSER_ENV_BLOBS[file] || resources['resources/testharness.js']!==HARNESS || resources['resources/testharnessreport.js']!==REPORTER) return {file,variant,outcome:'unsupported',reason:'unreviewed XML source, harness or parser',resources,results:[],complete:null};
  let files,hashes;
  try { files=parserFiles();hashes=parserHashes(files); }
  catch(error) { return {file,variant,outcome:'unsupported',reason:`XML parser unavailable: ${error.message}`,resources,results:[],complete:null}; }
  if(!validParserHashes(hashes)) return {file,variant,outcome:'unsupported',reason:'unreviewed XML parser dependency bytes',resources,results:[],complete:null};
  const parserVersion=JSON.parse(readFileSync(join(dirname(files.parser),'package.json'),'utf8')).version;
  if(parserVersion!=='6.0.0') return {file,variant,outcome:'unsupported',reason:'unreviewed XML parser version',resources,results:[],complete:null};
  const mime=file.endsWith('.svg')?'image/svg+xml':file.endsWith('.xml')?'application/xml':'application/xhtml+xml';
  const windowHost={model:WINDOW_HOST_MODEL,xmlParser:'saxes-6.0.0-preparsed',namespaceAttributes:'namespace-aware',inputEncoding:'not-modeled',parserSha256:hashes.parser,parserDependencies:{ed5:hashes.ed5,ed2:hashes.ed2,xmlns:hashes.xmlns},mime};
  let source,blocks,env,complete=null;const results=[];
  try {
    source=decodeXml(frozen.get('/'+file));blocks=scriptsForXml(source);
    const expectedScripts=['/resources/testharness.js','/resources/testharnessreport.js',...(helper?[helper.path.split('/').at(-1)]:[])];
    if(JSON.stringify(blocks.filter(block=>block.source).map(block=>block.source))!==JSON.stringify(expectedScripts)) throw Error('unreviewed XML scripts');
    const {SaxesParser}=await import('saxes');
    if(!validParserHashes(parserHashes(files))) throw Error('XML parser changed before execution');
    env=createXmlEnvironment(source,mime,'http://localhost'+variant,SaxesParser);
    if(file===XML_CONTAINS_SOURCE) windowHost.contextualFragment=contextualFragmentEvidence(env.document);
    if(file===XML_CONTAINS_SOURCE){
      windowHost.model=XML_NODE_MAIN_MODEL;
      const executed=await executeXmlNodeMain({env,file,blocks,harness:frozen.get('/resources/testharness.js').toString('utf8'),waitCompletion});
      if(!validParserHashes(parserHashes(files)))throw Error('XML parser changed during execution');
      windowHost.nodeMain=executed.nodeMain;
      if(executed.errorMessage)return {file,variant,resources,results:executed.results,complete:null,outcome:'harness-error',reason:executed.errorMessage,windowHost};
      return completionResult({file,variant,resources,results:executed.results,complete:executed.complete,windowHost},executed.completed);
    }
    const sandbox={};for(const key of env.globalKeys) if(typeof key==='string')try{sandbox[key]=env.window[key]}catch{}
    const context=vm.createContext(sandbox);
    context.window=env.window;context.self=env.window;context.top=env.window;context.parent=env.window;context.globalThis=env.window;
    Object.assign(context,{setTimeout,clearTimeout,setInterval,clearInterval,console});
    const guarded=requiresXmlAssertion(file),harness=frozen.get('/resources/testharness.js').toString('utf8');
    let assertionMeasure;
    if(guarded){const factory=initializeAssertionFactory(context,env.window);assertionMeasure=executeAssertionHarness(harness,context,factory);}
    else vm.runInContext(harness,context,{filename:'testharness.js',timeout:5000});
    for(const key of Object.getOwnPropertyNames(env.window)) if(!(key in context))try{context[key]=env.window[key]}catch{}
    if(guarded&&!validAssertionDelivery(assertionDeliveryObservation(assertionMeasure)))throw Error('XML canonical assertion proof failed before fixture');
    context.setup({explicit_done:true,output:false});
    let finish;const done=new Promise(resolve=>{finish=resolve});
    context.add_result_callback(t=>results.push({name:t.name,status:t.status,message:t.message}));
    context.add_completion_callback((_,s)=>{complete={status:s.status,message:s.message};finish()});
    for(const block of blocks) {
      if(!block.source) vm.runInContext(block.inline,context,{filename:file,timeout:5000});
      else if(helper && block.source===helper.path.split('/').at(-1)) vm.runInContext(frozen.get('/'+helper.path).toString('utf8'),context,{filename:helper.path,timeout:5000});
    }
    context.done();env.window.dispatchEvent(new env.window.Event('load'));
    const completed=await waitCompletion(done,10000);
    if(!validParserHashes(parserHashes(files))) throw Error('XML parser changed during execution');
    const assertionHost=guarded?assertionDeliveryObservation(assertionMeasure):undefined;
    const result=completionResult({file,variant,resources,results,complete,windowHost},completed);
    if(guarded&&!validAssertionDelivery(assertionHost))return {...result,outcome:'harness-error',reason:'XML canonical assertion proof failed after fixture',originalComplete:complete,complete:null,assertionHost};
    return {...result,...(guarded?{assertionHost}:{})};
  } catch(error) {
    return {file,variant,outcome:error.code==='ERR_SCRIPT_EXECUTION_TIMEOUT'?'timeout':'harness-error',reason:String(error.message||error),resources,results,complete:null,windowHost};
  } finally {env?.reset()}
}
async function main(){
 const [root,file,variant,expected]=process.argv.slice(2);
 if(!root||!file||!variant||!expected)throw Error('usage: npm-xml-worker WPT_ROOT SOURCE VARIANT RESOURCE_HASHES_JSON');
 const result=await executeXml({root,file,variant,expected:JSON.parse(expected)});
 process.stdout.write(JSON.stringify(result),()=>process.exit(0));await new Promise(()=>{});
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url))await main();
