// Local hasFeature routes are held: skipped generation can yield a false pass.
export const HELD_FEATURE_SOURCE='dom/nodes/DOMImplementation-hasFeature.html';
export const heldFeature=(engine,file)=>['npm','browserEnv'].includes(engine)&&file===HELD_FEATURE_SOURCE;
