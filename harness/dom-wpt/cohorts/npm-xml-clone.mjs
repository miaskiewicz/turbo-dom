export const XML_CLONE_SOURCE='dom/nodes/Document-cloneNode-base-url-xml.window.js';
export const XML_CLONE_MODEL='npm-runtime-domparser-split-window-v1';
const HASHES=Object.freeze({
 [XML_CLONE_SOURCE]:'02ab40209091d8897d002ddae646868840c52c267f618a0717b941043c8d58d5',
 'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa',
 'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae',
});
export function validXmlCloneResources(resources) {
 return Object.keys(resources).length===3 && Object.entries(HASHES).every(([name,hash])=>resources[name]===hash);
}

export const CASES = Object.freeze([]);

// Native generated host: a seeded URL is evidence, not a browsing context.
export const NATIVE_XML_CLONE_MODEL='native-seeded-http-xml-clone-v2';
const LEGACY_NATIVE_XML_CLONE_MODEL='native-seeded-http-xml-clone-v1';
export const NATIVE_XML_CLONE_URL='http://wpt.test/dom/nodes/Document-cloneNode-base-url-xml.window.html';
export function nativeXmlCloneProof(doc, location, Parser, url, model, mode='chrome-158') {
 if(!['chrome-158','spec'].includes(mode))throw Error('XML clone host policy mismatch');
 if (doc.URL!==url || doc.baseURI!==url || location.href!==url || location.origin!=='http://wpt.test') throw Error('XML clone host URL mismatch');
 const d=new Parser().parseFromString('<html xmlns="http://www.w3.org/1999/xhtml"><head><base href="https://base.example/a/"/></head><body/></html>','application/xhtml+xml');
 if(d.URL!==url || d.baseURI!=='https://base.example/a/' || d.cloneNode(false).baseURI!==(mode==='spec'?'https://base.example/a/':url) || d.cloneNode(true).baseURI!=='https://base.example/a/') throw Error('XML clone host proof mismatch');
 return {model,url,cloneProof:'passed',basePolicy:mode};
}
export function validNativeXmlCloneEvidence(row, {historical=false}={}) {
 return row.variant===`/${XML_CLONE_SOURCE.replace(/\.js$/,'.html')}` && !!row.resources && validXmlCloneResources(row.resources) && (historical && row.windowHost?.model===LEGACY_NATIVE_XML_CLONE_MODEL || row.windowHost?.model===NATIVE_XML_CLONE_MODEL && ['chrome-158','spec'].includes(row.domConformance) && row.windowHost.basePolicy===row.domConformance) && row.windowHost?.url===NATIVE_XML_CLONE_URL && row.windowHost?.cloneProof==='passed';
}
