// CSSOM View checks box existence, never the size of its bounding rectangle.
// Keep the selected CSS backend authoritative, including its strict refusals.
const readers = new WeakMap(), apply = Reflect.apply;
const mapGet = WeakMap.prototype.get, mapSet = WeakMap.prototype.set;
export function installVisibilityStyleReader(document, reader) { apply(mapSet, readers, [document, reader]); }

function visibilityOptions(value) {
  if (value == null) value = {};
  if (typeof value !== 'object' && typeof value !== 'function') {
    throw new TypeError("Failed to execute 'checkVisibility' on 'Element': The provided value is not of type 'CheckVisibilityOptions'.");
  }
  // Web IDL dictionary members are read in lexicographic order, even on box-less elements.
  const checkOpacity = !!value.checkOpacity;
  const checkVisibilityCSS = !!value.checkVisibilityCSS;
  const contentVisibilityAuto = !!value.contentVisibilityAuto;
  const opacityProperty = !!value.opacityProperty;
  const visibilityProperty = !!value.visibilityProperty;
  return {opacity: checkOpacity || opacityProperty, visibility: checkVisibilityCSS || visibilityProperty, auto: contentVisibilityAuto};
}

function flatParent(node) {
  const parent = node.parentNode;
  if (parent?.__isShadowRoot) return parent.host;
  const slot = node.assignedSlot;
  if (slot) return slot;
  // An unassigned light child and suppressed slot fallback are absent from the flat tree.
  if (parent?.__shadow) return null;
  if (parent?.localName === 'slot' && parent.assignedNodes().length) return null;
  return parent;
}

function noHtmlBox(element) {
  if (element.__ns !== '') return false;
  const name = element.localName;
  if (name === 'input') return element.type === 'hidden';
  if (name === 'audio') return !element.hasAttribute('controls');
  if (name === 'embed') return !element.getAttribute('src');
  return name === 'noembed';
}
function uaHidden(element) {
  if (element.hasAttribute('hidden') && !untilFound(element)) return true;
  if (element.localName === 'dialog' && !element.hasAttribute('open')) return true;
  return element.hasAttribute('popover');
}
function displayOf(element, style) {
  if (noHtmlBox(element)) return 'none';
  const authored = style.getPropertyValue('display');
  if (authored) return authored;
  // The legacy JS cascade intentionally omits UA values. Author CSS still wins.
  if (element.__ns !== '') return 'inline';
  if (element.localName === 'slot') return 'contents';
  if (uaHidden(element)) return 'none';
  return /^(area|base|basefont|datalist|head|style|script|template|title|meta|link|param|rp|noframes)$/.test(element.localName) ? 'none' : 'inline';
}

function untilFound(element) {
  return element.__ns === '' && element.getAttribute('hidden')?.toLowerCase() === 'until-found';
}
function contentOf(element, style) {
  return style.getPropertyValue('content-visibility') || (untilFound(element) ? 'hidden' : 'visible');
}
function detailsChildHidden(element) {
  const parent = element.parentNode;
  if (parent?.__ns !== '' || parent.localName !== 'details' || parent.hasAttribute('open')) return false;
  for (const child of parent.children) if (child.localName === 'summary') return child !== element;
  return true;
}

function boxShown(node, style, first) {
  const display = displayOf(node, style);
  return display !== 'none' && !(first && display === 'contents')
    && (first || contentOf(node, style) !== 'hidden') && !detailsChildHidden(node);
}

function hasOpacityZero(styles) {
  for (let index = 0; index < styles.length; index++) {
    if (Number(styles[index].getPropertyValue('opacity') || 1) === 0) return true;
  }
  return false;
}
function hasAutomaticAncestor(styles) {
  for (let index = 1; index < styles.length; index++) {
    if (styles[index].getPropertyValue('content-visibility') === 'auto') return true;
  }
  return false;
}
function optionalChecks(styles, options) {
  if (options.opacity && hasOpacityZero(styles)) return false;
  if (options.visibility && /^(hidden|collapse)$/.test(styles[0].getPropertyValue('visibility'))) return false;
  if (options.auto && hasAutomaticAncestor(styles)) {
    throw new Error('turbo-dom: checkVisibility content-visibility:auto skipped-content state is unavailable');
  }
  return true;
}

export function checkElementVisibility(element, value, prototypeSupported) {
  const options = visibilityOptions(value);
  if (!prototypeSupported(element)) throw new Error('turbo-dom: checkVisibility CSS capability unavailable for altered Element prototype');
  const read = apply(mapGet, readers, [element.ownerDocument]);
  if (!read || !element.isConnected) return false;
  const styles = {__proto__:null,length:0};
  for (let node = element; node; node = flatParent(node)) {
    if (node.nodeType === 9) return optionalChecks(styles, options);
    if (node.nodeType !== 1) return false;
    const style = read(node);
    if (!boxShown(node, style, styles.length === 0)) return false;
    styles[styles.length++] = style;
  }
  return false;
}
