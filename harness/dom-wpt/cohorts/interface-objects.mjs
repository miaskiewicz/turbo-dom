import { expectsRangeLoad, validRangeLoad } from '../range-load-evidence.mjs';
import { DOMCONTENT_SOURCE } from './events-synchronous-async.mjs';
// Synchronous checks of DOM interface properties on Window.
export const INTERFACE_OBJECTS = 'dom/interface-objects.html';
export const INTERFACE_OBJECTS_MODEL = 'precreated-load-interface-objects-v3';
export const INTERFACE_OBJECTS_NPM_MODEL = 'npm-interface-precreated-load-v1';
export const INTERFACE_OBJECTS_RESOURCES = Object.freeze({
 [INTERFACE_OBJECTS]:'2b52960303d690575a6ba5c9305cdc1b5344ecd6a5ca4bbc80a8f74e1c26aff8',
 'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa',
 'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae',
});
export const validInterfaceResources = resources => !!resources && Object.keys(resources).length===3 && Object.entries(INTERFACE_OBJECTS_RESOURCES).every(([key,value])=>resources[key]===value);
export const INTERFACE_OBJECT_NAMES = Object.freeze(['Event','CustomEvent','EventTarget','AbortController','AbortSignal','Node','Document','DOMImplementation','DocumentFragment','ProcessingInstruction','DocumentType','Element','Attr','CharacterData','Text','Comment','NodeIterator','TreeWalker','NodeFilter','NodeList','HTMLCollection','DOMTokenList']);
export const INTERFACE_OBJECT_SENTINEL = `test(()=>assert_true(false,'interface assertion sentinel'),'__wpt_interface_sentinel__')`;
const originalEnumeration = `test(function() {
  for (var p in window) {
    interfaces.forEach(function(i) {
      assert_not_equals(p, i)
    })
  }
}, "Interface objects properties should not be Enumerable")`;
const guardedEnumeration = `globalThis.__wptInterfaceGuard={outer:0,inner:0,seen:false,done:false};
test(function() {
  const guard=globalThis.__wptInterfaceGuard, marker='__wptInterfaceEnumerationSentinel';
  if (marker in window) throw new Error('interface enumeration sentinel occupied');
  Object.defineProperty(window,marker,{value:true,configurable:true,enumerable:true});
  try {
    for (var p in window) {
      guard.outer++;
      if (p===marker) guard.seen=true;
      interfaces.forEach(function(i) {
        guard.inner++;
        assert_not_equals(p, i)
      })
    }
    guard.done=true;
  } finally { delete window[marker]; }
}, "Interface objects properties should not be Enumerable")`;
export function guardInterfaceObjectsScript(script) {
 const at=script.indexOf(originalEnumeration);
 if(at<0 || script.indexOf(originalEnumeration,at+1)>=0) throw new Error('interface enumeration source changed');
 return script.slice(0,at)+guardedEnumeration+script.slice(at+originalEnumeration.length);
}


export const CASES = Object.freeze([{path:INTERFACE_OBJECTS,support:{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'},reason:'Synchronous interface property checks; npm split-Window host is provisional. Native pre-creates its synthetic load event and remains provisional.'}]);

// A browser dispatches load even after this fixture deletes Window.Event.
export function npmLoadFactory(file, window) {
 const precreated = file === INTERFACE_OBJECTS ? new window.Event('load') : null;
 return () => precreated ?? new window.Event('load');
}

export function expectsPrecreatedLoad(engine, file) { return expectsRangeLoad(engine,file) || (engine === 'npm' && file === INTERFACE_OBJECTS) || (engine === 'browserEnv' && (file === INTERFACE_OBJECTS || file === DOMCONTENT_SOURCE)); }
export function validPrecreatedLoad(engine, row) { return expectsRangeLoad(engine,row.file) ? validRangeLoad(engine,row) : !expectsPrecreatedLoad(engine,row.file) || (row.file === INTERFACE_OBJECTS ? engine === 'npm' ? row.loadHost?.model === INTERFACE_OBJECTS_NPM_MODEL : row.outputSuppressed === true && row.loadHost?.model === INTERFACE_OBJECTS_MODEL && row.loadHost?.assertion === 'captured-wpt-failure' && row.loadHost?.rows === '23-names' && row.loadHost?.enumeration === 'counted-sentinel' : row.loadHost?.model === 'synthetic-dom-content-loaded'); }

export function loadProvisionalOutcome(row) { return row.loadHost?.model === 'synthetic-range-load-v1' ? 'synthetic-range-load-needs-confirmation' : row.loadHost?.model === 'synthetic-dom-content-loaded' ? 'synthetic-dom-content-loaded-needs-confirmation' : 'precreated-load-needs-confirmation'; }
