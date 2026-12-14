// Synchronous authored node fixtures reviewed for the existing npm HTML host.
// Each source and its testharness resources must match the pinned WPT revision.
export const NODE_NPM_AUTHORED_BLOBS = Object.freeze({
  'dom/nodes/Element-nextElementSibling.html':'ae24a546df385d7c7d562ff45484caf1267cfe85c29cae59cb567addea897bfe',
  'dom/nodes/Element-previousElementSibling.html':'9c5fb7766ab2c798461f1216c36a8a8b887893a1c98c43cefc7ccad30a087221',
  'dom/nodes/Element-siblingElement-null.html':'87e8463f59a3739dad2ec7cb8d900691b35f4c277e567e11682a368dbba23553',
  'dom/nodes/Element-firstElementChild-namespace.html':'e97db2cb0df5196db7cfbdf8859f5542e3049a983a177cb027a732e095e37f79',
  'dom/nodes/Node-nodeName.html':'31380b41b81a17e11e24f76d78f41c1fda2ce84edb03dea4a83cbdb1d510a837',
  'dom/nodes/Node-parentElement.html':'a42535e6a243ce0180d6c29078aea6e458c6fc085a6a3720ce68f32b5738ae58',
 });
export const CASES = Object.freeze(Object.keys(NODE_NPM_AUTHORED_BLOBS).map(path => Object.freeze({
  path,
  support:Object.freeze({npm:'reviewed',browserEnv:'unreviewed',chrome:'unreviewed'}),
  reason:'Synchronous authored HTML with no parser-time, cross-realm exception, frame, or task dependency. Exact source is checked before npm execution.',
})));
