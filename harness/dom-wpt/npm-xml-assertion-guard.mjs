import {ASSERTION_HARNESS_SHA256,validAssertionDelivery} from './assertion-delivery-proof.mjs';
export const XML_ASSERTION_SOURCE='dom/nodes/Element-childElement-null-xhtml.xhtml';
export const XML_ASSERTION_SOURCE_SHA256='75947f00b728c66976aed11d807444a9b451b8b549bec2b59514bff2234c4f11';
const REPORTER='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae';
export function requiresXmlAssertion(file){return file===XML_ASSERTION_SOURCE;}
export function validXmlAssertionEvidence(row){
 if(!requiresXmlAssertion(row.file))return true;
 const resources=row.resources;
 return row.variant==='/'+XML_ASSERTION_SOURCE&&!!resources&&Object.keys(resources).length===3&&resources[XML_ASSERTION_SOURCE]===XML_ASSERTION_SOURCE_SHA256&&resources['resources/testharness.js']===ASSERTION_HARNESS_SHA256&&resources['resources/testharnessreport.js']===REPORTER&&validAssertionDelivery(row.assertionHost);
}
