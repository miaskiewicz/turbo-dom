// Synchronous authored node fixtures reviewed for the existing npm HTML host.
// Each source and its testharness resources must match the pinned WPT revision.
export const NODE_NPM_AUTHORED_BLOBS = Object.freeze({
  'dom/nodes/Element-nextElementSibling.html':'ae24a546df385d7c7d562ff45484caf1267cfe85c29cae59cb567addea897bfe',
  'dom/nodes/Element-previousElementSibling.html':'9c5fb7766ab2c798461f1216c36a8a8b887893a1c98c43cefc7ccad30a087221',
  'dom/nodes/Element-siblingElement-null.html':'87e8463f59a3739dad2ec7cb8d900691b35f4c277e567e11682a368dbba23553',
  'dom/nodes/Element-firstElementChild-namespace.html':'e97db2cb0df5196db7cfbdf8859f5542e3049a983a177cb027a732e095e37f79',
  'dom/nodes/Node-nodeName.html':'31380b41b81a17e11e24f76d78f41c1fda2ce84edb03dea4a83cbdb1d510a837',
  'dom/nodes/Node-parentElement.html':'a42535e6a243ce0180d6c29078aea6e458c6fc085a6a3720ce68f32b5738ae58',
  'dom/nodes/Element-remove.html':'6ac633b67d92645e26a022f130c815f723cbb75ecdf8337c3e86a5dfc53f18b2',
  'dom/nodes/Node-constants.html':'43df38b7e3eeae941948a06cc6cd605619d8ec27364ad54a0e903ee080926737',
 });
export const NODE_NPM_AUTHORED_HELPERS = Object.freeze({
  'dom/nodes/Element-remove.html': Object.freeze({path:'dom/nodes/ChildNode-remove.js',sha256:'f921fbaa1427298c3969ab4e6d33fe970593bf7f9c803e86749b232160de4820'}),
  'dom/nodes/Node-constants.html': Object.freeze({path:'dom/constants.js',sha256:'d234258f5a4a56afb58094e08e53a079f30a8e2f2932531b0f9cd873918e7777'}),
});
export const CASES = Object.freeze(Object.keys(NODE_NPM_AUTHORED_BLOBS).map(path => Object.freeze({
  path,
  support:Object.freeze({npm:'reviewed',browserEnv:'unreviewed',chrome:'unreviewed'}),
  reason:'Synchronous authored HTML with no parser-time, cross-realm exception, frame, or task dependency. Exact source is checked before npm execution.',
})));
