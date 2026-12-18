import { pathToFileURL } from 'node:url';
import { performance } from 'node:perf_hooks';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
const runtime=process.argv[2] ? pathToFileURL(process.argv[2]) : new URL('../../../../src/runtime/index.mjs',import.meta.url);
const {createEnvironment}=await import(runtime.href), env=createEnvironment();
const median=values=>values.sort((a,b)=>a-b)[values.length>>1];
const sample=fn=>{
  for(let i=0;i<100;i++)fn();
  const rounds=[];
  for(let r=0;r<7;r++){const start=performance.now();for(let i=0;i<5000;i++)fn();rounds.push((performance.now()-start)/5000);}
  return median(rounds);
};
try {
  const rows=[];
  for(const size of [1,64,512]) {
    const d=env.document.implementation.createDocument(null,'root'), root=d.documentElement;
    for(let i=0;i<size;i++) d.insertBefore(d.createComment('before'),root);
    const first=d.createElement('a'), text=d.createTextNode('first'), last=d.createElement('b');
    root.append(first,text);
    for(let i=0;i<size;i++) root.append(d.createTextNode('gap'),d.createComment('gap'));
    root.append(last);
    const operations={existingDocumentElement:()=>d.documentElement,existingElementNextSibling:()=>first.nextElementSibling};
    if('children' in d)Object.assign(operations,{documentChildren:()=>d.children.length,documentFirst:()=>d.firstElementChild,documentLast:()=>d.lastElementChild,documentCount:()=>d.childElementCount,textNext:()=>text.nextElementSibling});
    for(const [operation,fn]of Object.entries(operations))rows.push({size,operation,ms:sample(fn)});
  }
  console.log(JSON.stringify({node:process.version,runtime:runtime.href,sourceSha256:createHash('sha256').update(readFileSync(new URL('./dom.mjs',runtime))).digest('hex'),note:'Seven medians of5000 scalar reads after100 warmups. Existing methods allow before/after comparison. Newly added getters have no old implementation; Element sibling and Document.documentElement are local references. Size controls leading Document comments and pairs of non-element siblings.',rows},null,2));
} finally {env.reset();}
