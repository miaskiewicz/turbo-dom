// Native XPath provider over private npm snapshots. No page code runs in its realm.
import {createParserRequire} from './parser.mjs';
const apply=Reflect.apply,construct=Reflect.construct,define=Object.defineProperty,create=Object.create,descriptor=Object.getOwnPropertyDescriptor,prototypeOf=Object.getPrototypeOf,setPrototype=Object.setPrototypeOf,own=Object.hasOwn;
const get=WeakMap.prototype.get,set=WeakMap.prototype.set,has=WeakMap.prototype.has;
const weakHas=WeakSet.prototype.has,weakAdd=WeakSet.prototype.add,xpathExceptions=new WeakSet(),privateTypeErrors=new WeakSet();
const push=Array.prototype.push,pop=Array.prototype.pop,stringify=JSON.stringify;
const SafeSet=Set,setHas=Set.prototype.has,setAdd=Set.prototype.add,remove=WeakMap.prototype.delete;
const contexts=new WeakMap(),windows=new WeakMap(),records={expression:new WeakMap(),result:new WeakMap(),evaluator:new WeakMap()};
const HostTypeError=TypeError,HostError=Error,HostDOMException=globalThis.DOMException;
const PublicException=typeof HostDOMException==='function'?HostDOMException:class extends HostError {constructor(message,name){super(message);define(this,'name',{__proto__:null,value:name,configurable:true,writable:true});}};
export function xpathError(name,message){const error=name==='TypeError'?new HostTypeError(message):new PublicException(message,name);apply(weakAdd,xpathExceptions,[error]);return error;}
let readers;
export function installXPathReaders(value){if(readers)throw new HostTypeError('XPath readers already installed');readers=value;}
let host;
try {
 const require=createParserRequire();
 if(require){const vm=require('node:vm'),fs=require('node:fs'),types=require('node:util').types;host={isNativeError:types.isNativeError,createContext:vm.createContext,Script:vm.Script,run:vm.Script.prototype.runInContext,read:fs.readFileSync,provider:require.resolve('../vendor/xpath.cjs'),facade:require.resolve('./xpath-facade.js')};}
}catch{/* A non-Node target has an explicit unsupported XPath capability. */}
export function registerXPathWindow(doc,window){if(!readers.document(doc)||readers.window(doc)!==window)throw new HostTypeError('Invalid XPath window');apply(set,windows,[window,doc]);}
export function unregisterXPathWindow(doc,window){if(apply(get,windows,[window])===doc)apply(remove,windows,[window]);}
function rootDocument(doc){const window=readers.window(doc);return window?apply(get,windows,[window])??doc:doc;}
function ownValue(object,key){const field=descriptor(object,key);return field&&own(field,'value')?field.value:undefined;}
function errorMessage(error){if(!host.isNativeError(error))return '';const value=ownValue(error,'message');return typeof value==='string'?value:'';}
const handlers={__proto__:null,
 failure:(name,args)=>xpathError(name,args[0]),
 isException:error=>apply(weakHas,xpathExceptions,[error]),
 evaluationFailure:error=>xpathError('NotSupportedError','XPath evaluation failed: '+errorMessage(error)),
 conversionError:error=>host.isNativeError(error)&&apply(weakHas,privateTypeErrors,[prototypeOf(error)])?xpathError('TypeError',errorMessage(error)):error,
 expressionGet:node=>apply(get,records.expression,[node]),resultGet:node=>apply(get,records.result,[node]),evaluatorGet:node=>apply(get,records.evaluator,[node]),
 expressionSet:(node,args)=>apply(set,records.expression,[node,args[0]]),resultSet:(node,args)=>apply(set,records.result,[node,args[0]]),evaluatorSet:(node,args)=>apply(set,records.evaluator,[node,args[0]]),
 registerInterfaces:(node,args)=>{apply(get,contexts,[rootDocument(node)]).interfaces=args[0];},
 interfaces:node=>backend(node).interfaces,nodeType:node=>readers.info(node)[0],stamp:node=>readers.stamp(node),snapshot,
 value:(node,args)=>{checked(node,args[1]);const value=readers.value(node),bytes=utf8Bytes(value);if(bytes>args[0])throw xpathError('NotSupportedError','XPath text exceeds its byte budget');return [value,bytes];},
 materialize:(node,args)=>{checked(node,args[0]);readers.materialize(node);},
 resultNode:(node,args)=>{checked(node,args[0]);return readers.materialize(node);},
};
// Operation names come only from the fixed, private facade source.
function native(operation,node,...args){return handlers[operation](node,args);}
function checked(node,stamp){if(readers.stamp(node)!==stamp)throw xpathError('InvalidStateError','XPath document changed during evaluation');}
const codeAt=String.prototype.charCodeAt;
function utf8Bytes(value){let bytes=0;for(let i=0;i<value.length;i++){const ch=apply(codeAt,value,[i]);if(ch<128)bytes++;else if(ch<2048)bytes+=2;else if(ch>=0xd800&&ch<=0xdbff&&i+1<value.length){const next=apply(codeAt,value,[i+1]);if(next>=0xdc00&&next<=0xdfff){bytes+=4;i++;}else bytes+=3;}else bytes+=3;}return bytes;}
function list(...values){setPrototype(values,null);return values;}
function snapshotRoot(node){
 let root=readers.anchor(node),depth=0;
 while(readers.parent(root)){if(++depth>128)throw xpathError('NotSupportedError','XPath context depth exceeds its budget');root=readers.parent(root);}
 return root;
}
function snapshotAttributes(current,index,nodes,rows){
 let bytes=0;
  const attrs=readers.attributes(current),ids=list();
  for(let i=0;i<attrs.length;i++){
  if(nodes.length>=4096)throw xpathError('NotSupportedError','XPath attributes exceed the node budget');
  const ticket=attrs[i],attribute=readers.info(ticket);bytes+=utf8Bytes(attribute[1])+utf8Bytes(attribute[2])+utf8Bytes(attribute[3]??'');
  apply(push,ids,[nodes.length]);apply(push,nodes,[ticket]);apply(push,rows,[list(attribute[0],attribute[1],attribute[2],attribute[3],attribute[4],null,null,list(),index,false)]);
  }
 return {ids,bytes};
}
function snapshotContext(nodes,node){
 let context=-1;for(let i=0;i<nodes.length;i++)if(readers.same(nodes[i],node)){context=i;break;}
 if(context<0)throw xpathError('NotSupportedError','XPath context is outside the supported tree');
 return context;
}
function snapshotNodeOverBudget(seen,current,level,nodes){return apply(setHas,seen,[current])||level>128||nodes.length>=4096;}
function snapshot(node){
 const doc=readers.owner(node),root=snapshotRoot(node);
 const stack=list(list(doc,null,0)),nodes=list(),rows=list(),seen=new SafeSet();let bytes=0;
 if(root!==doc)apply(push,stack,[list(root,null,0)]);
 while(stack.length){
  const frame=apply(pop,stack,[]),current=frame[0],parent=frame[1],level=frame[2];
  if(snapshotNodeOverBudget(seen,current,level,nodes))throw xpathError('NotSupportedError','XPath tree exceeds its node/depth budget');
  apply(setAdd,seen,[current]);const index=nodes.length,info=readers.info(current);apply(push,nodes,[current]);apply(push,rows,[null]);
  bytes+=utf8Bytes(info[1])+utf8Bytes(info[2])+utf8Bytes(info[3]??'');
  const {ids,bytes:attributeBytes}=snapshotAttributes(current,index,nodes,rows);bytes+=attributeBytes;
  if(bytes>1048576)throw xpathError('NotSupportedError','XPath metadata exceeds its byte budget');
  rows[index]=list(info[0],info[1],info[2],info[3],info[4],null,parent,ids,null,readers.shadow(current));
  const children=readers.children(current);
  if(nodes.length+stack.length+children.length>4096)throw xpathError('NotSupportedError','XPath tree exceeds its node budget');
  for(let i=children.length-1;i>=0;i--)apply(push,stack,[list(children[i],index,level+1)]);
 }
 const context=snapshotContext(nodes,node);
 return {__proto__:null,nodes,rows:apply(stringify,undefined,[rows]),context,stamp:readers.stamp(node),remaining:1048576-bytes};
}
function backend(doc){
 if(!readers.document(doc))throw new HostTypeError('Illegal invocation');
 doc=rootDocument(doc);let record=apply(get,contexts,[doc]);if(record)return record;
 if(!host)throw xpathError('NotSupportedError','XPath requires the Node private-context backend on this target');
 const target={__proto__:null,document:doc,TypeError:HostTypeError,Document:{prototype:create(null)}};
 const calls=list(),context=host.createContext(create(null),{__proto__:null,codeGeneration:{__proto__:null,strings:false,wasm:false}}),privateErrors=new SafeSet();
 const errorPrototypes=apply(host.run,new host.Script('[Error.prototype,TypeError.prototype,RangeError.prototype,ReferenceError.prototype,SyntaxError.prototype,EvalError.prototype,URIError.prototype]'),[context]);
 for(let i=0;i<errorPrototypes.length;i++)apply(setAdd,privateErrors,[errorPrototypes[i]]);
 apply(weakAdd,privateTypeErrors,[errorPrototypes[1]]);
 const invoke=new host.Script('__xpathInvoke()', {__proto__:null,filename:'turbo-dom.xpath-entry.js'});
 const enter=(fn,self,args,newTarget)=>{
  apply(push,calls,[{__proto__:null,fn,self,args,newTarget}]);
  try{return apply(host.run,invoke,[context,{__proto__:null,timeout:1000,displayErrors:false}]);}catch(error){
   if(host.isNativeError(error)&&apply(setHas,privateErrors,[prototypeOf(error)])){
    const code=ownValue(error,'code');
    throw xpathError('NotSupportedError',code==='ERR_SCRIPT_EXECUTION_TIMEOUT'?'XPath evaluation exceeded its 1000ms deadline':'XPath private backend failed');
   }
   throw error;
  }finally{apply(pop,calls,[]);}
 };
 const make=(fn,name,length,constructor)=>{
  const value=constructor?function(...args){return enter(fn,this,args,new.target);} : {method(...args){return enter(fn,this,args);}}.method;
  define(value,'name',{__proto__:null,value:name,configurable:true});define(value,'length',{__proto__:null,value:length,configurable:true});return value;
 };
 context.__xpathInvoke=()=>{const call=calls[calls.length-1];return call.newTarget?construct(call.fn,call.args,call.newTarget):apply(call.fn,call.self,call.args);};
 context.__xpathTarget=target;context.__xpathNative=native;context.__tsNs={makeNativeFunction:make,DOMException:PublicException};
 record={__proto__:null,target,interfaces:null,context};apply(set,contexts,[doc,record]);
 try {
  const provider=apply(host.read,undefined,[host.provider,'utf8']);
  apply(host.run,new host.Script('(function(){const exports={};const document=undefined;'+provider+';globalThis.__xpathProvider=exports;})();',{__proto__:null,filename:host.provider}),[context,{__proto__:null,timeout:1000,displayErrors:false}]);
  apply(host.run,new host.Script(apply(host.read,undefined,[host.facade,'utf8']),{__proto__:null,filename:host.facade}),[context,{__proto__:null,timeout:1000,displayErrors:false}]);
 }catch(error){apply(remove,contexts,[doc]);throw error;}
 return record;
}
export function xpathConstructor(doc,name){if(name!=='XPathResult'&&name!=='XPathExpression'&&name!=='XPathEvaluator')throw new HostTypeError('Unknown XPath interface');return host?backend(doc).target[name]:undefined;}
export function evaluateXPath(doc,args){return apply(backend(doc).target.Document.prototype.evaluate,doc,args);}
export function createXPathExpression(doc,args){return apply(backend(doc).target.Document.prototype.createExpression,doc,args);}

const support=Object.freeze({available:!!host,backend:host?'node-private-context':null,reason:host?null:'Node vm/fs backend unavailable',nodeLimit:4096,depthLimit:128,valueByteLimit:1048576,operationLimit:200000,deadlineMs:1000});
export function getXPathSupport(){return support;}
