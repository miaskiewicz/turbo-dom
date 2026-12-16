import {createHash} from 'node:crypto';
import {NEXT50_CORE_MAIN_SOURCES} from './cohorts/next50-core.mjs';
import {NEXT50_RANGE_DOCUMENT_SOURCES} from './next50-range-document-program.mjs';
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const frozenGet=Map.prototype.get,apply=Reflect.apply;
const nodeSources=Object.freeze({
  ...NEXT50_CORE_MAIN_SOURCES,
  ...NEXT50_RANGE_DOCUMENT_SOURCES,
  "dom/nodes/Element-classlist.html": {
    "sha256": "66b3e27f92b05079e662a4cbb5b1d0b2949824f8efa7c807cf72e30a57d569c4",
    "count": 1420,
    "namesSha256": "a18344328ca950b0ec7e902b0d3c38fc86bc8881ef581572ab673e72024923d6",
    "program": [
      {
        "kind": "inline",
        "path": "dom/nodes/Element-classlist.html#inline-0",
        "sha256": "0c87dcc8c6e62c38c58e120db193f1f5f29475f98eb194cce899859928cf1067"
      }
    ],
    "helpers": {},
    "programSha256": "2cf4d0d332a53b5e4c8add6b95f5ab5abb9f46885e5edbdb8ee839c4d5cdeb61"
  },
  "dom/nodes/Node-insertBefore.html": {
    "sha256": "112f48c4720212da3fa8ac41d450dd72d0a478b856c4f3cd20d4f217f78ad05d",
    "count": 40,
    "namesSha256": "04aafbc73898fcf1aca172a7363d4cc17e90002eb4eaa8171299a503e2b00451",
    "program": [
      {
        "kind": "inline",
        "path": "dom/nodes/Node-insertBefore.html#inline-0",
        "sha256": "b8874eef84868026940b286b2fe47a059f6c931401a3dd208abe74309372dbda"
      },
      {
        "kind": "helper",
        "path": "dom/nodes/pre-insertion-validation-notfound.js",
        "sha256": "1e1f090cc205d301aaab57b7b40c23573097400f4f5ae91a232f9528baafd542"
      },
      {
        "kind": "helper",
        "path": "dom/nodes/pre-insertion-validation-hierarchy.js",
        "sha256": "bfec5a1f731250895220a0d175e951553a8e77cd7ae0b2e953c53c1c3d44de28"
      },
      {
        "kind": "inline",
        "path": "dom/nodes/Node-insertBefore.html#inline-1",
        "sha256": "b014b31c5792ed1e6c885aeedfeb315dc467a606b07c4e1e052a3ff64af37b1e"
      }
    ],
    "helpers": {
      "dom/nodes/pre-insertion-validation-notfound.js": "1e1f090cc205d301aaab57b7b40c23573097400f4f5ae91a232f9528baafd542",
      "dom/nodes/pre-insertion-validation-hierarchy.js": "bfec5a1f731250895220a0d175e951553a8e77cd7ae0b2e953c53c1c3d44de28"
    },
    "programSha256": "4de2596770b0fc644c6a9fca7c6c7f2831c4b13404b66033f9b42cdab0330276"
  },
  "dom/nodes/Node-replaceChild.html": {
    "sha256": "76563c92fecbc343b2a491fe92bade807833514f883f272006438d36b176c60d",
    "count": 29,
    "namesSha256": "6d33593c513d35149b146a1b4b9022f2e03580bfc2e452f8d378e0297638ff57",
    "program": [
      {
        "kind": "inline",
        "path": "dom/nodes/Node-replaceChild.html#inline-0",
        "sha256": "23ca86bb776a920131fb73e248dedcb2371946910d5668a62e724d75a79a73bb"
      },
      {
        "kind": "helper",
        "path": "dom/nodes/pre-insertion-validation-notfound.js",
        "sha256": "1e1f090cc205d301aaab57b7b40c23573097400f4f5ae91a232f9528baafd542"
      },
      {
        "kind": "inline",
        "path": "dom/nodes/Node-replaceChild.html#inline-1",
        "sha256": "c2c645ccc47d602ff9dc9487a785d5dccf441b275634e21d94d378c38d597b97"
      }
    ],
    "helpers": {
      "dom/nodes/pre-insertion-validation-notfound.js": "1e1f090cc205d301aaab57b7b40c23573097400f4f5ae91a232f9528baafd542"
    },
    "programSha256": "e98879b2d88a8366b79efdf9ade68ec456537de30222514591607d7143292693"
  }
});
for(const entry of Object.values(nodeSources)){Object.freeze(entry.helpers);for(const step of entry.program)Object.freeze(step);Object.freeze(entry.program);Object.freeze(entry);}
export const NODE_SAME_REALM_SOURCES=nodeSources;
// Preserve every original script boundary and helper's authored position.
export function nodeSameRealmProgram(file,source,frozen) {
 const entry=NODE_SAME_REALM_SOURCES[file];
 if(!entry || sha(source)!==entry.sha256)throw Error('node fixture source changed');
 const steps=[];let inline=0;
 for(const [,attributes,text]of source.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)){
  const match=/\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i.exec(attributes);
  if(match){
   const src=match[1]??match[2]??match[3],url=new URL(src,'http://wpt/'+file),path=url.pathname.slice(1);
   if(url.origin!=='http://wpt' || url.search || url.hash)throw Error('node helper URL changed');
   if(path==='resources/testharness.js'||path==='resources/testharnessreport.js')continue;
   const bytes=apply(frozenGet,frozen,['/'+path]);
   if(!Object.hasOwn(entry.helpers,path)||!bytes||sha(bytes)!==entry.helpers[path])throw Error('node helper bytes changed');
   const text=bytes.toString('utf8');if(sha(text)!==entry.helpers[path])throw Error('node helper decoded bytes changed');
   steps.push({kind:'helper',path,sha256:sha(text),source:text});
  }else steps.push({kind:'inline',path:file+'#inline-'+inline++,sha256:sha(text),source:text});
 }
 const metadata=steps.map(({kind,path,sha256})=>({kind,path,sha256}));
 if(sha(JSON.stringify(metadata))!==entry.programSha256)throw Error('node original script program changed');
 return steps;
}
