// Private per-document policy. No process-wide mode.
const modes = new WeakMap(), get = WeakMap.prototype.get, set = WeakMap.prototype.set, apply = Reflect.apply;
export function validateDomConformance(mode = 'chrome-158') {
  if (mode !== 'chrome-158' && mode !== 'spec') throw new TypeError('turbo-dom: domConformance must be "chrome-158" or "spec"');
  return mode;
}
export function setDocumentConformance(document, mode) { apply(set, modes, [document, mode]); }
export function documentConformance(document) { return apply(get, modes, [document]) ?? 'chrome-158'; }
export function copyDocumentConformance(source, target) { apply(set, modes, [target, documentConformance(source)]); return target; }
