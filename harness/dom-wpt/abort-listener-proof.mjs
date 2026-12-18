import { createHash } from 'node:crypto';
// Run before the fixture. A missing callback or swallowed assertion must fail.
export const ABORT_PROOF_SOURCES=Object.freeze(['dom/abort/event.any.js','dom/abort/AbortSignal.any.js']);
const ABORT_RESOURCE_HASHES=Object.freeze({
 'dom/abort/event.any.js':'d67dcb62c7959d541ab6fe9fd3e2bfe1fb9ffcb27290f8c51d37a32074d844c5',
 'dom/abort/AbortSignal.any.js':'64be009f125bb0111362b70540f752ae5a1b176746f9941380f48d1e66630c81',
 'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa',
 'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae',
});
export function validAbortProofResources(file,variant,frozen) {
 if(!ABORT_PROOF_SOURCES.includes(file)||variant!==`/${file.replace(/\.js$/,'.html')}`)return false;
 const keys=[file,'resources/testharness.js','resources/testharnessreport.js'];
 if(frozen.size!==keys.length)return false;
 return keys.every(key=>{const bytes=frozen.get('/'+key);return bytes && createHash('sha256').update(bytes).digest('hex')===ABORT_RESOURCE_HASHES[key]});
}
export const ABORT_PROOF_MODEL='captured-fresh-and-static-abort-assertions';
export const ABORT_PROOF_SCRIPT=`
test(t=>{const c=new AbortController();c.signal.onabort=t.step_func(()=>assert_unreached('abort handler sentinel'));c.abort()},'__wpt_abort_handler__');
test(t=>{const c=new AbortController();c.signal.addEventListener('abort',t.unreached_func('abort listener sentinel'));c.abort()},'__wpt_abort_listener__');
test(t=>{const c=new AbortController();let e;c.signal.addEventListener('abort',v=>e=v);c.abort();assert_true(!!e);const s=AbortSignal.abort();s.onabort=t.step_func(()=>assert_unreached('static handler sentinel'));s.dispatchEvent(e)},'__wpt_static_handler__');
test(t=>{const c=new AbortController();let e;c.signal.addEventListener('abort',v=>e=v);c.abort();assert_true(!!e);const s=AbortSignal.abort();s.addEventListener('abort',t.unreached_func('static listener sentinel'));s.dispatchEvent(e)},'__wpt_static_listener__');`;
export function consumeAbortProof(results,before) {
 const expected=[['__wpt_abort_handler__','abort handler sentinel'],['__wpt_abort_listener__','abort listener sentinel'],['__wpt_static_handler__','static handler sentinel'],['__wpt_static_listener__','static listener sentinel']];
 if(results.length!==before+expected.length) return false;
 for(let i=0;i<expected.length;i++) {const row=results[before+i], [name,message]=expected[i];
  if(row.name!==name||row.status!==1||row.message!==`assert_unreached: ${message} Reached unreachable code`)return false;
 }
 results.splice(before,expected.length);return true;
}
