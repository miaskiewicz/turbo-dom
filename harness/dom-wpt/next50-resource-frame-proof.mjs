import {validNext50FrameLoadOrder} from './next50-blank-frames.mjs';
import {expectedPiAcceptance} from './conformance-mode.mjs';
import {NEXT50_RESOURCE_FRAME_SOURCES,NEXT50_FRAME_NAVIGATIONS} from './next50-resource-frames.mjs';
import {NEXT50_FRAME_METADATA} from './next50-frame-metadata.mjs';
const controls=['independentWindow','independentDocument','independentNode','independentObject','independentTypeError','evalRealm','defaultView','frameElement','framesAlias','framesIndex','childConformance','retainedNode','retainedImplementation','detachedContentNull'];
const sameDoctype=(actual,expected)=>expected===null?actual===null:actual&&Object.keys(actual).length===3&&['name','publicId','systemId'].every(key=>actual[key]===expected[key]);
export function validNext50ResourceFrameHost(engine,row,mode){
 if(!['npm','browserEnv'].includes(engine)||!Object.hasOwn(NEXT50_RESOURCE_FRAME_SOURCES,row.file))return true;
 const host=row.frameHost,proof=host?.proof,root=host?.rootDocument;
 if(host?.model!==(engine==='npm'?'vm-same-origin-resource-frame':'native-same-origin-resource-frame')||!proof||Object.keys(proof).length!==controls.length+1||!controls.every(key=>proof[key]===true)||proof.rootPiAccepted!==expectedPiAcceptance(mode))return false;
 const mime=row.file.endsWith('.xhtml')?'application/xhtml+xml':'text/html';
 const documentURL='http://wpt.invalid/'+row.file;
 if(root?.mimeType!==mime||root.documentURL!==documentURL||root.namespace!=='http://www.w3.org/1999/xhtml'||root.constructorName!==(mime==='text/html'?'HTMLDocument':'XMLDocument')||root.compatMode!=='CSS1Compat')return false;
 const expected=NEXT50_FRAME_NAVIGATIONS[row.file],seen=new Set();
 if(!Array.isArray(host.responses)||host.responses.length!==Object.keys(expected).length||!validNext50FrameLoadOrder(host.loadOrder,{childLoads:Object.keys(expected).length,discarded:1}))return false;
 for(const response of host.responses){
  let url;try{url=new URL(response.url);}catch{return false;}
  const path=url.pathname.slice(1),target=expected[path],metadata=NEXT50_FRAME_METADATA['/'+path];
  if(url.origin!=='http://wpt.invalid'||url.search||seen.has(path)||!target||!metadata||response.documentURL!==response.url||response.conformanceAccepted!==expectedPiAcceptance(mode)||response.sha256!==target.sha256||response.mimeType!==target.mimeType||response.sha256!==metadata.sha256||response.mimeType!==metadata.mimeType||response.compatMode!==metadata.compatMode||!sameDoctype(response.doctype,metadata.doctype))return false;
  if(path.endsWith('ParentNode-querySelector-All-content.html')&&url.hash!=='#target')return false;
  seen.add(path);
 }
 return Object.keys(expected).every(path=>seen.has(path));
}
