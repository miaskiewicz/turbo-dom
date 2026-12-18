import {readFileSync,writeFileSync,unlinkSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {join} from 'node:path';
const root='/private/tmp/turbo-dom-wpt-checkout', worker='harness/dom-wpt/worker.mjs', temp=`harness/dom-wpt/_audit_token_${process.pid}.mjs`;
const hashes={'dom/lists/DOMTokenList-iteration.html':'4364ea98b20bfd3e3689c7f958aa2cc11f01d6af90046ab9e9b76a6dbbd45f8f','resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa','resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae'};
const sha=b=>createHash('sha256').update(b).digest('hex');for(const [f,h] of Object.entries(hashes))if(sha(readFileSync(join(root,f)))!==h)throw Error('resource changed: '+f);
let source=readFileSync(worker,'utf8');if(sha(source)!=='e77a1874902a5463bd4d387137879a79badfcf30a12acf5eb239a27e6a85e0b1')throw Error('worker changed');
const needle='    vm.runInContext(script, context, { filename: name, timeout: 5000 });';if(source.split(needle).length!==2)throw Error('worker shape changed');source=source.replace(needle,'    if (process.env.AUDIT_TOKENLIST_FAULT === "1" && name === file) vm.runInContext(\'Object.defineProperty(Element.prototype,"classList",{configurable:true,get:function(){return []}})\',context,{timeout:5000});\n'+needle);
try {writeFileSync(temp,source,{flag:'wx'});const results={};for(const broken of [false,true]){const env={...process.env,AUDIT_TOKENLIST_FAULT:broken?'1':'0'};const r=spawnSync(process.execPath,[temp,root,'dom/lists/DOMTokenList-iteration.html',JSON.stringify(hashes)],{encoding:'utf8',timeout:20000,env});if(r.status!==0)throw Error(r.stderr);const x=JSON.parse(r.stdout);results[broken?'fault':'normal']={outcome:x.outcome??null,reason:x.reason??null,complete:x.complete,rows:x.results.map(t=>[t.name,t.status])};}console.log(JSON.stringify({hashes,results},null,2));}finally{unlinkSync(temp)}
