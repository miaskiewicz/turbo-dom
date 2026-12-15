// Exact local routes held after an empty iterator produced a false pass.
export const HELD_COLLECTION_SOURCE = 'dom/collections/HTMLCollection-iterator.html';
export const heldCollection = (engine, file) => ['npm', 'browserEnv'].includes(engine) && file === HELD_COLLECTION_SOURCE;
