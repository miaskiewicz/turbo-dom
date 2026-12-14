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
  'dom/nodes/Document-doctype.html':'5e522f6414df7b172eafb419013d48fb5bc7a247cdcbe587b5c01eb81fdb1672',
  'dom/nodes/DocumentType-literal.html':'fb6fb111ac1617bf7dbae7ebbd146aa6afe7016ecce150275e036b8cfc83c5eb',
  'dom/nodes/DOMImplementation-hasFeature.html':'bbe847d9b16b9b7fed80477d532ea9fbb02d61b9b7156bae067953e1c2dfb3d4',
  'dom/nodes/Node-lookupNamespaceURI.html':'67538efe150b50b6098fa47969047f6c01e33f3145ec87c86c3e38737afbc759',
  'dom/nodes/NonDocumentTypeChildNode-sibling-element.html':'2b46dd04f80fe603df39560f3d5c56593111829ec6367e73a31992b02cb24824',
  'dom/nodes/ParentNode-children.html':'c93adbd19495e6d75ae68afa9663cd8ca06584c8e6bf26d3c828ca1deda73e7d',
  'dom/nodes/ParentNode-properties.html':'e93152e2f12afc7611de5d52bacc7a1a4ca976b29153d891277eae69ac0806ba',
  'dom/nodes/Attr-prefix.html':'57e69d9b5bf883beadaac2d8d98e655af86ec505f288b7a18fe65203c1c5be9c',
  'dom/nodes/Document-createComment.html':'7c779fb3a3e847a7b776f1a014b2f24781ef3a9bd0228edcc68805a57e7bdab8',
  'dom/nodes/Document-createTextNode.html':'939a6330119af3ba4d91b255668771473ea390803560df8ad83c02aaebe5a3db',
  'dom/nodes/Node-cloneNode-parser-created-names.html':'3d5a40d0fde0ba543d496bb94ec07fb8239244370ffd253cf48dc76f39dc66c2',
  'dom/nodes/Node-cloneNode-svg.html':'ee883a6303b30c29c59497e4f4a91ce1068625ed7e3df109ced519308d032da2',
  'dom/nodes/Document-contentType/contentType/createHTMLDocument.html':'90f61c5d8946faf6455269ce38e7204509ad02a8589cb24f87446e29b6ac3b2c',
  'dom/nodes/Document-implementation.html':'4c8cd1d250e0412bad36ecb0956abbbcc52504ab71cc3d4f75b5a93882c840ae',
  'dom/nodes/Document-getElementById.html':'30ede0f548ce8a925e84606bac0cd2d5233f0380f31054bea5c585ea896ccccd',
  'dom/nodes/Node-isConnected-shadow-dom.html':'6e198b5beaab8dbae9912a1df9f209797601ffcfe0608e6dbdb78a5c9dcd4ad9',
  'dom/nodes/Element-removeAttributeNS.html':'faed67fa57a1e3fa21cd10f304a944189c625e018805c576506d09655e405828',
 });
export const NODE_NPM_AUTHORED_HELPERS = Object.freeze({
  'dom/nodes/Element-remove.html': Object.freeze({path:'dom/nodes/ChildNode-remove.js',sha256:'f921fbaa1427298c3969ab4e6d33fe970593bf7f9c803e86749b232160de4820'}),
  'dom/nodes/Node-constants.html': Object.freeze({path:'dom/constants.js',sha256:'d234258f5a4a56afb58094e08e53a079f30a8e2f2932531b0f9cd873918e7777'}),
  'dom/nodes/Attr-prefix.html': Object.freeze({path:'dom/nodes/attributes.js',sha256:'9a84bd003ff5e9ef28fc8df7183a4e59cc4227ff1281f90f3d8b7222e314bfdf'}),
  'dom/nodes/Document-createComment.html': Object.freeze({path:'dom/nodes/Document-createComment-createTextNode.js',sha256:'5debcf101d2ac1078017de05437ed1f6201148686b827f7982eb6a72cd124167'}),
  'dom/nodes/Document-createTextNode.html': Object.freeze({path:'dom/nodes/Document-createComment-createTextNode.js',sha256:'5debcf101d2ac1078017de05437ed1f6201148686b827f7982eb6a72cd124167'}),
  'dom/nodes/Element-removeAttributeNS.html': Object.freeze({path:'dom/nodes/attributes.js',sha256:'9a84bd003ff5e9ef28fc8df7183a4e59cc4227ff1281f90f3d8b7222e314bfdf'}),
});
export const CASES = Object.freeze(Object.keys(NODE_NPM_AUTHORED_BLOBS).map(path => Object.freeze({
  path,
  support:Object.freeze({npm:'reviewed',browserEnv:'unreviewed',chrome:'unreviewed'}),
  reason:'Synchronous authored HTML with no parser-time, cross-realm exception, frame, or task dependency. Exact source is checked before npm execution.',
})));
