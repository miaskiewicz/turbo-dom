// Bounded real Chrome route controls. This is not a full WPT battery.
import { createHash } from 'node:crypto';
import { readFileSync, realpathSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { resolve } from 'node:path';
import { validChromeDelivery } from './chrome-delivery.mjs';
const base = fileURLToPath(new URL('.',import.meta.url));
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
const SVG_SOURCE='dom/nodes/Element-childElementCount-dynamic-add-svg.svg';
const SVG_CONTROL={worker:'xml-chrome-worker.mjs',report:{file:SVG_SOURCE,variant:'/'+SVG_SOURCE,
  resources:{[SVG_SOURCE]:'68f01ad1857e366d4db8d081c83969247890fd8016b1297c7e6774d27b38819e',
    'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa',
    'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae'},
  results:[{name:'Dynamic Adding of Elements'}]}};
export function collectChromeDeliveryControls(root, chrome, playwright) {
  const previous = JSON.parse(readFileSync(resolve(base,'fixtures/chrome-delivery-control.json')));
  if (sha(readFileSync(chrome)) !== previous.chromeExecutableSha256) throw Error('Chrome executable differs from pinned control');
  const reports = [];
  const controls=[...previous.reports];
  if(!controls.some(({report})=>report.file===SVG_SOURCE))controls.push(SVG_CONTROL);
  for (const {worker,report:control} of controls) {
    for (const [file, hash] of Object.entries(control.resources)) if (sha(readFileSync(resolve(root,file))) !== hash) throw Error('upstream resource changed: '+file);
    const args = worker === 'chrome-worker.mjs' ? [root,control.file,chrome,playwright,...(control.variant.includes('?')?[control.variant]:[]),JSON.stringify(control.resources)] :
      worker === 'abort-any-window.mjs' ? [root,'chrome',control.file,control.variant,chrome,playwright] :
      worker === 'dedicated-worker.mjs' ? [root,control.file,control.variant,chrome,playwright] :
      [root,control.file,control.variant,chrome,playwright,JSON.stringify(control.resources)];
    const child = spawnSync(process.execPath,[resolve(base,worker),...args],{encoding:'utf8',timeout:20000,maxBuffer:8_000_000});
    if (child.status !== 0) throw Error(child.stderr || String(child.error));
    const report = JSON.parse(child.stdout); report.variant = control.variant;
    if (!validChromeDelivery(report) || report.browserVersion !== '158.0.8127.88' || report.complete?.status !== 0 || !report.results?.length || report.results.some(row=>row.status!==0)) throw Error('incomplete or invalid real Chrome control: '+worker);
    if (JSON.stringify(report.results.map(row=>row.name).sort()) !== JSON.stringify(control.results.map(row=>row.name).sort())) throw Error('Chrome subtest inventory changed: '+worker);
    for (const [file, hash] of Object.entries(control.resources)) if (sha(readFileSync(resolve(root,file))) !== hash) throw Error('upstream resource changed during run: '+file);
    reports.push({worker,report});
  }
  const files = ['chrome-delivery.mjs','removed-image-resource.mjs','cohorts/inert-image-node.mjs','chrome-delivery-proof.mjs','chrome-worker.mjs','generated-chrome-worker.mjs','xml-chrome-worker.mjs','abort-any-window.mjs','dedicated-worker.mjs'];
  return {schema:1,kind:'five real Chrome delivery route controls; not a full WPT battery',wptRevision:previous.wptRevision,
    chromeExecutableSha256:sha(readFileSync(chrome)),sourceHashes:Object.fromEntries(files.map(file=>[file,sha(readFileSync(resolve(base,file)))])),reports};
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) {
  const [root,chrome,playwright] = process.argv.slice(2);
  if (!root || !chrome || !playwright) throw Error('usage: chrome-delivery-proof.mjs WPT_ROOT CHROME PLAYWRIGHT_CORE');
  process.stdout.write(JSON.stringify(collectChromeDeliveryControls(root,chrome,playwright),null,2)+'\n');
}
