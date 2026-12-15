// Upstream resource identity and browser delivery are different evidence.
import { createHash } from 'node:crypto';
export const CHROME_COLLECTOR = '\nif(typeof window!=="undefined"){add_result_callback(t => window.__wptResults.push({name:t.name,status:t.status,message:t.message}));\nadd_completion_callback((_,s) => window.__wptComplete={status:s.status,message:s.message});}\n';
export const CHROME_INIT = 'window.__wptResults=[];window.__wptComplete=null;';
const sha = value => createHash('sha256').update(value).digest('hex');
const collector = Buffer.from(CHROME_COLLECTOR), init = Buffer.from(CHROME_INIT);
const collectorHash = sha(collector), initHash = sha(init);
const model = 'playwright-response-bodies-v1';
export function instrumentChromeResource(path, bytes) {
  return path === '/resources/testharness.js' ? Buffer.concat([bytes, collector]) : bytes;
}
function validHash(value) { return typeof value === 'string' && /^[a-f0-9]{64}$/.test(value); }
function contentTypeFor(path) {
  const name = path.split('?')[0];
  return /\.js$/.test(name) ? 'text/javascript' : /\.(?:xhtml|xht)$/.test(name) ? 'application/xhtml+xml' : /\.xml$/.test(name) ? 'application/xml' : /\.html?$/.test(name) ? 'text/html' : null;
}
function validSize(value) { return Number.isSafeInteger(value) && value >= 0; }
function sorted(values) { return [...values].sort(); }
function sameKeys(a, b) { return JSON.stringify(sorted(Object.keys(a))) === JSON.stringify(sorted(Object.keys(b))); }
export function createChromeDelivery(resources, generated = new Map(), route) {
  const upstream = new Map([...resources].map(([path, bytes]) => [path, {sha256:sha(bytes),bytes:bytes.length}]));
  const harness = resources.get('/resources/testharness.js');
  const instrumented = harness ? {'resources/testharness.js':{sha256:sha(instrumentChromeResource('/resources/testharness.js',harness)),bytes:harness.length+collector.length,prefixSha256:sha(harness),prefixBytes:harness.length}} : {};
  const plans = Object.fromEntries([...generated].map(([path, bytes]) => [path, {sha256:sha(bytes),bytes:Buffer.byteLength(bytes)}]));
  const responses = [], ignored = [], errors = [], pending = [];
  let page, listener, fixtureOrigin;
  return {
    async observe(target, origin) {
      if (page) throw Error('Chrome delivery observer already attached');
      page = target; fixtureOrigin = origin;
      listener = response => {
        pending.push((async () => {
          const url = new URL(response.url());
          if (!['http:', 'https:'].includes(url.protocol)) return;
          const path = url.pathname + url.search;
          try {
            const bytes = await response.body(), status = response.status();
            const request = response.request();
            const mainDocument = request.isNavigationRequest() && request.frame() === page.mainFrame();
            const row = {url:url.href,path,status,mainDocument,contentType:response.headers()['content-type'] || '',sha256:sha(bytes),bytes:bytes.length};
            if (url.origin !== origin) { errors.push('response outside fixture origin: ' + path); return; }
            const name = decodeURIComponent(url.pathname), original = upstream.get(name), plan = plans[path];
            if (plan) row.kind = 'generated';
            else if (original) {
              row.resource = name.slice(1);
              row.kind = name === '/resources/testharness.js' ? 'instrumented-upstream' : 'upstream';
              if (row.kind === 'instrumented-upstream') {
                row.prefixBytes = original.bytes;
                row.prefixSha256 = sha(bytes.subarray(0, original.bytes));
                row.appendBytes = Math.max(0, bytes.length - original.bytes);
                row.appendSha256 = sha(bytes.subarray(original.bytes));
              }
            } else if (name === '/favicon.ico' && status === 404) { ignored.push(row); return; }
            else { errors.push('response outside resource closure: ' + path); return; }
            responses.push(row);
          } catch (error) { errors.push('cannot read response body: ' + path + ': ' + error.message); }
        })());
      };
      page.on('response', listener);
      await page.addInitScript({content:CHROME_INIT});
    },
    async finish() {
      // All fixture requests precede its completion callback. Drain body reads
      // after that callback; no server-side planned bytes stand in for delivery.
      let count = -1;
      while (count !== pending.length) { count = pending.length; await Promise.all(pending); }
      if (page) page.off('response', listener);
      const requested = new Set(responses.map(row => row.resource).filter(Boolean));
      return {schema:1,model,route,fixtureOrigin,resourceRole:'upstream-wpt-sha256',initScript:{sha256:initHash,bytes:init.length},
        instrumentation:{kind:'append-result-observers-v1',sha256:collectorHash,bytes:collector.length},
        generated:plans,instrumented,responses,notRequested:sorted([...upstream.keys()].map(path=>path.slice(1)).filter(name=>!requested.has(name))),ignored,errors,
        note:'Response body hashes record instrumented delivery, not untouched-WPT or independent execution certification.'};
    },
  };
}
export function validChromeDelivery(report) {
  const delivery = report?.chromeDelivery, resources = report?.resources;
  if (!delivery || delivery.schema !== 1 || delivery.model !== model || delivery.resourceRole !== 'upstream-wpt-sha256' ||
      !resources || typeof resources !== 'object' || Array.isArray(resources) || !Object.hasOwn(resources,report.file) ||
      !Object.hasOwn(resources,'resources/testharness.js') || !Object.values(resources).every(validHash) ||
      delivery.initScript?.sha256 !== initHash || delivery.initScript?.bytes !== init.length ||
      delivery.instrumentation?.kind !== 'append-result-observers-v1' || delivery.instrumentation?.sha256 !== collectorHash || delivery.instrumentation?.bytes !== collector.length ||
      !Array.isArray(delivery.responses) || !delivery.responses.length || !Array.isArray(delivery.errors) || delivery.errors.length ||
      !delivery.instrumented || typeof delivery.instrumented !== 'object' || Array.isArray(delivery.instrumented) || !Array.isArray(delivery.ignored) || !Array.isArray(delivery.notRequested) || !delivery.generated || typeof delivery.generated !== 'object' || Array.isArray(delivery.generated)) return false;
  let fixtureOrigin;
  try { const origin = new URL(delivery.fixtureOrigin); if (origin.protocol !== 'http:' || origin.hostname !== '127.0.0.1' || origin.origin !== delivery.fixtureOrigin || !origin.port) return false; fixtureOrigin = origin.origin; } catch { return false; }
  const generated = /\.(?:any|window)\.js$/.test(report.file), variant = report.variant || '/' + report.file;
  const expectedRoute = generated ? (variant.endsWith('.worker.html') ? 'dedicated-worker.mjs' : report.file === 'dom/abort/abort-signal-any.any.js' ? 'abort-any-window.mjs' : 'generated-chrome-worker.mjs') : /\.(?:xml|xhtml|xht)$/.test(report.file) ? 'xml-chrome-worker.mjs' : 'chrome-worker.mjs';
  if (delivery.route !== expectedRoute || generated && !['/'+report.file.replace(/\.js$/,'.html'), '/'+report.file.replace(/\.js$/,'.worker.html')].includes(variant)) return false;
  if (!sameKeys(delivery.instrumented, {'resources/testharness.js':true})) return false;
  const transformed = delivery.instrumented['resources/testharness.js'];
  if (!validHash(transformed?.sha256) || !validSize(transformed?.bytes) || !validSize(transformed?.prefixBytes) || transformed.prefixSha256 !== resources['resources/testharness.js'] || transformed.bytes !== transformed.prefixBytes + collector.length) return false;
  const expectedPlans = generated ? {[variant]:true,...(variant.endsWith('.worker.html') ? {['/'+report.file.replace(/\.js$/,'.worker.js')]:true} : {})} : {};
  if (!sameKeys(delivery.generated, expectedPlans)) return false;
  for (const plan of Object.values(delivery.generated)) if (!validHash(plan?.sha256) || !validSize(plan?.bytes)) return false;
  const seen = new Set(), seenGenerated = new Set();
  let mainDocumentSeen = false;
  for (const response of delivery.responses) {
    if (!response || typeof response.path !== 'string' || !response.path.startsWith('/') || response.status !== 200 || typeof response.contentType !== 'string' || !response.contentType || !validHash(response.sha256) || !validSize(response.bytes)) return false;
    try { const url = new URL(response.url); if (url.origin !== fixtureOrigin || url.pathname + url.search !== response.path) return false; } catch { return false; }
    if (typeof response.mainDocument !== 'boolean') return false;
    if (response.mainDocument) { if (response.path !== variant) return false; mainDocumentSeen = true; }
    const mime = contentTypeFor(response.path);
    if (mime && response.contentType.split(';')[0].trim().toLowerCase() !== mime) return false;
    if (response.kind === 'generated') {
      const plan = delivery.generated[response.path];
      if (!plan || plan.sha256 !== response.sha256 || plan.bytes !== response.bytes || response.resource !== undefined) return false;
      seenGenerated.add(response.path); continue;
    }
    let name;
    try { name = decodeURIComponent(response.path.split('?')[0]).slice(1); } catch { return false; }
    if (response.resource !== name || !Object.hasOwn(resources,name)) return false;
    if (response.kind === 'instrumented-upstream') {
      if (name !== 'resources/testharness.js' || response.sha256 !== transformed.sha256 || response.bytes !== transformed.bytes || response.prefixBytes !== transformed.prefixBytes || !validSize(response.prefixBytes) || response.prefixSha256 !== resources[name] || response.appendSha256 !== collectorHash || response.appendBytes !== collector.length || response.bytes !== response.prefixBytes + collector.length) return false;
    } else if (response.kind !== 'upstream' || name === 'resources/testharness.js' || response.sha256 !== resources[name]) return false;
    seen.add(name);
  }
  if (!mainDocumentSeen || !seen.has(report.file) || !seen.has('resources/testharness.js') || Object.keys(delivery.generated).some(path=>!seenGenerated.has(path))) return false;
  if (JSON.stringify(delivery.notRequested) !== JSON.stringify(sorted(Object.keys(resources).filter(name=>!seen.has(name))))) return false;
  return delivery.ignored.every(row=>row?.url === fixtureOrigin + '/favicon.ico' && row.path === '/favicon.ico' && row.status === 404 && validHash(row.sha256) && validSize(row.bytes));
}
