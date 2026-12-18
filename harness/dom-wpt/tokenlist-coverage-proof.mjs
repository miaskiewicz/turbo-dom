// This fixture creates detached nodes and does not inspect reporter output.
export const TOKEN_COVERAGE_SOURCE = 'dom/lists/DOMTokenList-coverage-for-attributes.html';
export const TOKEN_COVERAGE_MODEL = 'captured-token-coverage-failure';
const EXPECTED = Object.freeze({
  [TOKEN_COVERAGE_SOURCE]:'fce5306c8e058c55a490adbb6c7d9abaea5e8b6fe14f78298e40cc9974d56a69',
  'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa',
  'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae',
});
export function validTokenCoverageResources(file,resources) {
  return file!==TOKEN_COVERAGE_SOURCE || (Object.keys(resources).length===3 && Object.entries(EXPECTED).every(([key,hash])=>resources[key]===hash));
}
export const TOKEN_COVERAGE_SENTINEL = "test(()=>assert_equals(1,2,'token coverage sentinel'),'__token_coverage_sentinel__')";
export function consumeTokenCoverageSentinel(results,before) {
  if(results.length!==before+1)return false;
  const row=results[before];
  if(row.name!=='__token_coverage_sentinel__'||row.status!==1||row.message!=='assert_equals: token coverage sentinel expected 2 but got 1')return false;
  results.splice(before,1);return true;
}
