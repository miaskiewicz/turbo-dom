// SVGAnimatedLength attribute reflection for physical units. Viewport/font units
// need host layout and report NotSupportedError rather than guessed pixel values.
(() => {
  'use strict';
  const ns = __tsNs, make = ns.makeNativeFunction;
  const getRecord = globalThis.__getCollectionRecord, setRecord = globalThis.__setCollectionRecord;
  const creationService = globalThis.__getSVGLengthCreationService;
  const apply = Reflect.apply, define = Object.defineProperty, create = Object.create, own = Object.hasOwn;
  const getAttr = Element.prototype.getAttribute, setAttr = Element.prototype.setAttribute;
  const brand = ns.domAccessor('nodeType', false, 'SVGElement');
  const local = ns.domAccessor('localName', false, 'Element');
  const parent = ns.domAccessor('parentElement', false, 'Node');
  const connected = ns.domAccessor('isConnected', false, 'Node');
  const ownerDocument = ns.domAccessor('ownerDocument', false, 'Node');
  const styles = globalThis.getComputedStyle;
  const styleProperty = CSSStyleDeclaration.prototype.getPropertyValue;
  const animated = 'SVGAnimatedLength', lengths = 'SVGLength';
  const finite = Number.isFinite, fround = Math.fround, trunc = Math.trunc;
  const max = Math.max, min = Math.min, abs = Math.abs;
  const stringValue = String, lower = String.prototype.toLowerCase;
  const regexExec = RegExp.prototype.exec, precision = Number.prototype.toPrecision;
  const Exception = ns.DOMException, ErrorType = TypeError;
  const suffix = ['', '', '%', 'em', 'ex', 'px', 'cm', 'mm', 'in', 'pt', 'pc'];
  const factors = [0, 1, 0, 0, 0, 1, 96 / 2.54, 96 / 25.4, 96, 96 / 72, 16];
  const re = /^[\t\n\f\r ]*([+-]?(?:\d+(?:\.\d+)?|\.\d+)(?:[eE][+-]?\d+)?)(%|em|ex|px|cm|mm|in|pt|pc)?[\t\n\f\r ]*$/i;
  function state(map, value) {
    const result = getRecord(value);
    if (!result || !own(result,'kind') || result.kind !== map) throw new ErrorType('Illegal invocation');
    return result;
  }
  function parse(text) {
    if (text === null) return [1, 0];
    const match = apply(regexExec, re, [text]);
    if (!match) return null;
    const raw = +match[1];
    const number = fround(max(-3.4028234663852886e38, min(3.4028234663852886e38, raw)));
    // The numeric grammar excludes NaN; saturation makes all parsed values finite.
    const unit = apply(lower, match[2] || '', []);
    let type = 1;
    for (let i = 2; i < suffix.length; i++) if (unit === suffix[i]) { type = i; break; }
    return [type, number];
  }
  const defaults = {
    linearGradient: {x1:'0%',y1:'0%',x2:'100%',y2:'0%'},
    radialGradient: {cx:'50%',cy:'50%',r:'50%',fx:'50%',fy:'50%',fr:'0%'},
    marker: {markerWidth:'3',markerHeight:'3'},
    mask: {x:'-10%',y:'-10%',width:'120%',height:'120%'},
  };
  function current(s) {
    const sample=s.readonly && typeof ns.smilLengthSample==='function' ? ns.smilLengthSample(s.owner,s.name) : null;
    const value=sample === null ? apply(getAttr,s.owner,[s.name]) : sample, tag=apply(local,s.owner,[]);
    const fallback=own(defaults,tag) && own(defaults[tag],s.name) ? defaults[tag][s.name] : null;
    return (value === null ? null : parse(value)) || parse(fallback);
  }
  function text(number) {
    if (number === 0) return '0';
    if (abs(number) >= 1e21) return stringValue(+apply(precision, number, [6]));
    for (let digits = 1; digits <= 9; digits++) {
      const value = apply(precision, number, [digits]);
      if (fround(+value) === number) return stringValue(+value);
    }
    return stringValue(number);
  }
  function input(value) {
    const number = fround(+value);
    if (!finite(number)) throw new ErrorType('The provided float value is non-finite');
    return number;
  }
  function writable(s) { if (s.readonly) throw new Exception('The object is read-only.', 'NoModificationAllowedError'); }
  function write(s, type, value) {
    writable(s);
    apply(setAttr, s.owner, [s.name, text(value) + suffix[type]]);
  }
  // Relative lengths need a connected SVG and trusted host/layout evidence.
  function localRelativeFactor(s, type) {
    if (!apply(connected,s.owner,[])) throw new Exception('Length requires a viewport or font context.', 'NotSupportedError');
    if (type === 2) {
      let node=s.owner, depth=0;
      while(node && depth++<512){
        const style=apply(styles,undefined,[node]);
        if(apply(styleProperty,style,['display'])==='none') return 0;
        node=apply(parent,node,[]);
      }
      if(node) throw new Exception('Length requires a bounded style context.', 'NotSupportedError');
      const axis=(s.name==='r' || s.name==='fr') ? 'r' : (s.name==='y' || s.name==='cy' || s.name==='fy' || s.name==='y1' || s.name==='y2' || s.name==='height' || s.name==='ry' || s.name==='refY' || s.name==='markerHeight') ? 'y' : 'x';
      const basis=typeof ns.svgViewportBasis==='function' ? ns.svgViewportBasis(s.owner,axis) : null;
      if(typeof basis==='number' && finite(basis) && basis>=0) return basis/100;
    } else if (type === 3) {
      try {
        const provider=ns.layoutUsedSize;
        const box=typeof provider==='function' ? provider(s.owner) : null;
        if(box && typeof box[4]==='number' && finite(box[4]) && box[4]>=0) return box[4];
      } catch (_) { /* A missing host result cannot prove a font basis. */ }
    }
    throw new Exception('Length requires a viewport or font context.', 'NotSupportedError');
  }
  // The current document, rather than the borrowed method's realm or the
  // wrapper's creation realm, owns viewport and font inputs after adoption.
  function factor(s,type) {
    if (factors[type]) return factors[type];
    const document=apply(ownerDocument,s.owner,[]), factory=creationService(document);
    if(typeof factory!=='function') throw new Exception('Length document realm unavailable.', 'NotSupportedError');
    return apply(factory.resolve,undefined,[s,type]);
  }
  function pixels(s, type, value) {
    const result = fround(value * factor(s,type));
    return max(-33554428, min(33554428, result));
  }
  function unit(value) {
    const converted = +value;
    const number = !finite(converted) || converted === 0 ? 0 : (trunc(converted) % 65536 + 65536) % 65536;
    return number;
  }
  function validateUnit(number) { if (number < 1 || number > 10) throw new Exception('Invalid length unit.', 'NotSupportedError'); }
  function accessor(proto, name, getter, setter) {
    const d = {configurable:true, enumerable:true, get:make(getter,'get '+name,0)};
    if (setter) d.set = make(setter,'set '+name,1);
    define(proto,name,d);
  }
  function method(proto, name, count, fn) { define(proto,name,{configurable:true,enumerable:true,writable:true,value:make(fn,name,count)}); }
  const ap = SVGAnimatedLength.prototype, lp = SVGLength.prototype;
  accessor(ap,'baseVal',function(){ return state(animated,this).base; });
  accessor(ap,'animVal',function(){ return state(animated,this).anim; });
  accessor(lp,'unitType',function(){ return current(state(lengths,this))[0]; });
  accessor(lp,'value',function(){ const v = current(state(lengths,this)); return pixels(state(lengths,this),v[0],v[1]); },function(value){
    const s = state(lengths,this), n = input(value), u = current(s)[0];
    writable(s);
    const basis=factor(s,u);
    write(s,u,basis===0 ? 0 : fround(n/basis));
  });
  accessor(lp,'valueInSpecifiedUnits',function(){ return current(state(lengths,this))[1]; },function(value){ const s=state(lengths,this), n=input(value), u=current(s)[0]; write(s,u,n); });
  accessor(lp,'valueAsString',function(){ const v=current(state(lengths,this)); return text(v[1])+suffix[v[0]]; },function(value){
    const s=state(lengths,this); if(typeof value==='symbol') throw new ErrorType('Cannot convert a Symbol value to a string');
    const textValue=stringValue(value); writable(s);
    const parsed=parse(textValue); if(!parsed) throw new Exception('Invalid SVG length.', 'SyntaxError'); write(s,parsed[0],parsed[1]);
  });
  for (let i=0;i<suffix.length;i++) {
    const names=['UNKNOWN','NUMBER','PERCENTAGE','EMS','EXS','PX','CM','MM','IN','PT','PC'];
    const key='SVG_LENGTHTYPE_'+names[i], desc={value:i,enumerable:true,writable:false,configurable:true};
    define(SVGLength,key,desc); define(lp,key,desc);
  }
  method(lp,'convertToSpecifiedUnits',1,function(value){
    const s=state(lengths,this); if(arguments.length<1)throw new ErrorType('1 argument required');
    const target=unit(value); writable(s); validateUnit(target);
    const old=current(s), px=pixels(s,old[0],old[1]), basis=factor(s,target);
    write(s,target,basis===0 ? 0 : fround(px/basis));
  });
  method(lp,'newValueSpecifiedUnits',2,function(type,value){
    const s=state(lengths,this); if(arguments.length<2)throw new ErrorType('2 arguments required');
    const u=unit(type), n=input(value); writable(s); validateUnit(u); write(s,u,n);
  });
  // Private element records preserve SameObject across borrowed getters and adoption.
  // The factory runs in the wrapper's creation realm, so new values get its prototypes.
  const factory=function(owner,name){
    let record=getRecord(owner);
    if(!record){record=create(null);setRecord(owner,record);}
    let values=own(record,'svgLengthValues') ? record.svgLengthValues : null;
    if(!values){values=create(null);define(record,'svgLengthValues',{__proto__:null,value:values,writable:true,configurable:true});}
    if(values[name])return values[name];
    const value=create(ap), base=create(lp), anim=create(lp);
    setRecord(base,{__proto__:null,kind:lengths,owner,name,readonly:false});
    setRecord(anim,{__proto__:null,kind:lengths,owner,name,readonly:true});
    setRecord(value,{__proto__:null,kind:animated,base,anim});
    values[name]=value; return value;
  };
  define(factory,'resolve',{value:localRelativeFactor});
  define(ns,'svgLengthFactory',{configurable:true,value:factory});
  const attrMap = {SVGRectElement:['rect','x','y','width','height','rx','ry'],SVGCircleElement:['circle','cx','cy','r'],SVGEllipseElement:['ellipse','cx','cy','rx','ry'],SVGLineElement:['line','x1','y1','x2','y2'],SVGUseElement:['use','x','y','width','height'],SVGImageElement:['image','x','y','width','height'],SVGLinearGradientElement:['linearGradient','x1','y1','x2','y2'],SVGRadialGradientElement:['radialGradient','cx','cy','r','fx','fy','fr'],SVGMarkerElement:['marker','refX','refY','markerWidth','markerHeight'],SVGMaskElement:['mask','x','y','width','height'],SVGPatternElement:['pattern','x','y','width','height']};
  for (const [type, spec] of Object.entries(attrMap)) {
    const proto=globalThis[type].prototype, tag=spec[0];
    for (let i=1;i<spec.length;i++) {
      const name=spec[i];
      accessor(proto,name,function(){
        apply(brand,this,[]); if(apply(local,this,[])!==tag)throw new ErrorType('Illegal invocation');
        const record=getRecord(this), values=record && own(record,'svgLengthValues') ? record.svgLengthValues : null;
        if(values && values[name]) return values[name];
        const factory=creationService(this);
        if(typeof factory!=='function') throw new ErrorType('SVG length owner realm unavailable');
        return apply(factory,undefined,[this,name]);
      });
    }
  }
})();
