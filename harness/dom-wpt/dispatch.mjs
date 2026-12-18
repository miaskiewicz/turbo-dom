import {SCRIPT_TREE_SOURCES} from './next50-script-tree.mjs';
import {NEXT50_RESOURCE_FRAME_SOURCES} from './next50-resource-frames.mjs';
import {NEXT50_BLANK_FRAME_SOURCES} from './next50-blank-frames.mjs';
import {NEXT50_EVENT_SOURCES} from './next50-events.mjs';
import {OBSERVER_NEXT50_BLOBS} from './cohorts/observer-next50.mjs';
import {OWNED_GLOBAL_SOURCES} from './npm-owned-global-host.mjs';
import {NODE_SAME_REALM_SOURCES} from './node-same-realm-program.mjs';
import {SAME_REALM_COLLECTION_SOURCES} from './npm-collection-same-realm.mjs';
import {SAME_REALM_TREEWALKER_SOURCES} from './npm-treewalker-same-realm.mjs';
import {SAME_REALM_TOKENLIST_SOURCES} from './npm-tokenlist-same-realm.mjs';
import { SAME_REALM_OBSERVABLE_SOURCES } from './npm-observable-same-realm.mjs';
import { SAME_REALM_EVENT_SOURCES } from './npm-event-same-realm.mjs';
import { heldListener } from './listener-held.mjs';
import { TAKE_RECORDS } from './cohorts/observer-authored-async.mjs';
import { NPM_OBSERVER_ASYNC } from './observer-npm-evidence.mjs';
import { HANDLE_LOOKUP_SOURCE, SIGNAL_SOURCE, EVENT_CTOR_SOURCE, HOST_ABORT_SOURCE, HOST_ABORT_ASYNC, TOUCH_SOURCE } from './cohorts/npm-window-events.mjs';
import { NPM_XML_CASES } from './cohorts/npm-xml.mjs';
import { isShadowQuery } from './range-shadow-query.mjs';
import { OBSERVER_AUTHORED_BLOBS } from './cohorts/observer-authored-async.mjs';
import { EVENT_WINDOW_BLOBS } from './cohorts/npm-window-events.mjs';
import { NODE_NPM_AUTHORED_BLOBS } from './cohorts/nodes-npm-authored.mjs';
import { COHORT } from './cohort.mjs';
import { OBSERVABLE_ASYNC_CASES } from './cohorts/observable-async-window.mjs';
import { RANGE_CLASSIC_CASES, CLASSIC_NPM_BLOBS } from './cohorts/range-classic.mjs';
import { DOCUMENT_CASES } from './browser-env-document.mjs';
import { EVENT_DOCUMENT_CASES } from './events-document-worker.mjs';
import { RANGE_LOAD_CASES } from './ranges-load-worker.mjs';
import { REVIEWED_ASYNC_BLOBS } from './generated-window.mjs';
import { REVIEWED_WORKERS } from './dedicated-worker.mjs';
import { EVENT_SYNC_BLOBS } from './cohorts/events-synchronous-async.mjs';
import { SOURCE as PASSIVE_SOURCE } from './events-passive-npm.mjs';
import { SOURCE as ABORT_SOURCE } from './abort-any-window.mjs';
import { BLOBS as FRAME_BLOBS } from './frame-realm-document.mjs';

const BLANK_DOCUMENT_CASES = new Set([...COHORT,
  'dom/events/CustomEvent.html', 'dom/events/Event-constants.html',
  'dom/events/Event-defaultPrevented.html', 'dom/events/Event-initEvent.html',
]);

