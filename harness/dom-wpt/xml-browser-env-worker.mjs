import {nativeAssertionData} from './native-assertion-delivery.mjs';
import { snapshotResources } from './resource-snapshot.mjs';
// Reviewed synchronous XML fixtures: the native host parses the original bytes.
import { mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { documentScripts } from './browser-env-document.mjs';
import { makeDocumentProbe } from './nodes-document-worker.mjs';
import { assertSynchronousSource } from './generated-window.mjs';
import { XML_CONTAINS_SOURCE } from './cohorts/npm-xml.mjs';
import { NODE_XML_BROWSER_ENV_CASES, NODE_XML_BROWSER_ENV_BLOBS } from './cohorts/nodes-xml.mjs';

export function decodeXml(bytes) {
  let label = 'utf-8';
  if (bytes[0] === 0xff && bytes[1] === 0xfe) label = 'utf-16le';
  else if (bytes[0] === 0xfe && bytes[1] === 0xff) label = 'utf-16be';
  else if (bytes[0] === 0 && bytes[1] === 0x3c && bytes[2] === 0 && bytes[3] === 0x3f) label = 'utf-16be';
  else if (bytes[0] === 0x3c && bytes[1] === 0 && bytes[2] === 0x3f && bytes[3] === 0) label = 'utf-16le';
  else if (!(bytes[0] === 0xef && bytes[1] === 0xbb && bytes[2] === 0xbf)) {
    const head = bytes.subarray(0, 512).toString('latin1');
    const declaration = /^<\?xml\s+([^?]*)\?>/.exec(head);
    const encoding = declaration && /\bencoding\s*=\s*(['"])([^'"]+)\1/.exec(declaration[1]);
    if (encoding) label = encoding[2];
  }
  return new TextDecoder(label, {fatal:true}).decode(bytes);
}
export function xmlScriptText(inline) {
  const decode = text => {
    if (text.includes('<') || /&(?!(?:amp|lt|gt|apos|quot|#[0-9]+|#x[0-9a-fA-F]+);)/.test(text)) throw new Error('unsupported XML script entity');
    return text.replace(/&(amp|lt|gt|apos|quot|#[0-9]+|#x[0-9a-fA-F]+);/g, (_, name) => {
      const named = {amp:'&',lt:'<',gt:'>',apos:"'",quot:'"'};
      if (Object.hasOwn(named,name)) return named[name];
      const number = name[1] === 'x' ? Number.parseInt(name.slice(2),16) : Number.parseInt(name.slice(1),10);
      if (!Number.isInteger(number) || number < 1 || number > 0x10ffff || (number >= 0xd800 && number <= 0xdfff)) throw new Error('invalid XML character reference');
      return String.fromCodePoint(number);
    });
  };
  let out = '', start = 0;
  while (true) {
    const begin = inline.indexOf('<![CDATA[',start);
    if (begin < 0) return out + decode(inline.slice(start));
    out += decode(inline.slice(start,begin));
    const end = inline.indexOf(']]>',begin + 9);
    if (end < 0) throw new Error('unterminated XML CDATA');
    out += inline.slice(begin + 9,end);
    start = end + 3;
  }
}
export function scriptsForXml(text) {
  // XHTML script elements may use the declared h prefix in an SVG document.
  if (/\bxmlns:h\s*=\s*(["'])http:\/\/www\.w3\.org\/1999\/xhtml\1/.test(text))
    text = text.replace(/(<\/?)(h:script)(?=[\s/>])/g, '$1script');
  if ([...text.matchAll(/<!--[\s\S]*?-->/g)].some(([comment]) => /<script\b/i.test(comment))) throw new Error('script in XML comment unsupported');
  const scripts = documentScripts(text.replace(/<script\b([^<>]*?)\/\s*>/gi, '<script$1></script>'));
  return scripts.map(({source, inline}) => source ? {source,inline:''} : {source:null,inline:xmlScriptText(inline)});
}
const REVIEWED_HELPERS = Object.freeze({
  'dom/nodes/attributes.js':'9a84bd003ff5e9ef28fc8df7183a4e59cc4227ff1281f90f3d8b7222e314bfdf',
  'dom/nodes/Document-createComment-createTextNode.js':'5debcf101d2ac1078017de05437ed1f6201148686b827f7982eb6a72cd124167',
  'dom/nodes/Document-createProcessingInstruction.js':'6fa1cd8c8cf172ff86e130138b8be634d54c53c53bce3bd7135b542007279a65',
});
function unsupported(file, reason) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason,results:[]})); }
function cli([rootArg,file,executable,expectedArg]) {
  if (!rootArg || !file || !executable) throw new Error('usage: xml-browser-env-worker.mjs WPT_ROOT SOURCE DOCUMENT_PROBE');
  if (!NODE_XML_BROWSER_ENV_CASES.includes(file)) return unsupported(file, 'XML fixture not reviewed');
  let snapshot;
  try { snapshot = snapshotResources(rootArg, file, JSON.parse(expectedArg)); }
  catch (error) {
    process.stdout.write(JSON.stringify({file,outcome:'harness-error',reason:`resource snapshot: ${error.message}`,resourceMismatch:true,observedResources:error.observedResources ?? {},resources:error.observedResources ?? {},results:[],complete:null}));
    return;
  }
  const {frozen,observed} = snapshot;
  const bytes = frozen.get('/'+file);
  if (createHash('sha256').update(bytes).digest('hex') !== NODE_XML_BROWSER_ENV_BLOBS[file]) return unsupported(file, 'XML fixture bytes changed since review');
  let blocks;
  try { blocks = scriptsForXml(decodeXml(bytes)); } catch(error) { return unsupported(file,error.message); }
  const scripts = [];
  for (const {source,inline} of blocks) {
    if (source === '/resources/testharnessreport.js') continue;
    const item = !source ? null : source.startsWith('/') ? source.slice(1) : join(dirname(file),source);
    const scriptBytes = item ? frozen.get('/'+item) : null;
    if (item && !scriptBytes) return unsupported(file, 'XML script absent from preflight resource closure');
    const script = item ? scriptBytes.toString('utf8') : inline;
    if (item && !item.startsWith('resources/testharness') && createHash('sha256').update(script).digest('hex') !== REVIEWED_HELPERS[item]) return unsupported(file, 'XML script helper not reviewed or changed');
    if (source !== '/resources/testharness.js') {
      try { assertSynchronousSource(script); } catch(error) { return unsupported(file,error.message); }
    }
    scripts.push(script);
  }
  const dir = mkdtempSync(join(tmpdir(),'turbo-dom-wpt-xml-'));
  try {
    const probe = join(dir,'probe.js'), document = join(dir,'fixture.xml');
    const mime = file.endsWith('.svg') ? 'image/svg+xml' : file.endsWith('.xml') ? 'application/xml' : 'application/xhtml+xml';
    const body=makeDocumentProbe(scripts, file !== XML_CONTAINS_SOURCE, 0, file === XML_CONTAINS_SOURCE);
    const script=`(async()=>{const stringify=JSON.stringify,parse=JSON.parse,mime=${JSON.stringify(mime)},type=document.contentType,root=document.documentElement?.namespaceURI;if(type!==mime || (mime==='image/svg+xml' && root!=='http://www.w3.org/2000/svg'))return stringify({outcome:'unsupported',reason:'native XML document type mismatch',results:[],complete:null});const result=parse(await ${body});result.xmlHost={mime:type,rootNamespace:root,input:'original-xml-bytes'};return stringify(result)})()`;
    writeFileSync(probe,script); writeFileSync(document,bytes);
    const run = spawnSync(executable,[probe,document,mime],{encoding:'utf8',timeout:12000,maxBuffer:8*1024*1024});
    if (run.error?.code === 'ETIMEDOUT') { process.stdout.write(JSON.stringify({file,outcome:'timeout',results:[]})); return; }
    if (run.error || run.status !== 0) throw new Error(run.error?.message || run.stderr || `exit ${run.status}`);
    const data=nativeAssertionData(JSON.parse(run.stdout));
    const classicHost=file===XML_CONTAINS_SOURCE ? {model:'preparsed-document-output-suppressed',contextualFragment:data.contextualFragment} : undefined;
    process.stdout.write(JSON.stringify({file,host:run.stderr.trim(),resources:observed,...(classicHost ? {classicHost} : {}),...data}));
  } finally { rmSync(dir,{recursive:true,force:true}); }
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) cli(process.argv.slice(2));
