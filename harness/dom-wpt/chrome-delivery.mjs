import { REMOVED_IMAGE_SOURCE } from './cohorts/inert-image-node.mjs';
import { validMissingImageManifest, validMissingImageResponse } from './removed-image-resource.mjs';
// Upstream resource identity and browser delivery are different evidence.
import { createHash } from 'node:crypto';
export const CHROME_COLLECTOR = '\nif(typeof window!=="undefined"){add_result_callback(t => window.__wptResults.push({name:t.name,status:t.status,message:t.message}));\nadd_completion_callback((_,s) => window.__wptComplete={status:s.status,message:s.message});}\n';
export const CHROME_INIT = 'window.__wptResults=[];window.__wptComplete=null;';
const sha = value => createHash('sha256').update(value).digest('hex');
const collector = Buffer.from(CHROME_COLLECTOR), init = Buffer.from(CHROME_INIT);
const collectorHash = sha(collector), initHash = sha(init);
const model = 'cdp-fetch-response-bytes-v2';
export function instrumentChromeResource(path, bytes) {
  return path === '/resources/testharness.js' ? Buffer.concat([bytes, collector]) : bytes;
}
function validHash(value) { return typeof value === 'string' && /^[a-f0-9]{64}$/.test(value); }
function contentTypeFor(path) {
  const name = path.split('?')[0];
  return /\.js$/.test(name) ? 'text/javascript' : /\.(?:xhtml|xht)$/.test(name) ? 'application/xhtml+xml' : /\.xml$/.test(name) ? 'application/xml' : /\.svg$/.test(name) ? 'image/svg+xml' : /\.html?$/.test(name) ? 'text/html' : null;
}
function validSize(value) { return Number.isSafeInteger(value) && value >= 0; }
function sorted(values) { return [...values].sort(); }
function sameKeys(a, b) { return JSON.stringify(sorted(Object.keys(a))) === JSON.stringify(sorted(Object.keys(b))); }
export function createChromeDelivery(resources, generated = new Map(), route, resourceManifest = null) {
  const upstream = new Map([...resources].map(([path, bytes]) => [path, {sha256:sha(bytes),bytes:bytes.length}]));
  const harness = resources.get('/resources/testharness.js');
  const instrumented = harness ? {'resources/testharness.js':{sha256:sha(instrumentChromeResource('/resources/testharness.js',harness)),bytes:harness.length+collector.length,prefixSha256:sha(harness),prefixBytes:harness.length}} : {};
  const plans = Object.fromEntries([...generated].map(([path, bytes]) => [path, {sha256:sha(bytes),bytes:Buffer.byteLength(bytes)}]));
  const responses = [], ignored = [], errors = [], pending = [];
  let page, session, listener, fixtureOrigin, mainFrameId, accepting = false;
  return {
    async observe(target, origin) {
      if (page) throw Error('Chrome delivery observer already attached');
      page = target; fixtureOrigin = origin;
      session = await page.context().newCDPSession(page);
      mainFrameId = (await session.send('Page.getFrameTree')).frameTree.frame.id;
      accepting = true;
      listener = event => {
        if (!accepting || !['http:', 'https:'].includes(new URL(event.request.url).protocol)) {
          session.send('Fetch.continueRequest',{requestId:event.requestId}).catch(()=>{});
          return;
        }
        pending.push((async () => {
          const url = new URL(event.request.url), path = url.pathname + url.search;
          let row, destination = responses;
          try {
            if (event.responseStatusCode === undefined) throw Error('no response status');
            const captured = await session.send('Fetch.getResponseBody',{requestId:event.requestId});
            if (captured.base64Encoded !== true) throw Error('raw response body was not base64 encoded');
            const bytes = Buffer.from(captured.body,'base64');
            if (bytes.toString('base64') !== captured.body) throw Error('noncanonical response body base64');
            const headers = event.responseHeaders || [];
            const contentType = headers.find(header=>header.name.toLowerCase()==='content-type')?.value || '';
            row = {url:url.href,path,status:event.responseStatusCode,mainDocument:event.resourceType==='Document'&&event.frameId===mainFrameId,
              contentType,headers,requestMethod:event.request.method,resourceType:event.resourceType,frameScope:event.frameId===mainFrameId?'main':'other',referrer:Object.entries(event.request.headers||{}).find(([name])=>name.toLowerCase()==='referer')?.[1]||'',bodySource:'Fetch.getResponseBody/base64',captureId:event.requestId,sha256:sha(bytes),bytes:bytes.length};
            if (url.origin !== origin) throw Error('response outside fixture origin');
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
            } else if (resourceManifest && path===resourceManifest.missing.path) {
              row.kind='expected-missing';
              if(!validMissingImageResponse(row,resourceManifest,origin))throw Error('unexpected removed-image response');
            } else if (name === '/favicon.ico' && row.status === 404) destination = ignored;
            else throw Error('response outside resource closure');
          } catch (error) { errors.push('cannot capture raw response body: ' + path + ': ' + error.message); row = null; }
          try {
            await session.send('Fetch.continueRequest',{requestId:event.requestId});
            if (row) { row.continuedUnchanged = true; destination.push(row); }
          } catch (error) { errors.push('cannot continue unchanged response: ' + path + ': ' + error.message); }
        })());
      };
      session.on('Fetch.requestPaused', listener);
      await session.send('Fetch.enable',{patterns:[{urlPattern:'*',requestStage:'Response'}]});
      await page.addInitScript({content:CHROME_INIT});
    },
    async finish() {
      // Fetch supplies network body bytes before document/script charset decoding.
      // Never reconstruct raw bytes from renderer text or server-side plans.
      accepting = false;
      let count = -1;
      while (count !== pending.length) { count = pending.length; await Promise.all(pending); }
      if (session) {
        await session.send('Fetch.disable');
        session.off('Fetch.requestPaused', listener);
        await session.detach();
      }
      const observed = new Set(responses.map(row => row.resource).filter(Boolean));
      return {schema:2,model,route,fixtureOrigin,resourceRole:'upstream-wpt-sha256',measurementBoundary:'wpt-completion',
        transport:{protocol:'Fetch.getResponseBody',stage:'Response',encoding:'base64',continuation:'Fetch.continueRequest',rewrites:false},
        initScript:{sha256:initHash,bytes:init.length},instrumentation:{kind:'append-result-observers-v1',sha256:collectorHash,bytes:collector.length},
        generated:plans,instrumented,resourceManifest,resourceManifestChecks:resourceManifest?{before:'pinned-tree-and-working-tree',after:null}:null,responses,notObserved:sorted([...upstream.keys()].map(path=>path.slice(1)).filter(name=>!observed.has(name))),ignored,errors,
        note:'Network response body bytes are captured before charset decoding; response-stage observation pauses delivery without rewriting headers or bodies. This is not untouched-network-timing or independent execution certification.'};
    },
  };
}
export function validChromeDelivery(report) {
  const delivery = report?.chromeDelivery, resources = report?.resources;
  if (!delivery || delivery.schema !== 2 || delivery.model !== model || delivery.resourceRole !== 'upstream-wpt-sha256' || delivery.measurementBoundary !== 'wpt-completion' || delivery.transport?.protocol !== 'Fetch.getResponseBody' || delivery.transport?.stage !== 'Response' || delivery.transport?.encoding !== 'base64' || delivery.transport?.continuation !== 'Fetch.continueRequest' || delivery.transport?.rewrites !== false ||
      !resources || typeof resources !== 'object' || Array.isArray(resources) || !Object.hasOwn(resources,report.file) ||
      !Object.hasOwn(resources,'resources/testharness.js') || !Object.values(resources).every(validHash) ||
      delivery.initScript?.sha256 !== initHash || delivery.initScript?.bytes !== init.length ||
      delivery.instrumentation?.kind !== 'append-result-observers-v1' || delivery.instrumentation?.sha256 !== collectorHash || delivery.instrumentation?.bytes !== collector.length ||
      !Array.isArray(delivery.responses) || !delivery.responses.length || !Array.isArray(delivery.errors) || delivery.errors.length ||
      !delivery.instrumented || typeof delivery.instrumented !== 'object' || Array.isArray(delivery.instrumented) || !Array.isArray(delivery.ignored) || !Array.isArray(delivery.notObserved) || !delivery.generated || typeof delivery.generated !== 'object' || Array.isArray(delivery.generated)) return false;
  let fixtureOrigin;
  try { const origin = new URL(delivery.fixtureOrigin); if (origin.protocol !== 'http:' || origin.hostname !== '127.0.0.1' || origin.origin !== delivery.fixtureOrigin || !origin.port) return false; fixtureOrigin = origin.origin; } catch { return false; }
  const generated = /\.(?:any|window)\.js$/.test(report.file), variant = report.variant || '/' + report.file;
  const expectedRoute = generated ? (variant.endsWith('.worker.html') ? 'dedicated-worker.mjs' : report.file === 'dom/abort/abort-signal-any.any.js' ? 'abort-any-window.mjs' : 'generated-chrome-worker.mjs') : /\.(?:xml|xhtml|xht|svg)$/.test(report.file) ? 'xml-chrome-worker.mjs' : 'chrome-worker.mjs';
  if (delivery.route !== expectedRoute || generated && !['/'+report.file.replace(/\.js$/,'.html'), '/'+report.file.replace(/\.js$/,'.worker.html')].includes(variant)) return false;
  if (!sameKeys(delivery.instrumented, {'resources/testharness.js':true})) return false;
  const transformed = delivery.instrumented['resources/testharness.js'];
  if (!validHash(transformed?.sha256) || !validSize(transformed?.bytes) || !validSize(transformed?.prefixBytes) || transformed.prefixSha256 !== resources['resources/testharness.js'] || transformed.bytes !== transformed.prefixBytes + collector.length) return false;
  const expectedPlans = generated ? {[variant]:true,...(variant.endsWith('.worker.html') ? {['/'+report.file.replace(/\.js$/,'.worker.js')]:true} : {})} : {};
  if (!sameKeys(delivery.generated, expectedPlans)) return false;
  for (const plan of Object.values(delivery.generated)) if (!validHash(plan?.sha256) || !validSize(plan?.bytes)) return false;
  if (report.file===REMOVED_IMAGE_SOURCE && !delivery.resourceManifest) return false;
  if (delivery.resourceManifest && (!validMissingImageManifest(report,delivery.resourceManifest) || delivery.resourceManifestChecks?.before!=='pinned-tree-and-working-tree' || delivery.resourceManifestChecks?.after!=='pinned-tree-and-working-tree')) return false;
  if (!delivery.resourceManifest && delivery.resourceManifestChecks) return false;
  const seen = new Set(), seenGenerated = new Set(), seenMissing=new Set();
  let mainDocumentSeen = false;
  const captures = new Set();
  for (const response of delivery.responses) {
    if (!response || typeof response.path !== 'string' || !response.path.startsWith('/') || !Number.isInteger(response.status) || typeof response.contentType !== 'string' || !validHash(response.sha256) || !validSize(response.bytes)) return false;
    try { const url = new URL(response.url); if (url.origin !== fixtureOrigin || url.pathname + url.search !== response.path) return false; } catch { return false; }
    if (response.bodySource !== 'Fetch.getResponseBody/base64' || response.continuedUnchanged !== true || typeof response.captureId !== 'string' || !response.captureId || captures.has(response.captureId)) return false;
    captures.add(response.captureId);
    if (!Array.isArray(response.headers) || response.headers.some(header=>typeof header?.name!=='string'||typeof header.value!=='string')) return false;
    const types=response.headers.filter(header=>header.name.toLowerCase()==='content-type');
    if (response.kind==='expected-missing') {
      if(!validMissingImageManifest(report,delivery.resourceManifest) || !validMissingImageResponse(response,delivery.resourceManifest,fixtureOrigin) || seenMissing.has(response.path) || (types.length!==0&&types.length!==1) || (types.length===0?response.contentType!=='':types[0].value!==response.contentType))return false;
      seenMissing.add(response.path);continue;
    }
    if (response.status!==200 || !response.contentType) return false;
    if (types.length!==1 || types[0].value!==response.contentType) return false;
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
  if (JSON.stringify(delivery.notObserved) !== JSON.stringify(sorted(Object.keys(resources).filter(name=>!seen.has(name))))) return false;
  return delivery.ignored.every(row=>row?.bodySource === 'Fetch.getResponseBody/base64' && row.continuedUnchanged === true && row.url === fixtureOrigin + '/favicon.ico' && row.path === '/favicon.ico' && row.status === 404 && validHash(row.sha256) && validSize(row.bytes));
}
