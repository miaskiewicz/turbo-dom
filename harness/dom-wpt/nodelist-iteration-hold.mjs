// The fixture's for-of assertion passes when the iterator yields no items.
export const NODELIST_ITERABLE_SOURCE='dom/nodes/NodeList-Iterable.html';
export const heldNodeListIteration=(engine,file)=>['npm','browserEnv'].includes(engine)&&file===NODELIST_ITERABLE_SOURCE;
