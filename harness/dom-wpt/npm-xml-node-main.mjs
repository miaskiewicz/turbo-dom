// Exact XML fixture in the genuine Node realm; Window remains separate.
import vm from 'node:vm';
import {createHash} from 'node:crypto';
import {createHarnessTimeoutOwner} from './harness-timeout-owner.mjs';
import {XML_CONTAINS_SOURCE,XML_PARSER_SHA256,XML_DEPENDENCY_SHA256} from './cohorts/npm-xml.mjs';
import {ASSERTION_FACTORY_SOURCE,instrumentAssertionHarness,assertionDeliveryReceipt,validAssertionDelivery} from './assertion-delivery-proof.mjs';
const ownNames=Reflect.ownKeys,descriptor=Object.getOwnPropertyDescriptor,define=Object.defineProperty,remove=Reflect.deleteProperty,proto=Object.getPrototypeOf,setProto=Object.setPrototypeOf,setHas=Set.prototype.has,apply=Reflect.apply;
const realmTypeError=TypeError,realmArray=Array,realmObject=Object,realmFunction=Function;
const excluded=new Set(['globalThis','global','Error','TypeError','RangeError','SyntaxError','ReferenceError','EvalError','URIError','AggregateError','Object','Array','Function','Promise','Symbol','Reflect','JSON','Math','Number','String','Boolean','BigInt','Date','RegExp','Map','Set','WeakMap','WeakSet','WeakRef','FinalizationRegistry','Intl','WebAssembly','setTimeout','clearTimeout','setInterval','clearInterval','setImmediate','clearImmediate','queueMicrotask','console','process','Buffer']);
const put=(target,key,value)=>define(target,key,{__proto__:null,value,writable:true,configurable:true,enumerable:true});
export const XML_NODE_MAIN_MODEL='npm-xml-node-main-realm-v1';
const resultNames=['Should throw TypeError if the arguments are wrong.','contains(null) should be false','document.contains','contains with a button','contains with a text node','contains with a processing instruction','contains with a document fragment','contaibs with another document'];
export const XML_NODE_MAIN_RESOURCES=Object.freeze({[XML_CONTAINS_SOURCE]:'1be8b5ef677e2c4cc86dec63faaca7796e9da7ebf477144db635673406577b71','resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa','resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae'});
const namesHash=names=>createHash('sha256').update(JSON.stringify(names)).digest('hex');
export const XML_NODE_MAIN_NAMES_SHA256=namesHash(resultNames);
export function validXmlNodeMainEvidence(row){
 const host=row.windowHost,proof=host?.nodeMain;
 return row.file===XML_CONTAINS_SOURCE&&row.variant==='/'+XML_CONTAINS_SOURCE&&
  row.resources&&Object.keys(row.resources).length===3&&Object.entries(XML_NODE_MAIN_RESOURCES).every(([name,hash])=>row.resources[name]===hash)&&
  host?.model===XML_NODE_MAIN_MODEL&&host.xmlParser==='saxes-6.0.0-preparsed'&&host.namespaceAttributes==='namespace-aware'&&host.inputEncoding==='not-modeled'&&host.mime==='application/xml'&&host.contextualFragment==='present'&&host.parserSha256===XML_PARSER_SHA256&&Object.entries(XML_DEPENDENCY_SHA256).every(([name,hash])=>host.parserDependencies?.[name]===hash)&&
  proof?.windowIsGlobal===false&&proof.globalThisIsNode===true&&proof.runtimeTypeError==='node-main'&&proof.foreignTypeError==='distinct'&&proof.intrinsics==='unchanged'&&proof.foreignErrorAssertion==='captured-failure'&&proof.callbackFailure==='captured-failure'&&proof.resultNamesSha256===XML_NODE_MAIN_NAMES_SHA256&&
  validAssertionDelivery(proof.initial)&&validAssertionDelivery(proof.final)&&Array.isArray(row.results)&&row.results.length===resultNames.length&&namesHash(row.results.map(item=>item.name))===XML_NODE_MAIN_NAMES_SHA256;
}
export async function executeXmlNodeMain({env,file,blocks,harness,waitCompletion}){
 const host=globalThis,before={__proto__:null,length:0},initialNames=ownNames(host),initialSet=new Set(initialNames),results=[];
 for(let i=0;i<initialNames.length;i++){const key=initialNames[i],value=descriptor(host,key);setProto(value,null);before[before.length++]={__proto__:null,key,value};}
 const ownedTimers=createHarnessTimeoutOwner();
 let complete=null,early=null,late=null;
 try {
  for(const key of env.globalKeys)if(typeof key==='string'&&!excluded.has(key))put(host,key,env.window[key]);
  for(const key of ['window','self','top','parent'])put(host,key,env.window);
  put(host,'setTimeout',ownedTimers.setTimeout);put(host,'clearTimeout',ownedTimers.clearTimeout);
  if(TypeError!==realmTypeError||Array!==realmArray||Object!==realmObject||Function!==realmFunction||host===env.window||env.document.defaultView!==env.window)throw Error('XML Node-main identity proof failed');
  for(const value of [undefined,9]){let error;try{if(value===undefined)env.document.contains();else env.document.contains(value);}catch(caught){error=caught;}if(!error||proto(error)!==realmTypeError.prototype)throw Error('XML runtime TypeError has a foreign realm');}
  const foreign=vm.runInNewContext('new TypeError("xml-foreign-error")');
  if(foreign instanceof realmTypeError)throw Error('XML foreign TypeError was aliased');
  const factory=vm.runInThisContext(ASSERTION_FACTORY_SOURCE,{filename:'xml-assertion-factory',timeout:5000})(env.window);
  factory.beforeHarness();
  const deliver=vm.runInThisContext('(__domWptAssertionFactory=>{\n'+instrumentAssertionHarness(harness)+'\n})',{filename:'xml-assertion-harness',timeout:5000});
  ownedTimers.capture(()=>deliver(factory));
  for(const key of ownNames(env.window))if(typeof key==='string'&&!excluded.has(key))put(host,key,env.window[key]);
  const measure=factory.bind();early=assertionDeliveryReceipt(measure);
  if(!validAssertionDelivery(early))throw Error('XML initial assertion delivery proof failed');
  ownedTimers.capture(()=>env.window.setup({explicit_done:true,output:false}));
  let finish;const done=new Promise(resolve=>{finish=resolve;});
  let sentinelTest,sentinelCalls=0;
  env.window.add_result_callback(row=>{
   if(row===sentinelTest){if(row.status!==1||row.message!=='assert_false: expected false got true')throw Error('XML failed callback was swallowed');sentinelCalls++;}
   else results.push({name:row.name,status:row.status,message:row.message});
  });
  const assertFalse=env.window.assert_false;
  env.window.test(function(){sentinelTest=this;assertFalse(true);},'__npm_xml_callback_failure__');
  if(sentinelCalls!==1||results.length!==0)throw Error('XML failed callback was not delivered');
  let foreignAssertion;
  try{env.window.assert_throws_js(realmTypeError,()=>{throw foreign;});}catch(error){foreignAssertion=error;}
  if(!foreignAssertion||proto(foreignAssertion)!==env.window.AssertionError.prototype)throw Error('XML foreign error assertion did not fail');
  env.window.add_completion_callback((_,status)=>{complete={status:status.status,message:status.message};finish();});
  for(const block of blocks)if(!block.source)vm.runInThisContext(block.inline,{filename:file,timeout:5000});
  env.window.done();env.window.dispatchEvent(new env.window.Event('load'));
  const completed=await waitCompletion(done,10000);
  late=assertionDeliveryReceipt(measure);
  if(!validAssertionDelivery(late)||TypeError!==realmTypeError||Array!==realmArray||Object!==realmObject||Function!==realmFunction)throw Error('XML final assertion delivery proof failed');
  if(results.length!==resultNames.length||namesHash(results.map(row=>row.name))!==XML_NODE_MAIN_NAMES_SHA256)throw Error('XML original test callbacks changed');
  return {results,complete:completed?complete:null,completed,nodeMain:{windowIsGlobal:false,globalThisIsNode:true,runtimeTypeError:'node-main',foreignTypeError:'distinct',intrinsics:'unchanged',foreignErrorAssertion:'captured-failure',callbackFailure:'captured-failure',resultNamesSha256:XML_NODE_MAIN_NAMES_SHA256,initial:early,final:late}};
 } catch(error) {
  let errorMessage='XML Node-main execution failed';
  try {const message=descriptor(error,'message')?.value;if(typeof message==='string')errorMessage=message;}catch{}
  return {results,complete:null,completed:false,errorMessage};
 } finally {
  ownedTimers.complete();
  const names=ownNames(host);
  for(let i=0;i<names.length;i++)if(!apply(setHas,initialSet,[names[i]])&&!remove(host,names[i]))throw Error('XML Node-main global cleanup failed');
  for(let i=0;i<before.length;i++)define(host,before[i].key,before[i].value);
 }
}
