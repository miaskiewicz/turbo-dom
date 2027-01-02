// Immutable, recorded profiles. Selection never consults the network.
const modes = new WeakMap(), get = WeakMap.prototype.get, set = WeakMap.prototype.set, apply = Reflect.apply;
const freeze = Object.freeze, safeInteger = Number.isSafeInteger, hasOwn=Object.hasOwn, exec=RegExp.prototype.exec, number=Number;
const canonicalChrome=/^chrome-([1-9][0-9]*)$/;
export const LATEST_SUPPORTED_CHROME_VERSION = 158;
export const SUPPORTED_CHROME_VERSIONS = freeze([158]);
export const DOM_PROFILE_DECISIONS = freeze(["pi-replacement-character", "pi-emoji-target", "pi-upper-plane-target", "pi-feminine-target", "pi-feminine-continuation", "pi-masculine-start", "pi-masculine-continuation", "pi-legacy-connector", "pi-legacy-modifier", "pi-legacy-hebrew-mark", "pi-legacy-devanagari-mark", "pi-legacy-enclosing-mark", "pi-legacy-letter-number", "pi-legacy-compatibility", "htmlcollection-id-priority", "htmlcollection-inherited-name-write", "htmlcollection-native-mutation-quirks", "standalone-eventtarget-order", "eventtarget-dispatch-lifecycle", "pi-toggle-return", "pi-attribute-range", "pi-attribute-trailing-markup", "pi-attribute-values", "pi-attribute-reparse-order", "legacy-domerror", "attribute-node-prefix", "attribute-null-namespace-priority", "foreign-attribute-selector-case", "tokenlist-empty-update", "tokenlist-native-mutation-quirks", "create-document-qualified-name", "xml-document-clone-base", "htmlconstructor-active-registry", "htmlconstructor-prototype-order", "legacy-document-xml-properties", "dom-selector-sensitive-flag", "event-listener-noncallable-operation", "document-replace-all-validity", "screen-orientation-unlock-activity", "canvas-placeholder-size", "canvas-track-resize", "touch-contact-batch", "text-decoder-fatal-reset", "text-decoder-shared-input", "designmode-editable-false", "window-named-frame-order", "range-value-serialization", "pi-constructor", "option-selected-noop", "xml-doctype-id-quotes", "htmlcollection-own-key-enumeration"]);
const decisions=DOM_PROFILE_DECISIONS;
const baseline = Object.create(null), standard = Object.create(null);
for (let i=0;i<decisions.length;i++) { baseline[decisions[i]]=false; standard[decisions[i]]=true; }
freeze(baseline); freeze(standard);
function deriveFacts(base, overrides) { return freeze(Object.assign(Object.create(null), base, overrides)); }
// New recorded versions derive facts from this baseline and name only proven overrides.
const chrome158 = freeze({ metadata: freeze({id:'chrome-158',mode:'chrome',chromeVersion:158,recordedChromeVersion:'158.0.8127.88',baselineVersion:158}), facts: deriveFacts(baseline,{}) });
const spec = freeze({ metadata: freeze({id:'spec',mode:'spec',chromeVersion:null,recordedChromeVersion:null,baselineVersion:null}), facts: deriveFacts(chrome158.facts,standard) });
function chromeProfile(version) {
  if (version===158) return chrome158;
  throw new TypeError(`turbo-dom: unsupported Chrome DOM profile ${version}; supported versions: 158`);
}
function selectedChromeVersion(chromeVersion) {
  const version=chromeVersion===undefined||chromeVersion==='latest' ? LATEST_SUPPORTED_CHROME_VERSION : chromeVersion;
  if (typeof version!=='number'||!safeInteger(version)||version<=0) throw new TypeError('turbo-dom: chromeVersion must be a positive integer major version or "latest"');
  return version;
}
export function resolveDomConformance(mode='chrome', chromeVersion) {
  if (mode==='spec') {
    if (chromeVersion!==undefined) throw new TypeError('turbo-dom: chromeVersion cannot be used with spec');
    return spec.metadata;
  }
  const explicit=typeof mode==='string' ? apply(exec,canonicalChrome,[mode]) : null;
  if (explicit) {
    if (chromeVersion!==undefined) throw new TypeError('turbo-dom: chromeVersion requires domConformance "chrome" or omission');
    const version=number(explicit[1]);
    if(!safeInteger(version)) throw new TypeError('turbo-dom: invalid Chrome DOM profile version');
    return chromeProfile(version).metadata;
  }
  if (mode!=='chrome') throw new TypeError('turbo-dom: domConformance must be "chrome", "chrome-158" or "spec"');
  return chromeProfile(selectedChromeVersion(chromeVersion)).metadata;
}
export function validateDomConformance(mode, chromeVersion) { return resolveDomConformance(mode,chromeVersion).id; }
function definition(id) { return id==='spec' ? spec : chromeProfile(resolveDomConformance(id).chromeVersion); }
export function setDocumentConformance(document, mode) { apply(set, modes, [document, definition(mode)]); }
function documentDefinition(document) { return apply(get,modes,[document]) ?? chromeProfile(LATEST_SUPPORTED_CHROME_VERSION); }
export function documentConformance(document) { return documentDefinition(document).metadata.id; }
export function documentConformanceProfile(document) { return documentDefinition(document).metadata; }
export function conformanceUsesStandard(mode, decision) { return standardFact(definition(mode).facts,decision); }
export function documentUsesStandard(document, decision) { return standardFact(documentDefinition(document).facts,decision); }
function standardFact(facts, decision) {
  if (typeof decision!=='string'||!hasOwn(facts,decision)) throw new TypeError('turbo-dom: unknown DOM profile decision');
  return facts[decision];
}
export function copyDocumentConformance(source,target) { apply(set,modes,[target,documentDefinition(source)]); return target; }
