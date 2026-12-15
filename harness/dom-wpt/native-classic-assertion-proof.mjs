// Host checks stay outside the original WPT assertion stream.
import {createHash} from 'node:crypto';
import {CLASSIC_ASSERTIONS,CLASSIC_ASSERTION_MODEL,CLASSIC_ASSERTION_SCRIPT,consumeClassicAssertionProof} from './npm-classic-assertion-proof.mjs';
export const NATIVE_CLASSIC_ASSERTION_MODEL=CLASSIC_ASSERTION_MODEL;
export const NATIVE_CLASSIC_ASSERTION_SHA256=createHash('sha256').update(CLASSIC_ASSERTION_SCRIPT).digest('hex');
const names=new Set(Object.keys(CLASSIC_ASSERTIONS).map(name=>`__npm_classic_${name}__`));
export function nativeClassicScripts(scripts) {
  if(!Array.isArray(scripts)||scripts.length<2)throw Error('classic assertion proof needs authored scripts');
  if(scripts.some(source=>typeof source!=='string'||source.includes('__npm_classic_')))throw Error('authored source conflicts with reserved host assertion namespace');
  const delivered=scripts.slice();
  // Preserve parser staging indexes and allow common.js to call setup first.
  delivered[delivered.length-1]+='\n;'+CLASSIC_ASSERTION_SCRIPT+'\n';
  return delivered;
}
export function validNativeClassicAssertion(host) {
  if(host?.assertion!==CLASSIC_ASSERTION_MODEL || host.assertionSourceSha256!==NATIVE_CLASSIC_ASSERTION_SHA256 || !Array.isArray(host.assertionResults))return false;
  return consumeClassicAssertionProof(host.assertionResults.slice(),0);
}
export function splitNativeClassicAssertions(results) {
  const fixture=[],assertions=[];
  if(!Array.isArray(results))return {fixture,assertions,valid:false};
  for(const row of results) (names.has(row?.name)?assertions:fixture).push(row);
  return {fixture,assertions,valid:consumeClassicAssertionProof(assertions.slice(),0)};
}
