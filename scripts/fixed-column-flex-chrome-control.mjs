import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
const args=process.argv.slice(2), arg=(name)=>args[args.indexOf(name)+1];
if (!args.includes('--chrome') || !args.includes('--out') || !process.env.PLAYWRIGHT_CORE) throw new Error('Pass --chrome PATH, --out PATH, and PLAYWRIGHT_CORE');
const { chromium }=createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE);
const cases=[
 {parent:'display:flex;flex-direction:column;width:150px;height:50px',item:'width:100px;height:80px;transform:translate(1px,0px)'},
 {parent:'display:flex;flex-direction:column-reverse;width:150px;height:120px',item:'width:100px;height:80px;transform:translate(1px,0px)'},
 {parent:'display:flex;flex-direction:column;width:150px;height:50px',item:'width:100px;height:80px;min-height:60px;transform:translate(1px,0px)'},
 {parent:'display:flex;flex-direction:column;width:150px;height:120px',item:'width:100px;height:80px;flex-grow:1;transform:translate(1px,0px)'},
 {parent:'display:flex;flex-direction:column;width:150px;height:120px;justify-content:center;align-items:center',item:'width:100px;height:80px;transform:translate(1px,0px)'},
 {parent:'display:flex;flex-direction:column;width:150px;height:50px',item:'width:100px;height:80px;overflow:hidden;transform:translate(1px,0px)',fixed:'position:fixed;left:90px;top:7px;width:20px;height:10px'},
 {parent:'display:flex;flex-direction:column;width:150px;height:50px',item:'width:100px;height:80px;flex-shrink:0;transform:translate(1px,0px)'},
 {parent:'display:flex;flex-direction:column;width:150px;height:120px',item:'width:100px;height:80px;flex-basis:40px;transform:translate(1px,0px)'},
 {parent:'display:flex;flex-direction:column;width:150px;height:120px',item:'width:100px;height:80px;flex-basis:0px;flex-grow:1;transform:translate(1px,0px)'},
 {parent:'display:flex;flex-direction:column;width:150px;height:50px',item:'width:100px;height:80px;transform:translate(1px,0px)',pseudo:true},
 {parent:'display:flex;flex-direction:column;width:150px;height:120px',item:'width:100px;height:80px;flex-basis:20%;transform:translate(1px,0px)',unsupported:true},
 {parent:'display:flex;flex-direction:column;width:150px;height:50px',item:'width:100px\u00a0;height:80px;transform:translate(1px,0px)',unsupported:true},
 {parent:'display:flex;flex-direction:column;width:150px;height:50px',item:'--x:100px\u00a0;width:var(--x);height:80px;transform:translate(1px,0px)',unsupported:true},
 {parent:'display:flex;flex-direction:column;width:100px\u00a0;height:50px',item:'width:100px;height:80px;transform:translate(1px,0px)',unsupported:true},
 {parent:'display:flex;flex-direction:column;--x:100px\u00a0;width:var(--x);height:50px',item:'width:100px;height:80px;transform:translate(1px,0px)',unsupported:true},
 {parent:'display:flex;flex-flow:column nowrap;width:150px;height:50px',item:'width:100px;height:80px;transform:translate(1px,0px)',unsupported:true},
 {parent:'display:flex;flex-direction:column;width:150px;height:50px;position:relative',item:'width:100px;height:80px;transform:translate(1px,0px)'},
 {parent:'display:flex;flex-direction:column;width:150px;height:120px;position:relative;left:10px;top:15px',item:'width:100px;height:80px;transform:translate(1px,0px)'},
 {parent:'display:flex;flex-direction:column;width:150px;height:50px',item:'width:100px;height:80px;align-self:center;transform:translate(1px,0px)',unsupported:true},
 {parent:'display:flex;flex-direction:column;width:150px;height:50px',item:'width:100px;height:80px;overflow:hidden\u00a0;transform:translate(1px,0px)',unsupported:true},
 {parent:'display:flex;flex-direction:column;width:150px;height:50px',item:'width:100px;height:80px;transform:translate(1px,0px)',fixed:'position:fixed;left:50%;top:50%;--x:20%\u00a0;width:var(--x);height:50%',unsupported:true},
 {parent:'display:flex;flex-direction:column;width:150px;height:50px',item:'width:100px;height:80px;transform:translate(1px,0px)\u00a0',unsupported:true},
 {parent:'display:flex;flex-direction:column;width:150px;height:50px',item:'width:-10px;height:80px;transform:translate(1px,0px)',unsupported:true},
 {parent:'display:flex;flex-direction:column;width:150px;height:50px',item:'width:100px;height:80px;flex-grow:-1;transform:translate(1px,0px)',unsupported:true},
 {parent:'display:flex;flex-direction:column;width:150px;height:50px',item:'width:100px;height:80px;flex-shrink:1e999;transform:translate(1px,0px)',unsupported:true},
];
const browser=await chromium.launch({executablePath:arg('--chrome'),headless:true,args:['--use-mock-keychain','--password-store=basic']});
try {const page=await browser.newPage({viewport:{width:200,height:200},deviceScaleFactor:1});for(const test of cases){const fixed=test.fixed || 'position:fixed;left:50%;top:50%;width:20%;height:50%';const pseudo=test.pseudo ? '#i::after{content:"";display:block;height:100px}' : '';await page.setContent(`<style>body{margin:0}#p{${test.parent}}#i{${test.item}}#c{${fixed}}${pseudo}</style><div id=p><div id=i><div id=c></div></div></div>`);test.rects=await page.evaluate(()=>['i','c'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height]}));}const probeSha256=createHash('sha256').update(readFileSync(fileURLToPath(import.meta.url))).digest('hex');writeFileSync(arg('--out'),JSON.stringify({browser:await browser.version(),probeSha256,cases},null,2)+'\n',{flag:'wx'});}finally{await browser.close()}
