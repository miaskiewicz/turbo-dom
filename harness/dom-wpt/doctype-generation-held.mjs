// Local createDocumentType routes are held: skipped generation can yield a false pass.
export const HELD_DOCTYPE_SOURCE='dom/nodes/DOMImplementation-createDocumentType.html';
export const heldDoctype=(engine,file)=>['npm','browserEnv'].includes(engine)&&file===HELD_DOCTYPE_SOURCE;
