// DOM inflation assigns these fields as own properties. Check for collisions
// on the current prototypes every time, even when the hierarchy is unchanged.
import { Element, HTMLElement, HTMLAnchorElement, SVGElement, MathMLElement, HTMLInputElement, HTMLTextAreaElement, Node, CharacterData, Text, Comment,
  DocumentType, DocumentFragment, Document, nativeCssParentAccessorIsOriginal, nativeCssOwnerAccessorIsOriginal, nativeCssKidsAccessorIsOriginal, nativeCssIndexAccessorIsOriginal, nativeCssCacheAccessorIsOriginal, nativeCssDocumentBufferAccessorIsOriginal, nativeCssInertAccessorIsOriginal, nativeCssVersionAccessorIsOriginal } from './dom.mjs';
import { EventTarget } from './events.mjs';

const owns = Object.hasOwn;
const parentOf = Object.getPrototypeOf;
const ownDescriptor = Object.getOwnPropertyDescriptor;
const privateFields = new Map([[Element.prototype, new Map(['localName','shadowRoot'].map(name=>[name,ownDescriptor(Element.prototype,name)]))], [DocumentType.prototype,new Map(['name','publicId','systemId'].map(name=>[name,ownDescriptor(DocumentType.prototype,name)]))]]);
function originalPrivateField(owner,field) {
  const expected=privateFields.get(owner)?.get(field);
  if(!expected)return false;
  const current=ownDescriptor(owner,field);
  return !!current && current.get===expected.get && current.set===expected.set && current.enumerable===expected.enumerable && current.configurable===expected.configurable;
}
const nodeFields = ['__listeners', 'ownerDocument', 'parentNode', '__idx', '__kids'];
const elementFields = [...nodeFields, 'localName', '__ns', '__attrs', '__attrIdx', '__content',
  'shadowRoot', '__childNodesList', '__childrenList', '__qaCache', '__qsCache', '__computedStyle', '__shadow', '__sheet'];
const characterFields = [...nodeFields, '_data'];

// Use class identities from the defining modules. A prototype inserted before
// the first CSS read must also take the live hierarchy walk.
const nodeChain = [Node.prototype, EventTarget.prototype, Object.prototype];
const elementChain = [Element.prototype, ...nodeChain];
const htmlElementChain = [HTMLElement.prototype, ...elementChain];
const characterChain = [CharacterData.prototype, ...nodeChain];
const families = [
  [elementChain, elementFields],
  [[HTMLInputElement.prototype, ...htmlElementChain], elementFields],
  [[HTMLTextAreaElement.prototype, ...htmlElementChain], elementFields],
  [[HTMLAnchorElement.prototype, ...htmlElementChain], elementFields],
  [[Text.prototype, ...characterChain], characterFields],
  [[Comment.prototype, ...characterChain], characterFields],
  [[DocumentType.prototype, ...nodeChain], [...nodeFields, 'name', 'publicId', 'systemId']],
  [[DocumentFragment.prototype, ...nodeChain], nodeFields],
  [[SVGElement.prototype, ...elementChain], elementFields],
  [[MathMLElement.prototype, ...elementChain], elementFields],
  [[Document.prototype, ...nodeChain], [...nodeFields, '__buf', '__version', '__cache', '__active',
    'defaultView', '__mo', '__moPending', '__ceRegistry', '__inert']],
];

function buildPlan() {
  const seen = new Map(), edges = [], checks = [];
  for (const [chain, fields] of families) {
    for (let i = 0; i < chain.length; i++) {
      const owner = chain[i];
      if (!seen.has(owner)) {
        seen.set(owner, new Set());
        edges.push({owner, parent: chain[i + 1] ?? null});
      }
      const names = seen.get(owner);
      for (const field of fields) {
        if (!names.has(field)) {
          names.add(field);
          checks.push({owner, field});
        }
      }
    }
  }
  return {edges, checks};
}
const {edges, checks} = buildPlan();

function originalDocumentField(field) {
  switch(field) {
    case '__cache': return nativeCssCacheAccessorIsOriginal();
    case '__buf': return nativeCssDocumentBufferAccessorIsOriginal();
    case '__inert': return nativeCssInertAccessorIsOriginal();
    case '__version': return nativeCssVersionAccessorIsOriginal();
    default: return false;
  }
}
function originalNodeField(field) {
  switch(field) {
    case 'parentNode': return nativeCssParentAccessorIsOriginal();
    case 'ownerDocument': return nativeCssOwnerAccessorIsOriginal();
    case '__kids': return nativeCssKidsAccessorIsOriginal();
    case '__idx': return nativeCssIndexAccessorIsOriginal();
    default: return false;
  }
}
function fieldCollision(owner,field) {
  return owns(owner,field) && !originalPrivateField(owner,field) && !(owner===Document.prototype&&originalDocumentField(field)) && !(owner===Node.prototype&&originalNodeField(field));
}
function liveCollision() {
  for (let i = 0; i < families.length; i++) {
    const chain = families[i][0], fields = families[i][1];
    for (let owner = chain[0]; owner; owner = parentOf(owner)) {
      for (let j = 0; j < fields.length; j++) {
        if (fieldCollision(owner,fields[j])) return fields[j];
      }
    }
  }
  return undefined;
}

export function cssConstructionFieldCollision() {
  for (let i = 0; i < edges.length; i++) {
    const {owner, parent} = edges[i];
    if (parentOf(owner) !== parent) return liveCollision();
  }
  for (let i = 0; i < checks.length; i++) {
    const {owner, field} = checks[i];
    if (fieldCollision(owner,field)) return field;
  }
  return undefined;
}
