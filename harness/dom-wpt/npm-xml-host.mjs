// Build a bounded XML document with npm's DOM classes. This host deliberately
// admits an html doctype with an optional comment-only internal subset.
import {createHarnessDocument} from './npm-conformance-runtime.mjs';
import { createWindow } from '../../src/runtime/window.mjs';

const HTML_NS='http://www.w3.org/1999/xhtml';
export const XML_HOST_MODEL='saxes-preparsed-xml-split-window';
export function createXmlEnvironment(source, mime, url, SaxesParser) {
  if(typeof SaxesParser!=='function') throw Error('XML parser unavailable');
  if(typeof source!=='string' || source.length>1_000_000) throw Error('XML source exceeds host limit');
  if(!['application/xml','application/xhtml+xml','image/svg+xml'].includes(mime)) throw Error('unsupported XML MIME');
  const impl=createHarnessDocument().implementation;
  const document=mime==='application/xhtml+xml'?impl.createDocument(HTML_NS,'html'):mime==='image/svg+xml'?impl.createDocument('http://www.w3.org/2000/svg','svg'):impl.createDocument(null,null);
  if(document.documentElement) document.removeChild(document.documentElement);
  const stack=[document];let nodes=0;
  const parser=new SaxesParser({xmlns:true});
  const append=node=>{if(++nodes>100_000)throw Error('XML node limit');stack.at(-1).appendChild(node)};
  parser.on('doctype',value=>{
    if(!/^html(?:\s*\[\s*(?:<!--[\s\S]*?-->\s*)*\])?\s*$/.test(value.trim()))throw Error('XML DTD is not supported by this host');
    append(impl.createDocumentType('html','',''));
  });
  parser.on('opentag',tag=>{
    if(stack.length>1024)throw Error('XML depth limit');
    const node=document.createElementNS(tag.uri||null,tag.name);
    for(const attr of Object.values(tag.attributes)) {
      node.setAttributeNS(attr.uri||null,attr.name,attr.value);
    }
    append(node);stack.push(node);
  });
  parser.on('closetag',()=>{stack.pop()});
  parser.on('text',text=>{
    if(stack.length===1){if(text.trim())throw Error('text outside XML root');return}
    const parent=stack.at(-1),last=parent.lastChild;
    if(last?.nodeType===3)last.data+=text;else append(document.createTextNode(text));
  });
  parser.on('cdata',text=>append(document.createCDATASection(text)));
  parser.on('comment',text=>append(document.createComment(text)));
  parser.on('processinginstruction',({target,body})=>append(document.createProcessingInstruction(target,body)));
  parser.write(source).close();
  if(stack.length!==1 || !document.documentElement)throw Error('incomplete XML document');
  const host=createWindow(document,{url});
  return {document,window:host.window,globalKeys:host.globalKeys,reset:()=>host.resetGlobals()};
}
