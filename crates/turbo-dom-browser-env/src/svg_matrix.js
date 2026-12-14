// Branded SVGMatrix affine values. Layout-backed CTM remains a host concern.
(() => {
  'use strict';
  const ns=__tsNs, make=ns.makeNativeFunction;
  const getRecord=globalThis.__getCollectionRecord, setRecord=globalThis.__setCollectionRecord;
  const creationService=globalThis.__getSVGLengthCreationService;
  delete globalThis.__getSVGLengthCreationService;
  const apply=Reflect.apply, define=Object.defineProperty, getDescriptor=Object.getOwnPropertyDescriptor, create=Object.create, own=Object.hasOwn;
  const finite=Number.isFinite, sin=Math.sin, cos=Math.cos, tan=Math.tan, atan2=Math.atan2, pi=Math.PI;
  const ErrorType=TypeError, Exception=ns.DOMException;
  const brand=ns.domAccessor('nodeType',false,'SVGElement'), local=ns.domAccessor('localName',false,'Element');
  const proto=SVGMatrix.prototype, names=['a','b','c','d','e','f'];
  function state(value){const s=getRecord(value);if(!s || !own(s,'kind') || s.kind!=='SVGMatrix')throw new ErrorType('Illegal invocation');return s;}
  function number(value){const n=+value;if(!finite(n))throw new ErrorType('The provided double value is non-finite');return n;}
  function required(args,count){if(args.length<count)throw new ErrorType(count+' arguments required');}
  function fresh(values){const value=create(proto);setRecord(value,{__proto__:null,kind:'SVGMatrix',values,make:fresh});return value;}
  function multiply(a,b){return [a[0]*b[0]+a[2]*b[1],a[1]*b[0]+a[3]*b[1],a[0]*b[2]+a[2]*b[3],a[1]*b[2]+a[3]*b[3],a[0]*b[4]+a[2]*b[5]+a[4],a[1]*b[4]+a[3]*b[5]+a[5]];}
  function matrix(value,b){const s=state(value);return s.make(multiply(s.values,b));}
  function rotation(angle){const s=sin(angle),c=cos(angle);return [c,s,-s,c,0,0];}
  function method(name,length,fn){define(proto,name,{configurable:true,enumerable:true,writable:true,value:make(fn,name,length)});}
  for(let i=0;i<names.length;i++){
    const name=names[i];define(proto,name,{configurable:true,enumerable:true,
      get:make(function(){return state(this).values[i]},'get '+name,0),
      set:make(function(value){const s=state(this);s.values[i]=number(value)},'set '+name,1)});
  }
  method('flipX',0,function(){return matrix(this,[-1,0,0,1,0,0]);});
  method('flipY',0,function(){return matrix(this,[1,0,0,-1,0,0]);});
  method('inverse',0,function(){const s=state(this),v=s.values,det=v[0]*v[3]-v[1]*v[2];if(!det || !finite(det))throw new Exception('Matrix is not invertible.','InvalidStateError');return s.make([v[3]/det,-v[1]/det,-v[2]/det,v[0]/det,(v[2]*v[5]-v[3]*v[4])/det,(v[1]*v[4]-v[0]*v[5])/det]);});
  method('multiply',1,function(other){const s=state(this);required(arguments,1);const b=state(other);return s.make(multiply(s.values,b.values));});
  method('rotate',1,function(angle){state(this);required(arguments,1);return matrix(this,rotation(number(angle)*pi/180));});
  method('rotateFromVector',2,function(x,y){state(this);required(arguments,2);const a=number(x),b=number(y);if(a===0 || b===0)throw new Exception('Both vector components must be nonzero.','InvalidAccessError');return matrix(this,rotation(atan2(b,a)));});
  method('scale',1,function(value){state(this);required(arguments,1);const n=number(value);return matrix(this,[n,0,0,n,0,0]);});
  method('scaleNonUniform',2,function(x,y){state(this);required(arguments,2);const a=number(x),b=number(y);return matrix(this,[a,0,0,b,0,0]);});
  method('skewX',1,function(value){state(this);required(arguments,1);return matrix(this,[1,0,tan(number(value)*pi/180),1,0,0]);});
  method('skewY',1,function(value){state(this);required(arguments,1);return matrix(this,[1,tan(number(value)*pi/180),0,1,0,0]);});
  method('translate',2,function(x,y){state(this);required(arguments,2);const a=number(x),b=number(y);return matrix(this,[1,0,0,1,a,b]);});
  define(ns.svgLengthFactory,'matrix',{value:()=>fresh([1,0,0,1,0,0])});
  const previousFactory=getDescriptor(ns,'makeSVGMatrix');
  if(!previousFactory) define(ns,'makeSVGMatrix',{value:()=>fresh([1,0,0,1,0,0])});
  else if(!own(previousFactory,'value') || typeof previousFactory.value!=='function' || previousFactory.configurable || previousFactory.writable || previousFactory.enumerable) throw new ErrorType('Invalid SVG matrix factory');
  define(SVGSVGElement.prototype,'createSVGMatrix',{configurable:true,enumerable:true,writable:true,value:make(function(){
    apply(brand,this,[]);if(apply(local,this,[])!=='svg')throw new ErrorType('Illegal invocation');
    const factory=creationService(this);if(typeof factory!=='function')throw new ErrorType('SVG matrix owner realm unavailable');
    return apply(factory.matrix,undefined,[]);
  },'createSVGMatrix',0)});
})();
