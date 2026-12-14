// Empty iterators and a skipped callback can pass this fixture.
export const TOKENLIST_ITERATION_SOURCE='dom/lists/DOMTokenList-iteration.html';
export const heldTokenListIteration=(engine,file)=>['npm','browserEnv'].includes(engine)&&file===TOKENLIST_ITERATION_SOURCE;
