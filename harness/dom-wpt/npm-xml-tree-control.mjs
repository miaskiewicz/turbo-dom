// Compare exact reviewed XML trees, including attribute namespaces, before scripts run.
import { createHash } from 'node:crypto';
import { createServer } from 'node:http';
import { readFileSync, realpathSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { NPM_XML_CASES } from './cohorts/npm-xml.mjs';
import { NODE_XML_BROWSER_ENV_BLOBS } from './cohorts/nodes-xml.mjs';
import { parserFiles,parserHashes,validParserHashes } from './npm-xml-worker.mjs';
import { createXmlEnvironment } from './npm-xml-host.mjs';
import { decodeXml } from './xml-browser-env-worker.mjs';
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const CHROME='61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97';
function snapshot(node) {return [node.nodeType,node.nodeName,node.namespaceURI??null,node.nodeValue??null,node.attributes?Array.from(node.attributes,a=>[a.name,a.value,a.namespaceURI??null,a.localName,a.prefix??null]).sort((a,b)=>a[0].localeCompare(b[0])):[],Array.from(node.childNodes??[],snapshot)]}
async function main([root,chrome,playwright]) {
 if(!root||!chrome||!playwright)throw Error('usage: npm-xml-tree-control WPT_ROOT CHROME PLAYWRIGHT_DIR');
 root=realpathSync(root);chrome=realpathSync(chrome);
 if(sha(readFileSync(chrome))!==CHROME)throw Error('Chrome executable does not match pin');
 const files=parserFiles();if(!validParserHashes(parserHashes(files)))throw Error('XML parser dependency mismatch');
 const sources=new Map();for(const file of NPM_XML_CASES){const bytes=readFileSync(resolve(root,file));if(sha(bytes)!==NODE_XML_BROWSER_ENV_BLOBS[file])throw Error(`XML fixture changed: ${file}`);sources.set('/'+file,bytes)}
 const {SaxesParser}=await import('saxes');if(!validParserHashes(parserHashes(files)))throw Error('XML parser changed');
 const {chromium}=createRequire(resolve(playwright,'package.json'))('playwright-core');let unexpected=false;
 const server=createServer((req,res)=>{const path=new URL(req.url,'http://127.0.0.1').pathname;if(path==='/favicon.ico'){res.writeHead(204);res.end();return}const bytes=sources.get(path);if(!bytes){unexpected=true;res.writeHead(404);res.end();return}res.setHeader('content-type',path.endsWith('.xml')?'application/xml':'application/xhtml+xml');res.setHeader('Content-Security-Policy',"script-src 'none'");res.end(bytes)});
 await new Promise(ok=>server.listen(0,'127.0.0.1',ok));let browser;
 try {
  browser=await chromium.launch({executablePath:chrome,headless:true});const page=await browser.newPage(),results=[];
  for(const file of NPM_XML_CASES){const url=`http://127.0.0.1:${server.address().port}/${file}`;await page.goto(url,{waitUntil:'load'});const reference=await page.evaluate(()=>{function snapshot(node){return [node.nodeType,node.nodeName,node.namespaceURI??null,node.nodeValue??null,node.attributes?Array.from(node.attributes,a=>[a.name,a.value,a.namespaceURI??null,a.localName,a.prefix??null]).sort((a,b)=>a[0].localeCompare(b[0])):[],Array.from(node.childNodes??[],snapshot)]}return snapshot(document)});const env=createXmlEnvironment(decodeXml(sources.get('/'+file)),file.endsWith('.xml')?'application/xml':'application/xhtml+xml',url,SaxesParser);const actual=snapshot(env.document);env.reset();results.push({file,equal:JSON.stringify(reference)===JSON.stringify(actual)});}
  if(unexpected||!validParserHashes(parserHashes(files)))throw Error('unexpected resource or changed parser');
  console.log(JSON.stringify({browser:browser.version(),model:'scripts-blocked-attributes-with-namespace',results}));
  if(results.some(result=>!result.equal))process.exitCode=1;
 } finally {if(browser)await browser.close();server.closeAllConnections();server.close()}
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url))await main(process.argv.slice(2));
