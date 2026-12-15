// Record a new pinned Chrome constraint-validation control.
import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync,existsSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {parseArgs} from 'node:util';
const {values}=parseArgs({options:{chrome:{type:'string'},out:{type:'string'},probe:{type:'string'}}});
if (!values.chrome || !values.out) throw Error('Pass --chrome PATH --out NEW.json');
const out=resolve(values.out), executablePath=resolve(values.chrome);
if (existsSync(out)) throw Error('Refusing to overwrite an existing oracle');
const hash=value=>createHash('sha256').update(value).digest('hex');
const pin=JSON.parse(readFileSync(new URL('./agent/chrome-oracle-pin.json',import.meta.url),'utf8'));
const executableSha256=hash(readFileSync(executablePath));
if (executableSha256!==pin.executable_sha256) throw Error('Chrome executable differs from pin');
const source=readFileSync(values.probe?resolve(values.probe):new URL('../test/fixtures/constraint-validity/probe.js',import.meta.url),'utf8');
const require=createRequire(import.meta.url), {chromium}=require(process.env.PLAYWRIGHT_CORE||'playwright-core');
const deadline=setTimeout(()=>{console.error('Chrome control timed out');process.exit(2)},25000);
let browser;
try {
  browser=await chromium.launch({executablePath,headless:true,timeout:10000});
  if (browser.version()!==pin.version) throw Error('Chrome version differs from pin');
  const page=await browser.newPage();await page.goto('about:blank');
  const result=await page.evaluate(source);
  writeFileSync(out,JSON.stringify({browserVersion:browser.version(),executableSha256,probeSha256:hash(source),result},null,2)+'\n');
} finally {clearTimeout(deadline);await browser?.close()}