// Kept pure for self-tests. Unknown document adapters and generated formats
// return unsupported; a cohort review never silently enables another worker.
export function dispatch(row, engine, tools, nodesDocuments = []) {
  if (heldListener(engine,row.source)) return null;
  if (row.support[engine] !== 'reviewed') return null;
  if((Object.hasOwn(SCRIPT_TREE_SOURCES,row.source)||Object.hasOwn(NEXT50_RESOURCE_FRAME_SOURCES,row.source))&&row.url==='/'+row.source){
    const script=Object.hasOwn(SCRIPT_TREE_SOURCES,row.source)?'next50-script-tree-worker.mjs':'next50-resource-frame-worker.mjs';
    if(engine==='npm')return {script,args:[engine,row.source,'-']};
    if(engine==='browserEnv')return tools.asyncProbe?{script,args:[engine,row.source,tools.asyncProbe]}:null;
  }

  if (Object.hasOwn(NEXT50_BLANK_FRAME_SOURCES,row.source)&&row.url==='/'+row.source){
    if(engine==='npm')return {script:'next50-blank-frame-worker.mjs',args:[engine,row.source,'-']};
    if(engine==='browserEnv')return tools.asyncProbe?{script:'next50-blank-frame-worker.mjs',args:[engine,row.source,tools.asyncProbe]}:null;
  }
  if(Object.hasOwn(NEXT50_EVENT_SOURCES,row.source)&&row.url==='/'+row.source.replace(/\.js$/,'.html')){
    if(engine==='npm')return {script:'next50-event-worker.mjs',args:[engine,row.source,'-']};
    if(engine==='browserEnv')return tools.asyncProbe?{script:'next50-event-worker.mjs',args:[engine,row.source,tools.asyncProbe]}:null;
  }

  if (Object.hasOwn(OBSERVER_NEXT50_BLOBS,row.source) && row.url==='/'+row.source) {
    if(engine==='npm')return {script:'observer-next50-worker.mjs',args:[row.source,row.url,engine]};
    if(engine==='browserEnv')return tools.asyncProbe?{script:'observer-next50-worker.mjs',args:[row.source,row.url,engine,tools.asyncProbe]}:null;
  }
  if(engine==='npm'&&Object.hasOwn(OWNED_GLOBAL_SOURCES,row.source)&&row.url==='/'+row.source.replace(/\.js$/,'.html'))return {script:'npm-owned-global-worker.mjs',args:[row.source]};
  if(engine==='npm' && Object.hasOwn(NODE_SAME_REALM_SOURCES,row.source) && row.url==='/'+row.source)return {script:'npm-event-same-realm-worker.mjs',args:[row.source]};
  if(engine==='npm' && Object.hasOwn(SAME_REALM_COLLECTION_SOURCES,row.source) && row.url==='/'+row.source)return {script:'npm-event-same-realm-worker.mjs',args:[row.source]};
  if(engine==='npm' && Object.hasOwn(SAME_REALM_OBSERVABLE_SOURCES,row.source) && row.url==='/'+row.source.replace(/\.js$/,'.html')) return {script:'npm-event-same-realm-worker.mjs',args:[row.source]};
  if(engine==='npm' && Object.hasOwn(SAME_REALM_TREEWALKER_SOURCES,row.source) && row.url==='/'+row.source) return {script:'npm-event-same-realm-worker.mjs',args:[row.source]};
  if(engine==='npm' && Object.hasOwn(SAME_REALM_TOKENLIST_SOURCES,row.source) && row.url==='/'+row.source) return {script:'npm-event-same-realm-worker.mjs',args:[row.source]};
  if (row.url === `/${row.source.replace(/\.js$/, '.worker.html')}` && Object.hasOwn(REVIEWED_WORKERS, row.source)) {
    return engine === 'chrome' && tools.chrome && tools.playwright ? { script: 'dedicated-worker.mjs', args: [row.source, row.url, tools.chrome, tools.playwright] } : null;
  }
  if (engine === 'npm' && Object.hasOwn(SAME_REALM_EVENT_SOURCES,row.source) && row.source.endsWith('.js') && row.url === '/' + row.source.replace(/\.js$/,'.html')) return { script:'npm-event-same-realm-worker.mjs', args:[row.source] };
  const generated = /\.(?:any|window)\.js$/.test(row.source);
  if (generated) {
    if (row.url !== `/${row.source.replace(/\.js$/, '.html')}`) return null;
    if (engine === 'npm' && OBSERVABLE_ASYNC_CASES.includes(row.source)) return { script:'observable-async-npm.mjs', args:[row.source,row.url] };
    if (row.source === PASSIVE_SOURCE && engine === 'npm') return { script:'events-passive-npm.mjs', args:[row.source,row.url] };
    if (row.source === ABORT_SOURCE && engine === 'browserEnv') return tools.asyncProbe ? { script:'abort-any-window.mjs', args:[engine,row.source,row.url,tools.asyncProbe] } : null;
    if (row.source === ABORT_SOURCE && engine === 'chrome') return tools.chrome && tools.playwright ? { script:'abort-any-window.mjs', args:[engine,row.source,row.url,tools.chrome,tools.playwright] } : null;
    if (engine === 'npm') return { script: 'nodes-generated-worker.mjs', args: [row.source, row.url], ...((row.source === HOST_ABORT_SOURCE || HOST_ABORT_ASYNC.includes(row.source)) ? {provisional:'node-host-abort'} : row.source === TOUCH_SOURCE ? {provisional:'touch-feature'} : NPM_OBSERVER_ASYNC.includes(row.source) ? {provisional:'observer-host'} : row.source === EVENT_CTOR_SOURCE ? {provisional:'generated-title'} : row.source === SIGNAL_SOURCE ? {provisional:'signal-listener'} : row.source === HANDLE_LOOKUP_SOURCE ? {provisional:'handle-lookup'} : {}) };
    if (engine === 'chrome' && tools.chrome && tools.playwright) return { script: 'generated-chrome-worker.mjs', args: [row.source, row.url, tools.chrome, tools.playwright] };
    if (engine === 'browserEnv' && Object.hasOwn(REVIEWED_ASYNC_BLOBS, row.source)) return tools.asyncProbe ? { script: 'browser-env-async.mjs', args: [row.source, row.url, tools.asyncProbe] } : null;
    if (engine === 'browserEnv' && tools.probe) return { script: 'browser-env-generated.mjs', args: [row.source, row.url, tools.probe] };
    return null;
  }
  if (/\.(?:xml|xhtml|xht|svg)$/.test(row.source) && row.url === `/${row.source}`) {
    if (engine === 'npm' && NPM_XML_CASES.includes(row.source)) return {script:'npm-xml-worker.mjs',args:[row.source,row.url]};
    if (engine === 'chrome' && tools.chrome && tools.playwright) return { script: 'xml-chrome-worker.mjs', args: [row.source, row.url, tools.chrome, tools.playwright] };
    if (engine === 'browserEnv' && tools.documentProbe) return { script:'xml-browser-env-worker.mjs', args:[row.source,tools.documentProbe] };
    return null;
  }
  if (isShadowQuery(row.source, row.url)) {
    if (engine === 'npm') return {script:'worker.mjs',args:[row.source,row.url]};
    if (engine === 'browserEnv' && tools.documentProbe) return {script:'range-shadow-native-worker.mjs',args:[row.source,row.url,tools.documentProbe]};
    if (engine === 'chrome' && tools.chrome && tools.playwright) return {script:'chrome-worker.mjs',args:[row.source,tools.chrome,tools.playwright,row.url]};
    return null;
  }
  if (!/\.html?$/.test(row.source) || row.url !== `/${row.source}`) return null;
  if (engine === 'browserEnv' && tools.documentProbe && Object.hasOwn(FRAME_BLOBS, row.source)) return { script:'frame-realm-document.mjs', args:[row.source,row.url,tools.documentProbe] };
  if (engine === 'browserEnv' && tools.documentProbe && Object.hasOwn(EVENT_SYNC_BLOBS, row.source)) return { script: 'events-synchronous-async-worker.mjs', args: [row.source, tools.documentProbe] };
  if (engine === 'npm' && Object.hasOwn(SAME_REALM_EVENT_SOURCES, row.source)) return { script:'npm-event-same-realm-worker.mjs', args:[row.source] };
  if (engine === 'npm' && Object.hasOwn(EVENT_WINDOW_BLOBS, row.source)) return { script: 'npm-window-event-worker.mjs', args: [row.source] };
  if (engine === 'npm' && Object.hasOwn(CLASSIC_NPM_BLOBS, row.source)) return { script:'npm-classic-worker.mjs', args:[row.source,row.url] };
  if (engine === 'npm' && row.source === TAKE_RECORDS) return {script:'take-records-npm-worker.mjs',args:[row.source,row.url]};
  if (engine === 'npm' && Object.hasOwn(NODE_NPM_AUTHORED_BLOBS, row.source)) return { script: 'nodes-npm-authored-worker.mjs', args: [row.source] };
  if (engine === 'npm') return { script: 'worker.mjs', args: [row.source] };
  if (engine === 'chrome' && tools.chrome && tools.playwright) return { script: 'chrome-worker.mjs', args: [row.source, tools.chrome, tools.playwright] };
  if (engine === 'browserEnv' && Object.hasOwn(OBSERVER_AUTHORED_BLOBS,row.source)) return tools.asyncProbe ? {script:'observer-authored-async-worker.mjs',args:[row.source,row.url,tools.asyncProbe]} : null;
  if (engine === 'browserEnv' && RANGE_CLASSIC_CASES.includes(row.source)) return tools.classicProbe ? { script: 'ranges-classic-worker.mjs', args: [row.source, tools.classicProbe] } : null;
  if (engine === 'browserEnv' && tools.documentProbe && RANGE_LOAD_CASES.includes(row.source)) return { script: 'ranges-load-worker.mjs', args: [row.source, tools.documentProbe] };
  if (engine === 'browserEnv' && tools.documentProbe && EVENT_DOCUMENT_CASES.includes(row.source)) return { script: 'events-document-worker.mjs', args: [row.source, tools.documentProbe] };
  if (engine === 'browserEnv' && tools.documentProbe && nodesDocuments.includes(row.source)) return { script: 'nodes-document-worker.mjs', args: [row.source, tools.documentProbe] };
  if (engine === 'browserEnv' && tools.documentProbe && DOCUMENT_CASES.includes(row.source)) return { script: 'browser-env-document.mjs', args: [row.source, tools.documentProbe] };
  if (engine === 'browserEnv' && tools.probe && BLANK_DOCUMENT_CASES.has(row.source)) return { script: 'browser-env-worker.mjs', args: [row.source, tools.probe] };
  return null;
}

