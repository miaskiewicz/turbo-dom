import {createHash} from 'node:crypto';
export const OBSERVER_NEXT50_BLOBS=Object.freeze({
  "dom/nodes/Node-normalize.html": "81a2054b1a00e1f766ed1ef64d20147dd6fb7b923c5bebef401c3a2c6c210e9a",
  "dom/nodes/ParentNode-replaceChildren.html": "7f773653fd6b3e2cdbf2522766f7aefc64de585c43c1d43cecf42811d6e008dc",
  "dom/nodes/MutationObserver-attributes.html": "e8e9a43be8bc1d0497cb7ae599054175b386645533f6e48e7f3cf47946f7fdaf",
  "dom/nodes/MutationObserver-callback-arguments.html": "c0a6e4034b1338b874b6e073f50373e7d2e84be3b420c170f49dd2282989a94e",
  "dom/nodes/MutationObserver-callback-tricky.html": "90b20343194a4797ae4f10d7090c9f86fecab0262df1588e83ac0bec9a80112b",
  "dom/nodes/MutationObserver-characterData.html": "51cdccfd999e7c2f50b84a932488ed5f39004bc3c075092193c1f75fc1acce5c",
  "dom/nodes/MutationObserver-childList.html": "2b05dbc9293f5f0b3d4d54538a36ef3ad7c465afffb28958707b67e6107ae760",
  "dom/nodes/MutationObserver-disconnect.html": "63222104917fd1bbf6b379b671f6c56a63225f1b377bbfad88e234bd72b0c318",
  "dom/nodes/moveBefore/mutation-observer.html": "cf9c57dd4247455232e40e8671349b6e9ffac904dfb082ecbef1e6f7ecfd830c",
  "dom/nodes/MutationObserver-inner-outer.html": "93e16be599a75e718dfd1e70845e06d0c67f4e9b91aea10e676cf67b768b2ae2",
  "dom/nodes/MutationObserver-sanity.html": "1b83a86cea50bccd9b958b6b859a5e3e86c4823abfb059082add2b1c8d672d7d",
  "dom/nodes/MutationObserver-textContent.html": "3aecc398b58adf1c69831972f2f5655453df4b82a642778cd694fa786cd01631"
});
export const OBSERVER_NEXT50_HELPERS=Object.freeze({
  "dom/nodes/pre-insertion-validation-hierarchy.js": "bfec5a1f731250895220a0d175e951553a8e77cd7ae0b2e953c53c1c3d44de28",
  "resources/testharness.js": "7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa",
  "resources/testharnessreport.js": "3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae",
  "dom/nodes/mutationobservers.js": "b6ef8b6ca6262cbc2ad8562fdabbf91ec723f30e2b19cf95b159e038e8052e48"
});
export function isObserverNext50(file,variant,bytes){return variant==='/'+file&&Object.hasOwn(OBSERVER_NEXT50_BLOBS,file)&&createHash('sha256').update(bytes).digest('hex')===OBSERVER_NEXT50_BLOBS[file];}
export function isObserverNext50Helper(file,variant,source,name,bytes){return isObserverNext50(file,variant,source)&&(name!=='dom/nodes/pre-insertion-validation-hierarchy.js'||file==='dom/nodes/ParentNode-replaceChildren.html')&&Object.hasOwn(OBSERVER_NEXT50_HELPERS,name)&&createHash('sha256').update(bytes).digest('hex')===OBSERVER_NEXT50_HELPERS[name];}
export const CASES=Object.freeze(Object.keys(OBSERVER_NEXT50_BLOBS).map(path=>({path,support:{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'},reason:'Exact authored observer fixture; real microtask checkpoints, canonical assertion proof and pinned resource closure.'})));
