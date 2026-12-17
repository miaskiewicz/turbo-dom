import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
const require=createRequire(import.meta.url);
const {chromium}=require(process.env.PLAYWRIGHT_CORE);
const probePath='test/fixtures/select-state-probe.js', source=readFileSync(probePath,'utf8');
const executablePath=process.env.CHROME;
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const pin=JSON.parse(readFileSync('scripts/agent/chrome-oracle-pin.json'));
assert.equal(sha(readFileSync(executablePath)),pin.executable_sha256);
const browser=await chromium.launch({executablePath,headless:true,args:['--use-mock-keychain','--password-store=basic']});
try {
 assert.equal(browser.version(),pin.version);
 const page=await browser.newPage();await page.route('**/*',route=>route.abort());await page.setContent('<!doctype html><body>');
 const surface=await page.evaluate('('+source+')(document)');
 writeFileSync(process.argv[2],JSON.stringify({schema:1,collector:{path:'scripts/select-state-chrome-control.mjs',sha256:sha(readFileSync(new URL(import.meta.url)))},controls:[{id:'option-selected-noop',test:{kind:'direct',id:'option-selected-noop'},standardExpected:{emptyThenOption:[0,'a',1,false,1],dirtyDefault:[0,'a',1,false,1]},chromeObserved:{emptyThenOption:surface.emptyThenOption,dirtyDefault:surface.dirtyDefault}}],chromeVersion:browser.version(),chromeExecutableSha256:sha(readFileSync(executablePath)),probeSha256:sha(source),collectorSha256:sha(readFileSync(new URL(import.meta.url))),surface},null,2)+'\n');
} finally {await browser.close()}
