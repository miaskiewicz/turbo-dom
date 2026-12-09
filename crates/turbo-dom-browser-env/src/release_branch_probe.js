(async () => {
  'use strict';
  const out = {}, rows = (out.public = []);
  const check = (name, fn) => { try { rows.push([name, fn()]); } catch (e) { rows.push([name, e.name]); } };
  for (const kind of ['createNodeIterator', 'createTreeWalker']) {
    const root = document.createElement('div'); root.innerHTML = '<i><b></b></i><u></u>';
    for (const filter of [null, () => 1, {acceptNode: () => 1}]) {
      const it = document[kind](root, undefined, filter);
      check(kind + ' filter ' + typeof filter, () => it.filter === filter);
    }
    for (const value of [null, 1, () => {}, {}]) {
      check(kind + ' root ' + String(value), () => document[kind](value) === null);
    }
    check(kind + ' no root', () => document[kind]() === null);
    check(kind + ' bad filter', () => document[kind](root, 1, 7) === null);
    const it = document[kind](root);
    for (const name of kind === 'createTreeWalker' ? ['nextNode','previousNode','firstChild','lastChild','nextSibling','previousSibling','parentNode'] : ['nextNode','previousNode','detach']) {
      check(kind + ' brand ' + name, () => Reflect.apply(it[name], {}, []) === null);
    }
    if (kind === 'createTreeWalker') {
      for (const value of [null, {}, 1, () => {}]) check('currentNode invalid ' + String(value), () => { it.currentNode = value; return true; });
      const outside = document.createElement('i'); it.currentNode = outside;
      check('outside previous', () => it.previousNode() === null);
      check('outside next', () => it.nextNode() === null);
    }
  }
  const params = new URLSearchParams('a=b');
  check('params iterator brand', () => Reflect.apply(params.entries().next, {}, []));
  check('params foreach callback', () => params.forEach(null));
  check('URL getter brand', () => Reflect.apply(Object.getOwnPropertyDescriptor(URL.prototype,'href').get, {}, []));
  check('URL canParse no arg', () => URL.canParse());
  check('URL parse no arg', () => URL.parse());
  check('URL parse invalid', () => URL.parse('invalid') === null);
  check('URL immutable protocol', () => { const url=new URL('https://x.test');url.protocol='mailto:';return url.href; });
  check('encoder brand', () => Reflect.apply(TextEncoder.prototype.encode, {}, []));
  check('encoder encodeInto no dest', () => new TextEncoder().encodeInto('x'));
  for (const text of ['\ud800x','\ud800','\udc00','\ud800\udc00']) check('encode ' + JSON.stringify(text), () => Array.from(new TextEncoder().encode(text)));
  for (const bytes of [[0xed,0xa0,0x80],[0xe0,0x80,0x80],[0xf0,0x80,0x80,0x80],[0xf4,0x90,0x80,0x80],[0xe1,0x80,0x41]]) {
    for (const fatal of [true,false]) check('decode '+bytes+' '+fatal, () => new TextDecoder('utf-8',{fatal}).decode(new Uint8Array(bytes)));
  }
  check('decode dataview', () => new TextDecoder().decode(new DataView(new Uint8Array([0,65,66]).buffer,1,1)));
  for (const margin of ['%','px','1e999px','1e999%','1$px','1E+1px','+1px','-1px','.5px']) check('margin '+margin, () => new IntersectionObserver(()=>{}, {rootMargin:margin}).rootMargin);
  const style = document.createElement('style');document.head.append(style);
  style.textContent='@keyframes test { from {opacity:0} to{} } @counter-style example {system:cyclic; symbols:"a"}';
  const keyframes=style.sheet.cssRules[0];
  check('empty frame css',()=>keyframes.cssRules[1].cssText);
  for (const name of ['appendRule','findRule','deleteRule']) check(name+' missing',()=>keyframes[name]());
  check('find missing',()=>keyframes.findRule('17%')===null);
  check('delete missing',()=>keyframes.deleteRule('17%'));
  for (const text of ['invalid','17% {opacity: .3}','to {opacity:1}','150% {opacity: .1}','17% {']) check('append '+text,()=>{keyframes.appendRule(text);return keyframes.cssRules.length;});
  check('find to',()=>keyframes.findRule('to')?.keyText);
  check('delete to',()=>{keyframes.deleteRule('to');return keyframes.findRule('to')===null;});
  const counter=style.sheet.cssRules[1];
  for (const value of ['', 'numeric','', 'cyclic']) check('counter system '+value,()=>{counter.system=value;return counter.system;});
  const path = new Path2D('M0 0 H10 h2 V10 v2 C1 2 3 4 5 6 c1 2 3 4 5 6 Q1 2 3 4 q1 2 3 4 L3 4 l3 4 Z');
  const ctx=document.createElement('canvas').getContext('2d');
  for (const radii of [{y:1},{x:1},{x:-1,y:1},{x:1,y:-1}]) check('roundrect '+JSON.stringify(radii),()=>path.roundRect(0,0,10,10,radii));
  check('incomplete path',()=>{new Path2D('M0 0L1');return true;});
  check('clip path',()=>ctx.clip(path)); check('clip rule',()=>ctx.clip('evenodd'));
  check('stroke default',()=>ctx.stroke());check('stroke invalid',()=>ctx.stroke({}));
  check('radial second radius',()=>ctx.createRadialGradient(0,0,1,0,0,-1));
  for (const value of [null,1,()=>{}]) check('pattern image '+String(value),()=>ctx.createPattern(value,'repeat'));
  check('path brand',()=>Reflect.apply(Path2D.prototype.moveTo,{},[0,0]));
  check('gradient brand',()=>Reflect.apply(CanvasGradient.prototype.addColorStop,{},[0,'red']));
  check('pattern brand',()=>Reflect.apply(CanvasPattern.prototype.setTransform,{},[]));
  return JSON.stringify(out);
})();
