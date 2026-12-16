import {NEXT50_BLANK_FRAME_SOURCES} from '../next50-blank-frames.mjs';
export const CASES=Object.freeze(Object.keys(NEXT50_BLANK_FRAME_SOURCES).map(path=>({
  path,
  support:{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'},
  reason:'Exact authored blank-frame source and helpers; genuine child realm, load tasks, retained document and canonical assertion controls.',
  variants:[{url:'/'+path,support:{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'},reason:'Exact blank-frame source/URL with pinned closure and realm controls.'}],
})));
