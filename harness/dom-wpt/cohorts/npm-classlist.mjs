export const NPM_CLASSLIST = 'dom/nodes/Element-classlist.html';
export const NPM_CLASSLIST_SHA256 = '66b3e27f92b05079e662a4cbb5b1d0b2949824f8efa7c807cf72e30a57d569c4';
export function validNpmClassList(file, resources) { return file !== NPM_CLASSLIST || resources[file] === NPM_CLASSLIST_SHA256; }
export function hasMutationObserver(file, env) { return file !== NPM_CLASSLIST || (typeof env.window.MutationObserver === 'function' && env.globalKeys.includes('MutationObserver')); }
export const CASES = Object.freeze([]);
