import {ASSERTION_HARNESS_SHA256,validAssertionDelivery} from './assertion-delivery-proof.mjs';
export const XML_ASSERTION_SOURCE='dom/nodes/Element-childElement-null-xhtml.xhtml';
export const XML_ASSERTION_SOURCE_SHA256='75947f00b728c66976aed11d807444a9b451b8b549bec2b59514bff2234c4f11';
const REPORTER='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae';
export const SVG_XML_ASSERTION_SOURCES=Object.freeze({
 'dom/nodes/Element-childElementCount-dynamic-add-svg.svg':'68f01ad1857e366d4db8d081c83969247890fd8016b1297c7e6774d27b38819e',
 'dom/nodes/Element-childElementCount-dynamic-remove-svg.svg':'a8de567612f792ba74603aa864ae5c6ef3df36a99dbcd4201639228b56194879',
 'dom/nodes/Element-firstElementChild-namespace-svg.svg':'81498ca9a036c8dea3b9fe855578b73709461c8aa25114c56a2986059aeff534',
});
const XML_ASSERTION_SOURCES=Object.freeze({
 [XML_ASSERTION_SOURCE]:XML_ASSERTION_SOURCE_SHA256,
 ...SVG_XML_ASSERTION_SOURCES,
});
export function requiresXmlAssertion(file){return Object.hasOwn(XML_ASSERTION_SOURCES,file);}
export function validXmlAssertionEvidence(row){
 if(!requiresXmlAssertion(row.file))return true;
 const resources=row.resources;
 return row.variant==='/'+row.file&&!!resources&&Object.keys(resources).length===3&&resources[row.file]===XML_ASSERTION_SOURCES[row.file]&&resources['resources/testharness.js']===ASSERTION_HARNESS_SHA256&&resources['resources/testharnessreport.js']===REPORTER&&validAssertionDelivery(row.assertionHost);
}
