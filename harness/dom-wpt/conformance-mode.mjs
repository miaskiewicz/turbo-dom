// Trusted harness transport. Runtime policy remains per environment.

import {resolveDomConformance,conformanceUsesStandard} from '../../src/runtime/conformance.mjs';
const versionNumber=Number,versionExec=RegExp.prototype.exec,versionApply=Reflect.apply,versionPattern=/^[1-9][0-9]*$/;
export const CONFORMANCE_ENV = 'TURBO_DOM_WPT_CONFORMANCE';
export const CHROME_VERSION_ENV = 'TURBO_DOM_WPT_CHROME_VERSION';
export function conformanceProfile(value,version) {
  if(typeof version==='string'&&version!=='latest') {
    if(!versionApply(versionExec,versionPattern,[version])) throw Error('dom conformance: Chrome version must be latest or a positive integer major version');
    version=versionNumber(version);
  }
  try {return resolveDomConformance(value,version);} catch(error) {throw Error('dom conformance: '+error.message);}
}
export function conformanceMode(value,version) {return conformanceProfile(value,version).id;}
export function canonicalConformanceMode(mode) {
  try {return typeof mode==='string'&&conformanceMode(mode)===mode;} catch {return false;}
}
export function expectedPiAcceptance(mode) {return conformanceUsesStandard(mode,'pi-replacement-character');}
export function validModeEvidence(execution, engine, mode) {
  if (!['npm','browserEnv'].includes(engine) || !canonicalConformanceMode(mode) || execution?.traceTruncated !== false || !Array.isArray(execution.trace)) return false;
  if (execution.trace.some(row => !row || typeof row !== 'object' || Array.isArray(row) || typeof row.stage !== 'string' || ['invalid-trace','truncated-trace'].includes(row.stage))) return false;
  const entries = execution.trace.filter(row => row.stage === 'dom-conformance');
  return entries.length > 0 && entries.every(row => row.engine === engine && row.mode === mode && row.control === 'pi-replacement-character' && row.accepted === expectedPiAcceptance(mode));
}
