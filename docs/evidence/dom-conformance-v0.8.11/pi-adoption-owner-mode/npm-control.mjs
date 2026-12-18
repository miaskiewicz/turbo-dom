import {pathToFileURL} from 'node:url';
import {resolve} from 'node:path';
const {createEnvironment}=await import(pathToFileURL(resolve(process.argv[2],'src/runtime/index.mjs')));
const records=[];
for(const [sourceMode,targetMode,label]of [['chrome-158','spec','chrome-to-spec'],['spec','chrome-158','spec-to-chrome']]){
 const document=createEnvironment(undefined,{domConformance:sourceMode}).document;
 const targetDocument=createEnvironment(undefined,{domConformance:targetMode}).document;
 const acceptsReplacement=doc=>{try{doc.createProcessingInstruction('\ufffd','');return true;}catch(error){if(error.name!=='InvalidCharacterError')throw error;return false;}};
 const modes={source:acceptsReplacement(document),target:acceptsReplacement(targetDocument)};
 const rows=[];
 for(const op of ['adoptNode','importNode'])for(const warm of [false,true]){
  const pi=document.createProcessingInstruction('x','a="x\ty"');const before=warm?pi.getAttribute('a'):null;
  const result=targetDocument[op](pi);
  rows.push({op,warm,before,data:result.data,value:result.getAttribute('a'),sourceValue:pi.getAttribute('a'),same:result===pi,owner:result.ownerDocument===targetDocument});
 }
 records.push({label,modes,rows});
}
console.log(JSON.stringify(records,null,2));
