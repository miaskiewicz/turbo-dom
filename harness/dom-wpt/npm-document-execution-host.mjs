import {registerDocumentExecutionHost} from '../../src/runtime/document-execution-host.mjs';
import {Node,Element,customElementTreeLocalName,customElementTreeNamespace} from '../../src/runtime/dom.mjs';
import {windowErrorReporter} from '../../src/runtime/error-reporting.mjs';
const apply=Reflect.apply,first=Object.getOwnPropertyDescriptor(Node.prototype,'firstChild').get,next=Object.getOwnPropertyDescriptor(Node.prototype,'nextSibling').get,text=Object.getOwnPropertyDescriptor(Node.prototype,'textContent').get,connected=Object.getOwnPropertyDescriptor(Node.prototype,'isConnected').get;
const hasInstance=Element[Symbol.hasInstance];
const getAttribute=Element.prototype.getAttributeNS,add=Element.prototype.addEventListener,remove=Element.prototype.removeEventListener;
const mapGet=Map.prototype.get,mapSet=Map.prototype.set,mapDelete=Map.prototype.delete;
const weakGet=WeakMap.prototype.get,weakSet=WeakMap.prototype.set,weakHas=WeakSet.prototype.has,weakAdd=WeakSet.prototype.add;
export function installDocumentExecutionHost(env,{execute,compileHandler}){
 const started=new WeakSet(),handlers=new WeakMap(),report=windowErrorReporter(env.window),counts={scripts:0,handlers:0};
 const isScript=node=>apply(hasInstance,Element,[node])&&customElementTreeLocalName(node)==='script'&&customElementTreeNamespace(node)==='';
 const walk=(nodes,visit)=>{for(let i=0;i<nodes.length;i++){const node=nodes[i];visit(node);for(let child=apply(first,node,[]);child;child=apply(next,child,[]))walk([child],visit);}};
 const mark=nodes=>walk(nodes,node=>{if(isScript(node))apply(weakAdd,started,[node]);});
 const prepareHandler=(node,name)=>{
  if(!name.startsWith('on')||name.length<3)return;
  let records=apply(weakGet,handlers,[node]);if(!records){records=new Map();apply(weakSet,handlers,[node,records]);}
  const previous=apply(mapGet,records,[name]);if(previous)apply(remove,node,[name.slice(2),previous]);apply(mapDelete,records,[name]);
  const source=apply(getAttribute,node,[null,name]);if(source===null)return;
  let compiled;try{compiled=compileHandler(source,node,env.document,env.window);}catch(error){report(error);return;}
  const listener=function(event){try{const result=apply(compiled,this,[event]);if(result===false)event.preventDefault();}catch(error){report(error);}};
  apply(mapSet,records,[name,listener]);apply(add,node,[name.slice(2),listener]);counts.handlers++;
 };
 mark([env.document]);
 const unregister=registerDocumentExecutionHost(env.document,{
  parsed:mark,
  cloned(source,clone){if(isScript(source)&&apply(weakHas,started,[source]))apply(weakAdd,started,[clone]);},
  inserted(nodes){const candidates=[];walk(nodes,node=>{if(isScript(node))candidates[candidates.length]=node;});for(let index=0;index<candidates.length;index++){const node=candidates[index];
   if(!isScript(node)||!apply(connected,node,[])||apply(weakHas,started,[node]))continue;
   const src=apply(getAttribute,node,[null,'src']),type=apply(getAttribute,node,[null,'type']);
   if(src!==null)throw Error('External script requires a resource loader');
   if(type!==null&&type!==''&&!/^(?:text|application)\/(?:java|ecma)script$/i.test(type))continue;
   apply(weakAdd,started,[node]);counts.scripts++;try{execute(apply(text,node,[]));}catch(error){report(error);}
  }},
  attribute(node,name){prepareHandler(node,name);},
 });
 // Initial authored handler bodies are already parsed when the host attaches.
 const elements=env.document.querySelectorAll('*');
 for(let i=0;i<elements.length;i++){const node=elements[i],attrs=node.attributes;for(let j=0;j<attrs.length;j++)if(attrs[j].namespaceURI===null)prepareHandler(node,attrs[j].name);}
 return {model:'document-scoped-inline-execution',counts,dispose:unregister};
}
