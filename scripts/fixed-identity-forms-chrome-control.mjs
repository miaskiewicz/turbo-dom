import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const args = process.argv.slice(2);
const arg = (name) => args[args.indexOf(name) + 1];
if (!args.includes('--chrome') || !args.includes('--out') || !process.env.PLAYWRIGHT_CORE) throw new Error('Pass --chrome PATH, --out PATH and PLAYWRIGHT_CORE');
const { chromium } = createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE);
const browser = await chromium.launch({executablePath:arg('--chrome'),headless:true,args:['--use-mock-keychain','--password-store=basic']});
try {
  const page = await browser.newPage({viewport:{width:200,height:200},deviceScaleFactor:1});
  const cases = [];
  for (const declaration of ['translate:0','translate:0% 0px','translate:0px 0%','rotate:0rad','rotate:0grad','rotate:0turn','scale:1 1','translate:0 0;rotate:0turn;scale:1 1']) {
    await page.setContent(`<style>body{margin:0}#p{position:absolute;left:40px;top:30px;width:100px;height:80px;transform:translate(10px,20px);${declaration}}#c{position:fixed;left:5px;top:7px;width:20px;height:10px}</style><div id=p><div id=c></div></div>`);
    const rect = await page.evaluate(() => {const r=document.querySelector('#c').getBoundingClientRect();return [r.x,r.y,r.width,r.height]});
    const hit = await page.evaluate(() => document.elementFromPoint(60,60)?.id);
    cases.push({declaration,rect,hit});
  }
  const standaloneCases = [];
  for (const { declaration } of cases) {
    await page.setContent(`<style>body{margin:0}#p{display:block;width:100px;height:80px;${declaration}}#c{position:fixed;left:5px;top:7px;width:20px;height:10px}</style><div id=p><div id=c></div>`);
    standaloneCases.push({ declaration, rect: await page.evaluate(() => {const r=document.querySelector('#c').getBoundingClientRect();return [r.x,r.y,r.width,r.height]}) });
  }
  await page.setContent(`<style>body{margin:0;height:500px}#p{position:absolute;left:40px;top:30px;width:100px;height:80px;overflow:hidden;transform:translate(10px,20px);translate:0px;rotate:0deg;scale:1}#c{position:fixed;left:95px;top:7px;width:20px;height:10px}</style><div id=p><div id=c></div></div>`);
  const sample = () => { const r=document.querySelector('#c').getBoundingClientRect();return {rect:[r.x,r.y,r.width,r.height],hits:[document.elementFromPoint(147,r.y+3)?.id || '',document.elementFromPoint(155,r.y+3)?.id || '']}; };
  const initial = await page.evaluate(sample);
  await page.evaluate(() => scrollTo(0,20));
  const scrolled = await page.evaluate(sample);
  writeFileSync(arg('--out'),JSON.stringify({browser:browser.version(),probeSha256:createHash('sha256').update(readFileSync(fileURLToPath(import.meta.url))).digest('hex'),cases,standaloneCases,initial,scrolled},null,2)+'\n');
} finally { await browser.close(); }
