// Run the pinned Chrome control for the bounded Rust core helper.
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { mkdtempSync,readFileSync,rmSync,writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname,join,resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
const here=dirname(fileURLToPath(import.meta.url)),root=resolve(here,'../../..'),args=process.argv.slice(2),option=n=>{const i=args.indexOf(n);return i<0?undefined:args[i+1]};
const chrome=option('--chrome'),out=option('--out');if(!chrome||!out)throw Error('Pass --chrome PATH --out NEW_FILE');
const hash=p=>createHash('sha256').update(readFileSync(p)).digest('hex'),pin=JSON.parse(readFileSync(join(root,'scripts/agent/chrome-oracle-pin.json'),'utf8'));
if(hash(chrome)!==pin.executable_sha256)throw Error('Chrome executable differs from pin');
const version=execFileSync(chrome,['--version'],{encoding:'utf8'}).match(/\b(\d+\.\d+\.\d+\.\d+)\b/)?.[1];if(version!==pin.version)throw Error('Chrome version differs from pin');
const source=join(here,'normalize-bounded-control.js'),dir=mkdtempSync(join(tmpdir(),'turbo-normalize-'));
try {const page=join(dir,'control.html'),code=readFileSync(source).toString('base64');writeFileSync(page,`<!doctype html><body><script>eval(new TextDecoder().decode(Uint8Array.from(atob('${code}'),c=>c.charCodeAt(0))))</script></body>`);
 const args=['--headless','--disable-gpu','--no-sandbox','--use-mock-keychain','--password-store=basic',`--user-data-dir=${join(dir,'profile')}`,'--dump-dom',`file://${page}`];const dom=execFileSync(chrome,args,{encoding:'utf8',timeout:60000,maxBuffer:1024*1024});const encoded=dom.match(/<body>([A-Za-z0-9+/=]+)<\/body>/)?.[1];if(!encoded)throw Error('Missing Chrome output');const results=JSON.parse(Buffer.from(encoded,'base64').toString('utf8'));
 const rec=(type,target,old,removed)=>({type,target,old,removed});const nested=[rec('characterData','x',[68],[]),rec('childList','nested',null,['y'])];
 assert.deepEqual(results.html,{children:['a','nested'],first:[65,66,67],nested:['x'],nestedText:[68,69],records:[rec('childList','root',null,['empty']),rec('characterData','a',[65],[]),rec('childList','root',null,['b']),rec('characterData','a',[65,66],[]),rec('childList','root',null,['c']),...nested]});
 assert.deepEqual(results.xml,{children:['a','c','nested'],first:[55296,65,56320],nested:['x'],nestedText:[68,69],records:[rec('childList','root',null,['empty']),rec('characterData','a',[55296,65],[]),rec('childList','root',null,['b']),...nested]});
 writeFileSync(resolve(out),JSON.stringify({chromeVersion:version,chromeExecutableSha256:pin.executable_sha256,controlSha256:hash(source),collectorSha256:hash(fileURLToPath(import.meta.url)),results},null,2)+'\n',{flag:'wx'});
}finally{rmSync(dir,{recursive:true,force:true})}
