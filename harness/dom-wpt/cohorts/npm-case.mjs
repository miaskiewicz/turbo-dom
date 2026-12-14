export const NPM_CASE = 'dom/nodes/case.html';
export const NPM_CASE_SHA256 = 'f9503e14a492dcecc9031bc39956c496e6e99e3402928f057676fe5f4ce521aa';
export const NPM_CASE_HELPER = 'dom/nodes/case.js';
export const NPM_CASE_HELPER_SHA256 = 'aebd0b1c5a3fef10bf3e96a9e1b2585d6c60df28344cd04410a3661e30299c4a';
export function validNpmCase(file, resources) { return file !== NPM_CASE || (resources[file] === NPM_CASE_SHA256 && resources[NPM_CASE_HELPER] === NPM_CASE_HELPER_SHA256); }
export const CASES = Object.freeze([{path:NPM_CASE, support:{npm:'reviewed', browserEnv:'unreviewed', chrome:'reviewed'}, reason:'Synchronous case checks; npm host parses ahead of scripts and is provisional.'}]);
