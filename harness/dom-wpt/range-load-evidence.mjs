import {validNativeLoadData} from './native-load-proof.mjs';
import { RANGE_SHADOW_TENTATIVE_CASES } from './cohorts/range-shadow-tentative.mjs';
export const RANGE_LOAD_CASES = Object.freeze([
  ...RANGE_SHADOW_TENTATIVE_CASES,
  'dom/ranges/Range-cloneContents-in-ShadowRoot.html',
  'dom/ranges/Range-deleteContents-in-ShadowRoot.html',
  'dom/ranges/Range-extractContents-in-ShadowRoot.html',
  'dom/ranges/Range-cloneContents-around-shadow.html',
  'dom/ranges/Range-deleteContents-around-shadow.html',
  'dom/ranges/Range-extractContents-around-shadow.html',
  'dom/ranges/Range-intersectsNode-2.html',
]);

export const RANGE_LOAD_MODEL = 'synthetic-range-load-v1';
export function rangeLoadHost(engine, file, data) { return {model:RANGE_LOAD_MODEL, engine, source:file, document:'preparsed',...(engine==='browserEnv'&&validNativeLoadData(data)?{nativeLoadProof:data.nativeLoadProof,nativeLoadAssertions:data.nativeLoadAssertions}:{})}; }
export function expectsRangeLoad(engine, file) { return ['npm','browserEnv'].includes(engine) && RANGE_LOAD_CASES.includes(file); }
export function validRangeLoad(engine, row) { if (!expectsRangeLoad(engine,row.file)) return true; const host=row.loadHost; return host?.model===RANGE_LOAD_MODEL && host.engine===engine && host.source===row.file && host.document==='preparsed' && (engine!=='browserEnv'||validNativeLoadData(host)); }

export const RANGE_LOAD_SHA256 = Object.freeze({
  'dom/ranges/Range-cloneContents-around-shadow.tentative.html':'bbea4ffbf59385d66838821defceaff34462c78dfb78aab5b29f4f8a78dc756a',
  'dom/ranges/Range-deleteContents-around-shadow.tentative.html':'df802183e9ee990c36457f1fc40eb46d4e1081eab0e0287597bd0d681bdf34d3',
  'dom/ranges/Range-extractContents-around-shadow.tentative.html':'b348670eb66cf50caa15055b53343c85a44738892236015398bdee25b896ba16',
  'dom/ranges/Range-cloneContents-in-ShadowRoot.html':'2d026e1ca50d75aac3712505ed664aa1aa3f4fd605283c510474c32bec40712b',
  'dom/ranges/Range-deleteContents-in-ShadowRoot.html':'96590aad1938db40c96b79d5f3dc1e380fce1dfed87238fde3a1a8f96ee22cc5',
  'dom/ranges/Range-extractContents-in-ShadowRoot.html':'3a6c84acea6b96954238a36477bba161877212ee53969a7f2e4420e7af479a05',
  'dom/ranges/Range-cloneContents-around-shadow.html':'3e47873ce525271b4e86488351a1d8dd6f6b81a6580f385e07dabea4ad679284',
  'dom/ranges/Range-deleteContents-around-shadow.html':'169bb2b7cfa44ec4a863fc9591ebc42e7c3c39688e5d1b325f58e1743b4199d8',
  'dom/ranges/Range-extractContents-around-shadow.html':'72056853e8123712e63280a4b50ffb1df15dd0e27c121327b52e9bf8dd9ff095',
  'dom/ranges/Range-intersectsNode-2.html':'db543531675cdc0a73397d8729a9eea108704ec6c460abac966fb9ac6c686ed3',
});
export const RANGE_LOAD_HARNESS = Object.freeze({'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa','resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae'});
export function validRangeResources(file,resources) { if (!RANGE_LOAD_CASES.includes(file)) return true; const expected={...RANGE_LOAD_HARNESS,[file]:RANGE_LOAD_SHA256[file]}; return !!resources && JSON.stringify(Object.keys(resources).sort())===JSON.stringify(Object.keys(expected).sort()) && Object.entries(expected).every(([name,hash])=>resources[name]===hash); }
