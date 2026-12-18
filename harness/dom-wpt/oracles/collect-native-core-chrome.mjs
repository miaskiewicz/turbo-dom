// Record Chrome controls for the native core probe, with binary and source pins.
// This collects a browser oracle; it does not run the DOM conformance battery.
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here=dirname(fileURLToPath(import.meta.url));
const root=resolve(here,'../../..');
const args=process.argv.slice(2), selfTest=args.includes('--self-test');
function option(name){const at=args.indexOf(name);return at<0?undefined:args[at+1];}
const chrome=option('--chrome'), out=option('--out');
if(!chrome || (!out && !selfTest)) throw Error('Pass --chrome PATH and --out NEW_FILE (or --self-test)');
const sha=path=>createHash('sha256').update(readFileSync(path)).digest('hex');
const pin=JSON.parse(readFileSync(join(root,'scripts/agent/chrome-oracle-pin.json'),'utf8'));
const chromeSha=sha(chrome);
if(chromeSha!==pin.executable_sha256)throw Error('Chrome executable SHA-256 disagrees with pin');
const versionOutput=execFileSync(chrome,['--version'],{encoding:'utf8'}).trim();
const chromeVersion=versionOutput.match(/\b(\d+\.\d+\.\d+\.\d+)\b/)?.[1];
if(chromeVersion!==pin.version)throw Error(`Chrome version disagrees with pin: ${versionOutput}`);
const probe=join(here,'native-core-chrome-probe.js'), native=join(root,'crates/turbo-dom/examples/dom_native_conformance.rs');
const rust=readFileSync(native,'utf8'), expected=new Map();
for(const line of rust.split('\n')){
 const m=line.match(/Case\{id:"([^"]+)".*expected:json!\((\{.*\})\),run:/);
 if(m){if(expected.has(m[1]))throw Error(`duplicate native case ${m[1]}`);expected.set(m[1],JSON.parse(m[2]));}
}
if(!expected.size)throw Error('No native case declarations found');
const dir=mkdtempSync(join(tmpdir(),'turbo-dom-native-chrome-'));
try {
 const source=readFileSync(probe,'utf8'), page=join(dir,'control.html');
 const code=Buffer.from(source).toString('base64');
 writeFileSync(page,`<!doctype html><body><script>globalThis.__nativeOracleOne=${selfTest};eval(new TextDecoder().decode(Uint8Array.from(atob('${code}'),c=>c.charCodeAt(0))))</script></body>`);
 const launchArgs=['--headless','--disable-gpu','--no-sandbox','--use-mock-keychain','--password-store=basic',`--user-data-dir=${join(dir,'profile')}`,'--dump-dom',`file://${page}`];
 const dom=execFileSync(chrome,launchArgs,{encoding:'utf8',maxBuffer:10*1024*1024,timeout:60000,stdio:['ignore','pipe','pipe']});
 const encoded=dom.match(/<body>([A-Za-z0-9+/=]+)<\/body>/)?.[1];
 if(!encoded)throw Error('Chrome did not return encoded case observations');
 const observations=JSON.parse(Buffer.from(encoded,'base64').toString('utf8'));
 const seen=new Set();
 for(const row of observations){if(seen.has(row.id)||!expected.has(row.id))throw Error(`Unexpected or duplicate Chrome case ${row.id}`);seen.add(row.id);row.expected=expected.get(row.id);}
 const missing=[...expected.keys()].filter(id=>!seen.has(id));
 if(!selfTest && missing.length)throw Error(`Missing Chrome cases: ${missing.join(', ')}`);
 const result={schema:1,suite:'native-tree-dom-html',chromeVersion,chromeExecutableSha256:chromeSha,platform:process.platform,architecture:process.arch,sourceSha256:sha(probe),collectorSha256:sha(fileURLToPath(import.meta.url)),nativeProbeSha256:sha(native),launchArgs:['--headless','--disable-gpu','--no-sandbox','--use-mock-keychain','--password-store=basic'],cases:observations,unavailable:selfTest?missing:[]};
 if(selfTest)process.stdout.write(JSON.stringify(result)+'\n');
 else writeFileSync(resolve(out),JSON.stringify(result,null,2)+'\n',{flag:'wx'});
} finally {rmSync(dir,{recursive:true,force:true});}
