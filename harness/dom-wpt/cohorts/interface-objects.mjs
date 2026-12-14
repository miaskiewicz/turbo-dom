// Synchronous checks of DOM interface properties on Window.
export const INTERFACE_OBJECTS = 'dom/interface-objects.html';
export const CASES = Object.freeze([{path:INTERFACE_OBJECTS,support:{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'},reason:'Synchronous interface property checks; npm split-Window host is provisional. Native pre-creates its synthetic load event and remains provisional.'}]);

export function expectsPrecreatedLoad(engine, file) { return engine === 'browserEnv' && file === INTERFACE_OBJECTS; }
export function validPrecreatedLoad(engine, row) { return !expectsPrecreatedLoad(engine,row.file) || row.loadHost?.model === 'precreated-synthetic-load-event'; }
