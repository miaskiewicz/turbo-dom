// Exercise the assertion families used by the exact classic fixtures/helpers.
// This proves callback failure delivery, not parser or Window equivalence.
export const CLASSIC_ASSERTION_MODEL='captured-nine-assertion-failures-v1';
export const CLASSIC_ASSERTIONS=Object.freeze({
  assert_equals:'assert_equals(1,2)',
  assert_false:'assert_false(true)',
  assert_in_array:'assert_in_array(1,[2])',
  assert_not_equals:'assert_not_equals(1,1)',
  assert_readonly:"assert_readonly({value:1},'value')",
  assert_throws_dom:"assert_throws_dom('NotFoundError',()=>{})",
  assert_throws_exactly:'assert_throws_exactly({},()=>{throw {}})',
  assert_true:'assert_true(false)',
  assert_unreached:'assert_unreached()',
});
export const CLASSIC_ASSERTION_SCRIPT=Object.entries(CLASSIC_ASSERTIONS).map(([name,call])=>
  `test(()=>{${call}},'__npm_classic_${name}__');`).join('\n');
const messages=Object.freeze([
  'assert_equals: expected 2 but got 1',
  'assert_false: expected false got true',
  'assert_in_array: value 1 not in array [2]',
  'assert_not_equals: got disallowed value 1',
  'assert_readonly: descriptor [[Writable]] expected false got true',
  'assert_throws_dom: function "()=>{}" did not throw',
  'assert_throws_exactly: function "()=>{throw {}}" threw object "[object Object]" but we expected it to throw object "[object Object]"',
  'assert_true: expected true got false',
  'assert_unreached: Reached unreachable code',
]);
export const CLASSIC_ASSERTION_ROWS=Object.freeze(Object.keys(CLASSIC_ASSERTIONS).map((name,index)=>Object.freeze({name:`__npm_classic_${name}__`,status:1,message:messages[index]})));
export function validClassicAssertionRows(rows) {
  return Array.isArray(rows) && rows.length===CLASSIC_ASSERTION_ROWS.length && rows.every((row,index)=>row?.name===CLASSIC_ASSERTION_ROWS[index].name && row.status===1 && row.message===messages[index]);
}
export function consumeClassicAssertionProof(results,before) {
  if(!validClassicAssertionRows(results.slice(before)))return false;
  results.splice(before,CLASSIC_ASSERTION_ROWS.length);return true;
}
