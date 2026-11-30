// CSSOM View Element.checkVisibility. No rectangle-size or offsetParent heuristic.
(function () {
  'use strict';
  const g = globalThis, ns = __tsNs, apply = Reflect.apply, define = Object.defineProperty;
  const flatPath = ns.visibilityFlatPath, pathCurrent = ns.visibilityFlatPathCurrent;
  delete ns.visibilityFlatPath; delete ns.visibilityFlatPathCurrent;
  const world = ns.cssEffectOwnershipStamp, style = g.getComputedStyle;
  const property = g.CSSStyleDeclaration.prototype.getPropertyValue;
  const valueOf = (computed, name) => apply(property, computed, [name]);
  const brand = ns.domAccessor('nodeType', false, 'Element');
  const view = Object.getOwnPropertyDescriptor(g.Document.prototype, 'defaultView').get;
  const local = ns.domAccessor('localName',false,'Element'), space = ns.domAccessor('namespaceURI',false,'Element');
  const first = ns.domAccessor('firstChild',false,'Node'), next = ns.domAccessor('nextSibling',false,'Node');
  const kind = ns.domAccessor('nodeType',false,'Node'), attribute = g.Element.prototype.getAttribute;
  const ErrorType = TypeError, Unsupported = Error, lower = String.prototype.toLowerCase;
  function options(value) {
    if (value == null) value = {};
  if (typeof value !== 'object' && typeof value !== 'function') {
      throw new ErrorType("Failed to execute 'checkVisibility' on 'Element': The provided value is not of type 'CheckVisibilityOptions'.");
    }
    const a = !!value.checkOpacity, b = !!value.checkVisibilityCSS;
    const auto = !!value.contentVisibilityAuto, c = !!value.opacityProperty, d = !!value.visibilityProperty;
    return {__proto__:null, opacity:a || c, visibility:b || d, auto};
  }
  function sameWorld(a,b) {
    return a && b && a[0] === b[0] && a[1] === b[1] && a[2] === b[2] && a[3] === b[3];
  }
  function noHtmlBox(node) {
    if (apply(space,node,[]) !== 'http://www.w3.org/1999/xhtml') return false;
    const name = apply(local,node,[]);
    if (name === 'input') return apply(lower,apply(attribute,node,['type']) || '',[]) === 'hidden';
    if (name === 'audio') return apply(attribute,node,['controls']) === null;
    if (name === 'embed') return !apply(attribute,node,['src']);
    return name === 'noembed';
  }
  function shown(node, computed, first) {
    const display = computed.display;
    return !noHtmlBox(node) && display !== 'none' && !(first && display === 'contents')
      && (first || computed.content !== 'hidden');
  }
  function detailsHidden(child,parent) {
    if (apply(local,parent,[]) !== 'details' || apply(space,parent,[]) !== 'http://www.w3.org/1999/xhtml' || apply(attribute,parent,['open']) !== null) return false;
    for (let node = apply(first,parent,[]); node; node = apply(next,node,[])) {
      if (apply(kind,node,[]) === 1 && apply(local,node,[]) === 'summary') {
        if (node === child) return false;
        break;
      }
    }
    return valueOf(style(parent,'::details-content'),'content-visibility') === 'hidden';
  }
  function opacityZero(styles) {
    for (let index = 0; index < styles.length; index++) if (styles[index].opacity === '0') return true;
    return false;
  }
  function automaticAncestor(styles) {
    for (let index = 1; index < styles.length; index++) if (styles[index].content === 'auto') return true;
    return false;
  }
  function optionalChecks(styles, flags) {
    if (flags.opacity && opacityZero(styles)) return false;
    const visibility = styles[0].visibility;
    if (flags.visibility && (visibility === 'hidden' || visibility === 'collapse')) return false;
    if (flags.auto && automaticAncestor(styles)) throw new Unsupported('turbo-dom: checkVisibility content-visibility:auto skipped-content state is unavailable');
    return true;
  }
  function readValues(node,flags) {
    const declaration = style(node);
    return {__proto__:null, display:valueOf(declaration,'display'), content:valueOf(declaration,'content-visibility'), opacity:flags.opacity?valueOf(declaration,'opacity'):null, visibility:flags.visibility?valueOf(declaration,'visibility'):null};
  }
  function inspect(element, flags, path) {
    const before = world(path[2]), styles = {__proto__:null,length:0};
    let visible = path[1];
    for (let index = 3; visible && index < path.length; index++) {
      const computed = readValues(path[index],flags);
      visible = shown(path[index], computed, index === 3);
      if (visible && index + 1 < path.length) visible = !detailsHidden(path[index],path[index + 1]);
      styles[styles.length++] = computed;
      if (!pathCurrent(element,path)) return null;
    }
    if (!pathCurrent(element,path) || !sameWorld(before,world(path[2]))) return null;
    return visible && optionalChecks(styles,flags);
  }
  function checkVisibility(value) {
    apply(brand,this,[]);
    const flags = options(value);
    for (let attempt = 0; attempt < 2; attempt++) {
      const path = flatPath(this);
      if (!path) throw new Unsupported('turbo-dom: checkVisibility flat-tree state is unavailable');
      if (!apply(view,path[2],[])) {
        if (pathCurrent(this,path)) return false;
        continue;
      }
      const result = inspect(this,flags,path);
      if (result !== null) return result;
    }
    throw new Unsupported('turbo-dom: checkVisibility inputs changed during style resolution');
  }
  define(g.Element.prototype,'checkVisibility',{value:ns.makeNativeFunction(checkVisibility,'checkVisibility',0),writable:true,enumerable:true,configurable:true});
})();
