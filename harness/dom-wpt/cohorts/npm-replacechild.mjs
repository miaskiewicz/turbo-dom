export const NPM_REPLACECHILD = 'dom/nodes/Node-replaceChild.html';
export const NPM_REPLACECHILD_RESOURCES = Object.freeze({'dom/nodes/Node-replaceChild.html':'76563c92fecbc343b2a491fe92bade807833514f883f272006438d36b176c60d','dom/nodes/pre-insertion-validation-notfound.js':'1e1f090cc205d301aaab57b7b40c23573097400f4f5ae91a232f9528baafd542'});
export function validNpmReplaceChild(file, resources) { return file !== NPM_REPLACECHILD || Object.entries(NPM_REPLACECHILD_RESOURCES).every(([name, hash]) => resources[name] === hash); }
export const CASES = Object.freeze([]);
