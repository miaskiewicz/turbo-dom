// Local createDocument routes are held: skipped generation can yield a false pass.
export const HELD_CREATEDOCUMENT_SOURCE='dom/nodes/DOMImplementation-createDocument.html';
export const heldCreateDocument=(engine,file)=>['npm','browserEnv'].includes(engine)&&file===HELD_CREATEDOCUMENT_SOURCE;
