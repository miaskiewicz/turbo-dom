// The pinned fixture only asserts inside a radio change listener.
export const LEGACY_ACTIVATION_SOURCE = 'dom/events/legacy-pre-activation-behavior.window.js';
export const LEGACY_ACTIVATION_BLOB = 'e9e84bfad1e6f769262cb3b53ca5c201cc77aa38';
export const LEGACY_SENTINEL_NAME = '__wpt_legacy_activation_sentinel__';
export const LEGACY_SENTINEL_MESSAGE = 'assert_unreached: legacy activation sentinel Reached unreachable code';
export const LEGACY_SENTINEL = `test(t=>{const input=document.body.appendChild(document.createElement('input'));input.type='radio';t.add_cleanup(()=>input.remove());const clickEvent=new MouseEvent('click',{button:0,which:1});input.addEventListener('change',t.step_func(()=>assert_unreached('legacy activation sentinel')));input.dispatchEvent(clickEvent)},'__wpt_legacy_activation_sentinel__');`;
export function consumeLegacySentinel(results, before) {
  const row=results[before];
  if(results.length!==before+1 || row?.name!==LEGACY_SENTINEL_NAME || row.status!==1 || row.message!==LEGACY_SENTINEL_MESSAGE)return false;
  results.pop();return true;
}

export function validLegacyResources(resources) {
  const expected = {
    [LEGACY_ACTIVATION_SOURCE]: '8619ec7ba45d9d9ba0f2f9ff57b547c35e4bdf14c25df59104f933fa5bfdc8b6',
    'resources/testharness.js': '7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa',
    'resources/testharnessreport.js': '3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae',
  };
  return JSON.stringify(Object.keys(resources).sort()) === JSON.stringify(Object.keys(expected).sort()) && Object.entries(expected).every(([key, hash]) => resources[key] === hash);
}
