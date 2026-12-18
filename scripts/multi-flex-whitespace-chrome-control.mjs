import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
const args=process.argv.slice(2),arg=(name)=>args[args.indexOf(name)+1];
if(!args.includes('--chrome')||!args.includes('--out')||!process.env.PLAYWRIGHT_CORE)throw new Error('Pass --chrome PATH, --out PATH and PLAYWRIGHT_CORE');
const binarySha256=createHash('sha256').update(readFileSync(arg('--chrome'))).digest('hex');
if(binarySha256!=='61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97')throw new Error('Unexpected Chrome binary');
const {chromium}=createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE);
const browser=await chromium.launch({executablePath:arg('--chrome'),headless:true,args:['--use-mock-keychain','--password-store=basic']});
try {
 if(browser.version()!=='158.0.8127.88')throw new Error('Unexpected Chrome version');
 const page=await browser.newPage({viewport:{width:200,height:200},deviceScaleFactor:1}),cases=[];
 for(const [name,space] of [['nbsp','\u00a0'],['vt','\u000b']])for(const property of ['padding','padding-left','margin','margin-left','border-width','border-left-width']) {
  const html=`<body style="margin:0"><div id=w style="position:absolute;left:40px;top:30px;border:0 solid;${property}:10px;${property}:0px${space}"><div style="display:flex;width:100px;height:80px"><div style="width:60px;height:80px"></div><div style="width:60px;height:80px;transform:translate(1px,0px)"><div id=f style="position:fixed;left:50%;top:50%;width:20%;height:50%"></div></div></div></div></body>`;
  await page.setContent(html);
  const value=await page.$eval('#w',(e,property)=>getComputedStyle(e).getPropertyValue(property),property);
  const rect=await page.$eval('#f',e=>{const r=e.getBoundingClientRect();return [r.x,r.y,r.width,r.height]});
  cases.push({name,property,html,value,rect});
 }
 writeFileSync(arg('--out'),JSON.stringify({browser:browser.version(),binarySha256,probeSha256:createHash('sha256').update(readFileSync(fileURLToPath(import.meta.url))).digest('hex'),cases},null,2)+'\n');
} finally {await browser.close()}
