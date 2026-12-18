export const NPM_TAGNAME = 'dom/nodes/Element-tagName.html';
export const TAGNAME_MODEL='tagname-domparser-present-v1';
export const TAGNAME_SHA='4d4158fd5a709e6e22a179856017b4f3c5bd62118f3a3bb6027d3b01b1ec0a09';
export function validTagnameResources(file,resources) { return file!==NPM_TAGNAME || resources[file]===TAGNAME_SHA && resources['resources/testharness.js']==='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa' && resources['resources/testharnessreport.js']==='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae' && Object.keys(resources).length===3; }
export function hasReviewedTagNameHost(file, env) {
  return file !== NPM_TAGNAME || (typeof env.window.DOMParser === 'function' && env.globalKeys.includes('DOMParser'));
}
export const CASES = Object.freeze([]);
