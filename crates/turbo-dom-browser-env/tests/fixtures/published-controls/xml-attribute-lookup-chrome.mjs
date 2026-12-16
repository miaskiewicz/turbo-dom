// Capture the XML attribute lookup reference with the pinned Chrome executable.
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here=dirname(fileURLToPath(import.meta.url)), root=resolve(here,'../../..');
const args=process.argv.slice(2), option=name=>{const i=args.indexOf(name);return i<0?undefined:args[i+1];};
const chrome=option('--chrome'), out=option('--out');
if(!chrome || !out) throw Error('Pass --chrome PATH and --out NEW_FILE');
const hash=bytes=>createHash('sha256').update(bytes).digest('hex');
const pin=JSON.parse(readFileSync(join(root,'scripts/agent/chrome-oracle-pin.json'),'utf8'));
const chromeSha256=hash(readFileSync(chrome));
if(chromeSha256!==pin.executable_sha256) throw Error('Chrome executable SHA-256 disagrees with pin');
const version=execFileSync(chrome,['--version'],{encoding:'utf8'}).match(/\b(\d+\.\d+\.\d+\.\d+)\b/)?.[1];
if(version!==pin.version) throw Error('Chrome version disagrees with pin');
const source=readFileSync(join(root,'crates/turbo-dom-browser-env/src/xml_attribute_lookup_probe.js'),'utf8');
const code=Buffer.from(source).toString('base64'), dir=mkdtempSync(join(tmpdir(),'turbo-dom-attr-lookup-control-'));
try {
 const page=join(dir,'control.html');
 writeFileSync(page,`<!doctype html><body><script>const s=new TextDecoder().decode(Uint8Array.from(atob('${code}'),c=>c.charCodeAt(0)));document.body.textContent=btoa(unescape(encodeURIComponent(JSON.stringify(eval(s)))))</script></body>`);
 const args=['--headless','--disable-gpu','--no-sandbox','--use-mock-keychain','--password-store=basic',`--user-data-dir=${join(dir,'profile')}`,'--dump-dom',`file://${page}`];
 const dom=execFileSync(chrome,args,{encoding:'utf8',timeout:60000,maxBuffer:1024*1024,stdio:['ignore','pipe','pipe']});
 const encoded=dom.match(/<body>([A-Za-z0-9+/=]+)<\/body>/)?.[1];if(!encoded)throw Error('Missing Chrome control result');
 const result=JSON.parse(Buffer.from(encoded,'base64').toString('utf8'));
 writeFileSync(resolve(out),JSON.stringify({browserVersion:version,chromeSha256,sourceSha256:hash(source),collectorSha256:hash(readFileSync(fileURLToPath(import.meta.url))),result},null,2)+'\n',{flag:'wx'});
} finally {rmSync(dir,{recursive:true,force:true});}
