export const NPM_INSERTBEFORE = 'dom/nodes/Node-insertBefore.html';
export const NPM_INSERTBEFORE_RESOURCES = Object.freeze({'dom/nodes/Node-insertBefore.html':'112f48c4720212da3fa8ac41d450dd72d0a478b856c4f3cd20d4f217f78ad05d','dom/nodes/pre-insertion-validation-notfound.js':'1e1f090cc205d301aaab57b7b40c23573097400f4f5ae91a232f9528baafd542','dom/nodes/pre-insertion-validation-hierarchy.js':'bfec5a1f731250895220a0d175e951553a8e77cd7ae0b2e953c53c1c3d44de28'});
export function validNpmInsertBefore(file, resources) { return file !== NPM_INSERTBEFORE || Object.entries(NPM_INSERTBEFORE_RESOURCES).every(([name, hash]) => resources[name] === hash); }
export const CASES = Object.freeze([]);
