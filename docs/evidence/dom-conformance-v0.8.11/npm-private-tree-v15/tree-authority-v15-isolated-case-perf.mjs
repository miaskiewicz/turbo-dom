import {performance} from 'node:perf_hooks';
import {createHash} from 'node:crypto';
import {readFileSync,existsSync} from 'node:fs';
const root=process.argv[2],name=process.argv[3];
const {createEnvironment}=await import(root+'/src/runtime/index.mjs');
const {document}=createEnvironment('<!doctype html><head></head><body></body>',{url:'https://example.test/a'});
const left=document.createElement('section'),right=document.createElement('section'),element=document.createElement('div');document.body.append(left,right);
for(let i=0;i<16;i++)element.setAttribute('data-'+i,''+i);
let action,count;
if(name==='write16'){count=1000000;action=i=>{element.setAttribute('data-0',''+i);return 0;};}
else if(name==='plain-match16'){count=1000000;action=()=>element.matches('[data-15="15"]')?1:0;}
else if(name==='any-ns-match16'){count=1000000;action=()=>element.matches('[*|data-15="15"]')?1:0;}
else if(name==='serialize16'){count=10000;action=()=>element.outerHTML.length;}
else if(name==='append-remove'){count=100000;action=()=>{left.appendChild(element);left.removeChild(element);return 0;};}
else if(name==='move'){count=100000;action=()=>{left.appendChild(element);right.appendChild(element);return 0;};}
else throw Error('Unknown case');
let sink=0;for(let i=0;i<Math.min(count,30000);i++)sink+=action(i);
const samples=[];for(let sample=0;sample<5;sample++){const start=performance.now();for(let i=0;i<count;i++)sink+=action(i);samples.push(performance.now()-start);}
const sources=Object.fromEntries(['dom.mjs','collections.mjs','selectors.mjs','html-serialize.mjs','url-reflection.mjs','dom-rect.mjs','attribute-match-value.mjs','window-url-state.mjs'].map(file=>[file,existsSync(root+'/src/runtime/'+file)?createHash('sha256').update(readFileSync(root+'/src/runtime/'+file)).digest('hex'):null]));
console.log(JSON.stringify({root,name,sources,node:process.version,domSha256:createHash('sha256').update(readFileSync(root+'/src/runtime/dom.mjs')).digest('hex'),parserSha256:createHash('sha256').update(readFileSync(root+'/turbo-dom-parser.darwin-arm64.node')).digest('hex'),count,samples,medianMs:[...samples].sort((a,b)=>a-b)[2],observed:[element.outerHTML,left.childNodes.length,right.childNodes.length],sink}));
