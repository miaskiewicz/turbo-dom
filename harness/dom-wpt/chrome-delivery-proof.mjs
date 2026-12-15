// Five bounded, real Chrome routes. This is not a full WPT battery.
import { createHash } from 'node:crypto';
import { readFileSync, realpathSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { resolve } from 'node:path';
import { validChromeDelivery } from './chrome-delivery.mjs';
const base = fileURLToPath(new URL('.',import.meta.url));
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
export function collectChromeDeliveryControls(root, chrome, playwright) {
  const previous = JSON.parse(readFileSync(resolve(base,'fixtures/chrome-delivery-control.json')));
  if (sha(readFileSync(chrome)) !== previous.chromeExecutableSha256) throw Error('Chrome executable differs from pinned control');
  const reports = [];
  for (const {worker,report:control} of previous.reports) {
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
