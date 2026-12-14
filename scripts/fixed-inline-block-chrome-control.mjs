import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const args = process.argv.slice(2);
const arg = (name) => args[args.indexOf(name) + 1];
if (!args.includes('--chrome') || !args.includes('--out') || !process.env.PLAYWRIGHT_CORE) throw new Error('Pass --chrome PATH, --out PATH, and PLAYWRIGHT_CORE');
const { chromium } = createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE);
const cases = [
  { owner: 'display:inline-block;width:100px;height:80px;margin-left:40px;margin-top:30px;vertical-align:top;transform:translate(10px,20px)', fixed: 'position:fixed;left:5px;top:7px;width:20px;height:10px' },
  { owner: 'display:inline-block;width:100px;height:80px;margin-left:40px;margin-top:30px;vertical-align:top;padding:4px;border:2px solid;transform:scale(1.5);transform-origin:0 0', fixed: 'position:fixed;left:50%;top:50%;width:20%;height:50%' },
  { owner: 'display:inline-block;width:100px;height:80px;margin-left:40px;margin-top:30px;vertical-align:top;transform:translate(10px,20px)', fixed: 'position:fixed;left:5px;top:7px;width:20px;height:10px', prefix: true, flow: true },
  { owner: 'display:inline-block;width:100px;height:80px;margin-left:40px;margin-top:30px;vertical-align:top;transform:translate(10px,20px)', fixed: 'position:fixed;left:5px;top:7px;width:20px;height:10px', text: true },
  { owner: 'display:inline-block;position:relative;left:8px;top:6px;width:100px;height:80px;margin-left:40px;margin-top:30px;vertical-align:top;transform:translate(10px,20px)', fixed: 'position:fixed;left:5px;top:7px;width:20px;height:10px', text: true, flow: true, absolute: true, after: true },
  { owner: 'display:inline-block;position:relative;right:8px;bottom:6px;width:100px;height:80px;margin-left:40px;margin-top:30px;vertical-align:top;transform:scale(1.5);transform-origin:0 0', fixed: 'position:fixed;left:50%;top:50%;width:20%;height:50%', text: true },
  { owner: 'display:inline-block;width:100px;height:80px;margin-left:40px;margin-top:30px;transform:translate(10px,20px)', fixed: 'position:fixed;left:5px;top:7px;width:20px;height:10px', text: true },
  { owner: 'display:inline-block;width:100px;height:80px;margin-left:40px;margin-top:30px;vertical-align:baseline;transform:scale(1.5);transform-origin:0 0', fixed: 'position:fixed;left:50%;top:50%;width:20%;height:50%', text: true, flow: true },
  { owner: 'display:inline-block;width:100px;height:80px;margin-left:40px;margin-top:30px;overflow:hidden;transform:translate(10px,20px)', fixed: 'position:fixed;left:90px;top:7px;width:20px;height:10px', text: true, flow: true },
  { owner: 'display:inline-block;position:relative;left:8px;top:6px;width:100px;height:80px;margin-left:40px;margin-top:30px;transform:translate(10px,20px)', fixed: 'position:fixed;left:5px;top:7px;width:20px;height:10px', text: true, flow: true, absolute: true, after: true },
  { owner: 'display:inline-block;position:relative;right:8px;bottom:6px;width:100px;height:80px;margin-left:40px;margin-top:30px;transform:scale(1.5);transform-origin:0 0', fixed: 'position:fixed;left:50%;top:50%;width:20%;height:50%', text: true, flow: true },
  { owner: 'display:inline-block;position:relative;left:8px;top:6px;width:100px;height:80px;margin-left:40px;margin-top:30px;overflow:hidden;transform:translate(10px,20px)', fixed: 'position:fixed;left:90px;top:7px;width:20px;height:10px', text: true, flow: true },
];
const browser = await chromium.launch({ executablePath: arg('--chrome'), headless: true, args: ['--use-mock-keychain', '--password-store=basic'] });
try {
  const page = await browser.newPage({ viewport: { width: 200, height: 200 }, deviceScaleFactor: 1 });
  for (const test of cases) {
    const prefix = test.prefix ? '<span style="display:inline-block;width:25px;height:20px;vertical-align:top"></span>' : test.text ? 'Hello' : '';
    const flow = test.flow ? '<span style="display:block;width:40px;height:20px"></span>' : '';
    const font = readFileSync(new URL('../crates/turbo-dom-layout/assets/fonts/inter/Inter-Regular.otf', import.meta.url)).toString('base64');
    const lineHeight = test.text ? '24px' : '0';
    const absolute = test.absolute ? '<span id="absolute" style="position:absolute;left:5px;top:7px;width:20px;height:10px"></span>' : '';
    const after = test.after ? '<span id="after" style="display:inline-block;width:10px;height:10px;vertical-align:top"></span>' : '';
    await page.setContent(`<style>@font-face{font-family:Inter;src:url(data:font/otf;base64,${font})}body{margin:0;line-height:${lineHeight};font:16px/${lineHeight} Inter}</style>${prefix}<span id="owner" style="${test.owner}">${flow}<span id="child" style="${test.fixed}"></span>${absolute}</span>${after}`);
    await page.evaluate(() => document.fonts.ready);
    test.rects = await page.evaluate(({absolute,after}) => ['owner','child',...(absolute ? ['absolute'] : []),...(after ? ['after'] : [])].map((id) => {const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height]}), {absolute:test.absolute,after:test.after});
  }
  const probeSha256 = createHash('sha256').update(readFileSync(fileURLToPath(import.meta.url))).digest('hex');
  writeFileSync(arg('--out'), JSON.stringify({ browser: await browser.version(), probeSha256, cases }, null, 2) + '\n', { flag: 'wx' });
} finally { await browser.close(); }
