export const NEXT50_BLANK_FRAME_SOURCES=Object.freeze({
  "dom/nodes/Comment-constructor.html": "a751d73a93177f4b3590be009a5780a7bbde56218cdf61a03fa7158c4357c8ac",
  "dom/nodes/Text-constructor.html": "59897690a993e56b2120b472b8f805a73b50d3ab958a3752aa60241a2eb56795",
  "dom/nodes/Node-appendChild.html": "5cfaace1133d43be405c6395c29b6dd84032f8f632f89d2c7d32af8d186dd600",
  "dom/nodes/Node-removeChild.html": "c1f30e6ec83e2a15ec2dbe9d40aae716a106ffdf42d57f89e154dceb8b799d76",
  "dom/nodes/DOMImplementation-createHTMLDocument-with-saved-implementation.html": "8bf665d77045b10f657012007c1d4d9b2155e2e4392a9a5fe9c04d3b3def9006"
});
export const NEXT50_BLANK_FRAME_HELPERS=Object.freeze({
  "resources/testharness.js": "7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa",
  "resources/testharnessreport.js": "3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae",
  "dom/nodes/Comment-Text-constructor.js": "48151dba0b69db6071a8c5b5922858a9daef65d1a1f8246f85adcad30acdacb0",
  "dom/nodes/creators.js": "40439d36de1fbff92ffd771fcf8ce02215df1815c55a23f4be3c585b63796989"
});
export function validNext50BlankFrameResources(file,resources){
if(resources?.[file]!==NEXT50_BLANK_FRAME_SOURCES[file])return false;
const expected={[file]:NEXT50_BLANK_FRAME_SOURCES[file],'resources/testharness.js':NEXT50_BLANK_FRAME_HELPERS['resources/testharness.js'],'resources/testharnessreport.js':NEXT50_BLANK_FRAME_HELPERS['resources/testharnessreport.js']};
if(/(?:Comment|Text)-constructor.html$/.test(file))expected['dom/nodes/Comment-Text-constructor.js']=NEXT50_BLANK_FRAME_HELPERS['dom/nodes/Comment-Text-constructor.js'];
if(file==='dom/nodes/Node-removeChild.html')expected['dom/nodes/creators.js']=NEXT50_BLANK_FRAME_HELPERS['dom/nodes/creators.js'];
return JSON.stringify(Object.entries(resources).sort())===JSON.stringify(Object.entries(expected).sort());
}
