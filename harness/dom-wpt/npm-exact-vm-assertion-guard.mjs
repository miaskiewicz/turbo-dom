import {PI_ASSERTION_NAMES} from './npm-pi-assertion-inventory.mjs';
import {ASSERTION_HARNESS_SHA256,validAssertionDelivery} from './assertion-delivery-proof.mjs';
// Reviewed exact sources only. This is assertion proof, not Window certification.
export const EXACT_VM_ASSERTION_SOURCES=Object.freeze({
 "dom/nodes/processing-instruction-attributes.html":Object.freeze({sha256:'548db2d2e27ec4258022dab01e475879290399b5f1281d5b5c9c189c8c6e166c',names:PI_ASSERTION_NAMES}),
 'dom/nodes/Document-contentType/contentType/createDocument.html':Object.freeze({sha256:'214c832f5fbad387d8b37082194ca3264690bfbedf8ff035ecf89046a454d46f',names:Object.freeze(["document.implementation.createDocument: document.contentType === 'application/xhtml+xml'"])}),
 'dom/eventPathRemoved.html':Object.freeze({sha256:'653f9ee0649b637ad8ae8cee7530e68ac56eb64be0721b1e856609254373fe8a',names:Object.freeze(["Event.prototype should not have property named 'path'"])}),
});
const REPORTER='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae';
export const requiresExactVmAssertion=file=>Object.hasOwn(EXACT_VM_ASSERTION_SOURCES,file);
export function validExactVmAssertionResources(file,resources){
 return requiresExactVmAssertion(file)&&!!resources&&Object.keys(resources).length===3&&resources[file]===EXACT_VM_ASSERTION_SOURCES[file].sha256&&resources['resources/testharness.js']===ASSERTION_HARNESS_SHA256&&resources['resources/testharnessreport.js']===REPORTER;
}
export function validExactVmAssertionInventory(file,results){
 const names=EXACT_VM_ASSERTION_SOURCES[file]?.names;return !!names&&Array.isArray(results)&&results.length===names.length&&results.every((row,index)=>row?.name===names[index]);
}
export function validExactVmAssertionEvidence(row){
 return !requiresExactVmAssertion(row.file)||row.variant==='/'+row.file&&validExactVmAssertionResources(row.file,row.resources)&&validAssertionDelivery(row.assertionHost)&&validExactVmAssertionInventory(row.file,row.results);
}
