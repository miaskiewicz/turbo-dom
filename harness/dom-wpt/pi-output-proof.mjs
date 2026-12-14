// Reporter suppression is limited to these exact fixtures and harness bytes.
export const PI_OUTPUT_SOURCES = Object.freeze({
  'dom/nodes/processing-instruction-attributes.html': '548db2d2e27ec4258022dab01e475879290399b5f1281d5b5c9c189c8c6e166c',
  'dom/nodes/processing-instruction-attributes-clone-and-range.html': 'f1f2a224b44e5ad93e451fada0bf28150164bbdf7ed24cf58418e4cbae04985b',
});
export function isPiOutputSource(file) { return Object.hasOwn(PI_OUTPUT_SOURCES, file); }
export function validPiOutputResources(file, resources) {
  return !isPiOutputSource(file) || (Object.keys(resources).length === 3 && resources[file] === PI_OUTPUT_SOURCES[file]
    && resources['resources/testharness.js'] === '7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa'
    && resources['resources/testharnessreport.js'] === '3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae');
}
export const PI_SENTINEL = "test(()=>assert_equals(1, 2, 'PI assertion sentinel'),'__pi_assertion_sentinel__')";
export function consumePiSentinel(results, before) {
  if (results.length !== before + 1) return false;
  const row = results[before];
  if (row.name !== '__pi_assertion_sentinel__' || row.status !== 1 || row.message !== 'assert_equals: PI assertion sentinel expected 2 but got 1') return false;
  results.splice(before, 1); return true;
}
