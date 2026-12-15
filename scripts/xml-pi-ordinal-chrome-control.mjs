import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const args = process.argv.slice(2);
const arg = name => args[args.indexOf(name) + 1];
if (!args.includes('--chrome') || !args.includes('--out') || !process.env.PLAYWRIGHT_CORE) throw new Error('Pass --chrome PATH, --out PATH and PLAYWRIGHT_CORE');
const require = createRequire(import.meta.url), {chromium} = require(process.env.PLAYWRIGHT_CORE);
const launchArgs = ['--use-mock-keychain', '--password-store=basic'];
const browser = await chromium.launch({executablePath:arg('--chrome'),headless:true,args:launchArgs});
try {
  const page = await browser.newPage();
  const targets = ['Aª', 'º', 'Aº', 'ªº', 'ºA', 'ª-º', 'Aºª', 'ª?', 'º/'];
  const run = targets => {
    const docs = [['html', document], ['xml', new DOMParser().parseFromString('<root/>', 'application/xml')], ['xhtml', new DOMParser().parseFromString('<html xmlns="http://www.w3.org/1999/xhtml"/>', 'application/xhtml+xml')]];
    return docs.flatMap(([kind, doc]) => targets.map(target => {
      try { return {kind,target,result:'accepted',nodeName:doc.createProcessingInstruction(target,'x').nodeName}; }
      catch (error) { return {kind,target,result:'exception',name:error.name}; }
    }));
  };
  const cases = await page.evaluate(run, targets);
  await page.goto('data:application/xhtml+xml,%3Chtml%20xmlns%3D%22http%3A%2F%2Fwww.w3.org%2F1999%2Fxhtml%22%2F%3E');
  const direct = await page.evaluate(targets => targets.map(target => {
    try { return {result:'accepted',nodeName:document.createProcessingInstruction(target,'x').nodeName}; }
    catch (error) { return {result:'exception',name:error.name}; }
  }), targets.slice(0,3));
  const ids = ['feminine-continuation','masculine-start','masculine-continuation'];
  const controls = targets.slice(0,3).map((target,index) => ({
    id:ids[index],
    test:{source:'dom/nodes/Document-createProcessingInstruction-xhtml.xhtml',variant:'/dom/nodes/Document-createProcessingInstruction-xhtml.xhtml',subtest:`Should throw an INVALID_CHARACTER_ERR for target "${target}" and data "x".`,revision:'e4262470e942d456c363f674c6b5eec749845aca',sourceSha256:'54c319ffad173ad863b5be7497b20437b83d826d3e9f35ca384f821de61bb394'},
    standardExpected:{result:'exception',name:'InvalidCharacterError'},chromeObserved:direct[index]
  }));
  const matrix = await page.evaluate(() => {
    const alphabet = [':','_','A','0','-','.','ª','º','?'];
    const names = [];
    for (const a of alphabet) {
      names.push(a);
      for (const b of alphabet) {
        names.push(a+b);
        for (const c of alphabet) names.push(a+b+c);
      }
    }
    return names.filter(name => /[ªº]/u.test(name)).map(name => {
      try { document.createProcessingInstruction(name, 'x'); return true; }
      catch (error) { if (error.name !== 'InvalidCharacterError') throw error; return false; }
    });
  });
  const collector = {path:'scripts/xml-pi-ordinal-chrome-control.mjs',sha256:createHash('sha256').update(readFileSync(fileURLToPath(import.meta.url))).digest('hex')};
  const chromeExecutableSha256 = createHash('sha256').update(readFileSync(arg('--chrome'))).digest('hex');
  writeFileSync(arg('--out'), `${JSON.stringify({schema:1,chromeVersion:await browser.version(),chromeExecutableSha256,collector,platform:process.platform,architecture:process.arch,launchArgs,controls,cases,matrix},null,2)}\n`, {flag:'wx'});
} finally { await browser.close(); }
