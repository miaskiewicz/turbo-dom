// Exact authored fixture: output suppression changes the pre-parsed document.
export const NPM_TEXTCONTENT='dom/nodes/Node-textContent.html';
const EXPECTED=Object.freeze({
 [NPM_TEXTCONTENT]:'7c1c6ed8d44f08026fdbf8d851147fa09ff0bec5ff0f730979fade639bd75cbe',
 'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa',
 'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae',
});
export function validNpmTextContent(file,resources) { return file!==NPM_TEXTCONTENT || !!resources && JSON.stringify(Object.keys(resources).sort())===JSON.stringify(Object.keys(EXPECTED).sort()) && Object.entries(EXPECTED).every(([key,value])=>resources[key]===value); }
export const CASES=Object.freeze([]);
