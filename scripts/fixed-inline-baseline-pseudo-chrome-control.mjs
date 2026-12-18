import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
const args=process.argv.slice(2), arg=(name)=>args[args.indexOf(name)+1];
if (!args.includes('--chrome') || !args.includes('--out') || !process.env.PLAYWRIGHT_CORE) throw new Error('Pass --chrome PATH, --out PATH, and PLAYWRIGHT_CORE');
const { chromium }=createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE);
const browser=await chromium.launch({executablePath:arg('--chrome'),headless:true,args:['--use-mock-keychain','--password-store=basic']});
try {
  const page=await browser.newPage({viewport:{width:400,height:300},deviceScaleFactor:1});
  const cases=[];
  for(const pseudo of [false,true]) {
    await page.setContent(`<style>body{margin:0;font:16px/200px sans-serif}#owner{display:inline-block;width:100px;height:80px;margin-left:40px;margin-top:30px;transform:translate(10px,20px)}${pseudo?'#owner::after{content:"";display:inline-block;width:1px;height:120px}':''}</style><span style="display:inline-block;height:300px;width:1px"></span>Hello<span id=owner><span id=child style="position:fixed;left:5px;top:7px;width:20px;height:10px"></span></span>`);
    const rects=await page.evaluate(()=>['owner','child'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height]}));
    cases.push({pseudo,rects});
  }
  const probeSha256=createHash('sha256').update(readFileSync(fileURLToPath(import.meta.url))).digest('hex');
  writeFileSync(arg('--out'),JSON.stringify({browser:await browser.version(),probeSha256,cases},null,2)+'\n',{flag:'wx'});
}finally{await browser.close()}
