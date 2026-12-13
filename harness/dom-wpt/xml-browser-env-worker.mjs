// Reviewed synchronous XML fixtures: the native host parses the original bytes.
import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve, sep } from 'node:path';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { documentScripts } from './browser-env-document.mjs';
import { makeDocumentProbe } from './nodes-document-worker.mjs';
import { assertSynchronousSource } from './generated-window.mjs';
import { NODE_XML_BROWSER_ENV_CASES, NODE_XML_BROWSER_ENV_BLOBS } from './cohorts/nodes-xml.mjs';

function within(root, item) {
  const path = realpathSync(resolve(root, item));
  if (!path.startsWith(root + sep)) throw new Error('resource outside WPT root');
  return path;
}
function decodeXml(bytes) {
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
function scriptsForXml(text) {
  if ([...text.matchAll(/<!--[\s\S]*?-->/g)].some(([comment]) => /<script\b/i.test(comment))) throw new Error('script in XML comment unsupported');
  const scripts = documentScripts(text);
  return scripts.map(({source, inline}) => {
    if (source) return {source, inline:''};
    const trimmed = inline.trim();
    if (trimmed.startsWith('<![CDATA[') && trimmed.endsWith(']]>')) return {source:null, inline:trimmed.slice(9,-3)};
    if (inline.includes('&') || inline.includes('<')) throw new Error('XML script entities or mixed content unsupported');
    return {source:null, inline};
  });
}
function unsupported(file, reason) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason,results:[]})); }
function cli([rootArg,file,executable]) {
  if (!rootArg || !file || !executable) throw new Error('usage: xml-browser-env-worker.mjs WPT_ROOT SOURCE DOCUMENT_PROBE');
  if (!NODE_XML_BROWSER_ENV_CASES.includes(file)) return unsupported(file, 'XML fixture not reviewed');
  const root = realpathSync(rootArg), bytes = readFileSync(within(root,file));
  if (createHash('sha256').update(bytes).digest('hex') !== NODE_XML_BROWSER_ENV_BLOBS[file]) return unsupported(file, 'XML fixture bytes changed since review');
  let blocks;
  try { blocks = scriptsForXml(decodeXml(bytes)); } catch(error) { return unsupported(file,error.message); }
  const scripts = [];
  for (const {source,inline} of blocks) {
    if (source === '/resources/testharnessreport.js') continue;
    const item = !source ? null : source.startsWith('/') ? source.slice(1) : join(dirname(file),source);
    const script = item ? readFileSync(within(root,item),'utf8') : inline;
    if (source !== '/resources/testharness.js') {
      try { assertSynchronousSource(script); } catch(error) { return unsupported(file,error.message); }
    }
    scripts.push(script);
  }
  const dir = mkdtempSync(join(tmpdir(),'turbo-dom-wpt-xml-'));
  try {
    const probe = join(dir,'probe.js'), document = join(dir,'fixture.xml');
    writeFileSync(probe,makeDocumentProbe(scripts)); writeFileSync(document,bytes);
    const mime = file.endsWith('.xml') ? 'application/xml' : 'application/xhtml+xml';
    const run = spawnSync(executable,[probe,document,mime],{encoding:'utf8',timeout:12000,maxBuffer:8*1024*1024});
    if (run.error?.code === 'ETIMEDOUT') { process.stdout.write(JSON.stringify({file,outcome:'timeout',results:[]})); return; }
    if (run.error || run.status !== 0) throw new Error(run.error?.message || run.stderr || `exit ${run.status}`);
    process.stdout.write(JSON.stringify({file,host:run.stderr.trim(),...JSON.parse(run.stdout)}));
  } finally { rmSync(dir,{recursive:true,force:true}); }
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) cli(process.argv.slice(2));
