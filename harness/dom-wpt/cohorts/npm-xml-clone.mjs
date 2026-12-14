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
