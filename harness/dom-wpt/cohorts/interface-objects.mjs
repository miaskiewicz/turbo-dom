import { expectsRangeLoad, validRangeLoad } from '../range-load-evidence.mjs';
import { DOMCONTENT_SOURCE } from './events-synchronous-async.mjs';
// Synchronous checks of DOM interface properties on Window.
export const INTERFACE_OBJECTS = 'dom/interface-objects.html';
export const CASES = Object.freeze([{path:INTERFACE_OBJECTS,support:{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'},reason:'Synchronous interface property checks; npm split-Window host is provisional. Native pre-creates its synthetic load event and remains provisional.'}]);

export function expectsPrecreatedLoad(engine, file) { return expectsRangeLoad(engine,file) || engine === 'browserEnv' && (file === INTERFACE_OBJECTS || file === DOMCONTENT_SOURCE); }
export function validPrecreatedLoad(engine, row) { return expectsRangeLoad(engine,row.file) ? validRangeLoad(engine,row) : !expectsPrecreatedLoad(engine,row.file) || row.loadHost?.model === (row.file === DOMCONTENT_SOURCE ? 'synthetic-dom-content-loaded' : 'precreated-synthetic-load-event'); }

export function loadProvisionalOutcome(row) { return row.loadHost?.model === 'synthetic-range-load-v1' ? 'synthetic-range-load-needs-confirmation' : row.loadHost?.model === 'synthetic-dom-content-loaded' ? 'synthetic-dom-content-loaded-needs-confirmation' : 'precreated-load-needs-confirmation'; }
