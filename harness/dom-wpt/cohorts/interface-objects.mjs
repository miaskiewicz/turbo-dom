// Synchronous checks of DOM interface properties on Window.
export const INTERFACE_OBJECTS = 'dom/interface-objects.html';
export const CASES = Object.freeze([{path:INTERFACE_OBJECTS,support:{npm:'reviewed',browserEnv:'unsupported',chrome:'reviewed'},reason:'Synchronous interface property checks; npm split-Window host is provisional. Native adapter needs deleted Event for its load event.'}]);
