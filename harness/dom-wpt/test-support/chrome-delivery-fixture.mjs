import {readFileSync} from 'node:fs';
// Synthetic comparator inputs only. These are never execution artifacts.
import { createHash } from 'node:crypto';
import { CHROME_COLLECTOR, CHROME_INIT } from '../chrome-delivery.mjs';
const sha = value => createHash('sha256').update(value).digest('hex');
const hash = value => typeof value === 'string' && /^[a-f0-9]{64}$/.test(value);
function mime(path) { return /\.js$/.test(path) ? 'text/javascript' : /\.(xhtml|xht)$/.test(path) ? 'application/xhtml+xml' : /\.xml$/.test(path) ? 'application/xml' : 'text/html'; }
const missingControl=JSON.parse(readFileSync(new URL('../fixtures/chrome-delivery-control.json',import.meta.url))).reports.find(row=>row.report.file==='dom/nodes/ParentNode-querySelectorAll-removed-elements.html').report;
export const removedImageResources=()=>structuredClone(missingControl.resources);
export function chromeDeliveryFixture(row, {includeHarness=false, defaultAlias=false} = {}) {
  const resources = row.resources;
  // Synthetic result rows may reuse only this exact real transport fixture.
  if(row.file===missingControl.file && JSON.stringify(Object.entries(resources||{}).sort())===JSON.stringify(Object.entries(missingControl.resources).sort()) && row.variant===missingControl.variant)return {...row,chromeDelivery:structuredClone(missingControl.chromeDelivery)};
  if (!resources || typeof resources !== 'object') return row;
  if (defaultAlias && !Object.hasOwn(resources,row.file) && hash(resources['dom/a.html'])) resources[row.file] = resources['dom/a.html'];
  if (!hash(resources[row.file])) return row;
  if (includeHarness && !Object.hasOwn(resources,'resources/testharness.js')) resources['resources/testharness.js'] = sha('unit fixture harness');
  if (!hash(resources['resources/testharness.js']) || !Object.values(resources).every(hash)) return row;
  const appendBytes = Buffer.byteLength(CHROME_COLLECTOR), prefixBytes = 20, served = sha('synthetic served helper');
  const responses = [
    {path:'/'+row.file,status:200,contentType:mime(row.file),resource:row.file,kind:'upstream',sha256:resources[row.file],bytes:20},
    {path:'/resources/testharness.js',status:200,contentType:'text/javascript',resource:'resources/testharness.js',kind:'instrumented-upstream',sha256:served,bytes:prefixBytes+appendBytes,prefixBytes,prefixSha256:resources['resources/testharness.js'],appendBytes,appendSha256:sha(CHROME_COLLECTOR)},
  ];
  const generated = {}, variant = row.variant || '/'+row.file;
  if (/\.(any|window)\.js$/.test(row.file)) {
    for (const path of [variant,...(variant.endsWith('.worker.html') ? ['/'+row.file.replace(/\.js$/,'.worker.js')] : [])]) {
      const body = 'unit generated entry '+path, sha256 = sha(body), bytes = Buffer.byteLength(body);
      generated[path] = {sha256,bytes}; responses.push({path,status:200,contentType:mime(path),kind:'generated',sha256,bytes});
    }
  }
  const route = /\.(any|window)\.js$/.test(row.file) ? variant.endsWith('.worker.html') ? 'dedicated-worker.mjs' : row.file === 'dom/abort/abort-signal-any.any.js' ? 'abort-any-window.mjs' : 'generated-chrome-worker.mjs' : /\.(xml|xhtml|xht)$/.test(row.file) ? 'xml-chrome-worker.mjs' : 'chrome-worker.mjs';
  if (!responses.some(response=>response.path===variant)) {
    const name=variant.split('?')[0].slice(1);
    resources[name] ||= resources[row.file];
    responses.push({path:variant,status:200,contentType:mime(variant),resource:name,kind:'upstream',sha256:resources[name],bytes:20});
  }
  for (const [index,response] of responses.entries()) { response.bodySource='Fetch.getResponseBody/base64';response.continuedUnchanged=true;response.captureId='fixture-'+index;response.headers=[{name:'content-type',value:response.contentType}];response.url = 'http://127.0.0.1:12345' + response.path; response.mainDocument = response.path === variant; }
  return {...row,chromeDelivery:{schema:2,measurementBoundary:'wpt-completion',transport:{protocol:'Fetch.getResponseBody',stage:'Response',encoding:'base64',continuation:'Fetch.continueRequest',rewrites:false},fixtureOrigin:'http://127.0.0.1:12345',model:'cdp-fetch-response-bytes-v2',route,resourceRole:'upstream-wpt-sha256',
    initScript:{sha256:sha(CHROME_INIT),bytes:Buffer.byteLength(CHROME_INIT)},instrumentation:{kind:'append-result-observers-v1',sha256:sha(CHROME_COLLECTOR),bytes:appendBytes},
    instrumented:{'resources/testharness.js':{sha256:served,bytes:prefixBytes+appendBytes,prefixSha256:resources['resources/testharness.js'],prefixBytes}},
    generated,responses,notObserved:Object.keys(resources).filter(name=>!responses.some(response=>response.resource===name)).sort(),ignored:[],errors:[],note:'Synthetic comparator fixture; no execution claimed.'}};
}
export function comparatorDeliveryFixtures(candidate, chrome) {
  for (const row of candidate.reports || []) chromeDeliveryFixture(row,{includeHarness:true,defaultAlias:true});
  chrome.reports = chrome.reports.map(row=>chromeDeliveryFixture(row,{includeHarness:true,defaultAlias:true}));
}
