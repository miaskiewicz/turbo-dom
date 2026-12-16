(function(){
  'use strict';
  const g=globalThis,ns=__tsNs,make=ns.makeNativeFunction,host=ns.canvasBitmapHost;delete ns.canvasBitmapHost;ns.canvasFrameHost=host;
  const define=Object.defineProperty,create=Object.create,setProto=Object.setPrototypeOf,apply=Reflect.apply,construct=Reflect.construct;
  const TypeErrorType=TypeError,Exception=DOMException,U8=Uint8Array,Target=EventTarget,BitmapProto=ImageBitmap.prototype;
  const finite=Number.isFinite,trunc=Math.trunc,reject=Promise.reject.bind(Promise);
  const document=g.document,createElement=document.createElement,settings=['alpha','colorSpace','colorType','desynchronized','willReadFrequently'];
  const canvasProto=g.HTMLCanvasElement.prototype,getContext=canvasProto.getContext;
  const width=Object.getOwnPropertyDescriptor(canvasProto,'width'),height=Object.getOwnPropertyDescriptor(canvasProto,'height');
  const dimension=value=>{const number=+value;if(!finite(number))throw new TypeErrorType('Invalid OffscreenCanvas dimension');const integer=trunc(number);if(integer<0||integer>=18446744073709551616)throw new TypeErrorType('Invalid OffscreenCanvas dimension');if(integer>2147483647)throw new Exception('OffscreenCanvas dimension exceeds the supported range','NotSupportedError');return integer;};
  const state=source=>{const value=host.offscreenState(source);if(!value)throw new TypeErrorType('Illegal invocation');return value;};
  const ctxProto={};
  const Context=make(function OffscreenCanvasRenderingContext2D(){throw new TypeErrorType('Illegal constructor');},'OffscreenCanvasRenderingContext2D',0,true,false,false);Context.prototype=ctxProto;
  const contextCanvas=make(function(){const source=host.offscreenContextSource(this);if(!source)throw new TypeErrorType('Illegal invocation');return source;},'get canvas',0);
  define(ctxProto,'canvas',{configurable:true,enumerable:true,get:contextCanvas});define(ctxProto,'constructor',{configurable:true,writable:true,value:Context});define(ctxProto,Symbol.toStringTag,{configurable:true,value:'OffscreenCanvasRenderingContext2D'});define(Context,'prototype',{writable:false});
  define(g,'OffscreenCanvasRenderingContext2D',{configurable:true,writable:true,value:Context});
  const proto=create(Target.prototype);
  const Offscreen=make(function OffscreenCanvas(w,h){
    if(arguments.length<2)throw new TypeErrorType('2 arguments required');w=dimension(w);h=dimension(h);
    const source=construct(Target,[],new.target),backing=apply(createElement,document,['canvas']);
    apply(width.set,backing,[w]);apply(height.set,backing,[h]);let context=null;
    const internal={__proto__:null};
    const bind=()=>{host.setImageSourceState(source,apply(width.get,backing,[])&&apply(height.get,backing,[])?'offscreen-canvas':'empty-offscreen-canvas');host.bindOffscreen(source,backing,internal);};
    internal.width=()=>apply(width.get,backing,[]);internal.height=()=>apply(height.get,backing,[]);internal.hasContext=()=>!!context;
    internal.resize=(name,value)=>{apply(name==='width'?width.set:height.set,backing,[value]);bind();};
    internal.context=(options)=>{
      if(options!=null&&typeof options!=='object'&&typeof options!=='function')throw new TypeErrorType('Canvas settings must be a dictionary');
      if(options!=null){for(let i=0;i<settings.length;i++){const name=settings[i],raw=options[name];if(raw===undefined)continue;const text=name==='colorSpace'||name==='colorType'?`${raw}`:!!raw;if((name==='alpha'&&!text)||(name==='colorSpace'&&text!=='srgb')||(name==='colorType'&&text!=='unorm8')||((name==='desynchronized'||name==='willReadFrequently')&&text))throw new Exception('OffscreenCanvas settings are not supported','NotSupportedError');}}
      if(!context){context=apply(getContext,backing,['2d']);host.bindOffscreenContext(source,context);setProto(context,ctxProto);define(context,'canvas',{configurable:true,enumerable:true,get:contextCanvas});define(context,'getImageData',{configurable:true,enumerable:true,writable:true,value:make(function getImageData(){if(!host.offscreenContextSource(this))throw new TypeErrorType('Illegal invocation');throw new Exception('OffscreenCanvas pixel readback is not supported','NotSupportedError');},'getImageData',4)});}return context;
    };
    internal.transfer=()=>{
      if(!context)throw new Exception('OffscreenCanvas has no rendering context','InvalidStateError');
      if(!internal.width()||!internal.height())throw new Exception('OffscreenCanvas has zero area','UnknownError');
      const pixels=host.snapshotImageSource(source);if(!pixels)throw new Exception('OffscreenCanvas pixels or origin are not proved','NotSupportedError');
      const bitmap=create(BitmapProto);host.setImageSourceState(bitmap,'image-bitmap');host.setImageSourcePixels(bitmap,pixels.width,pixels.height,new U8(pixels.rgba));host.colorRecord(bitmap,{__proto__:null,bitmapFormat:'RGBA'});
      if(!host.clearPatternSource(backing))throw new Exception('OffscreenCanvas bitmap could not be cleared','NotSupportedError');return bitmap;
    };
    bind();return source;
  },'OffscreenCanvas',2,true,true);
  Offscreen.prototype=proto;setProto(Offscreen,Target);
  for(const name of ['width','height'])define(proto,name,{configurable:true,enumerable:true,get:make(function(){return state(this)[name]();},'get '+name,0),set:make(function(value){const valueState=state(this);valueState.resize(name,dimension(value));},'set '+name,1)});
  define(proto,'getContext',{configurable:true,enumerable:true,writable:true,value:make(function getContext(kind,options){const value=state(this);if(arguments.length<1)throw new TypeErrorType('1 argument required');kind=`${kind}`;if(kind==='2d')return value.context(options);if(kind==='webgl'||kind==='webgl2'||kind==='webgpu'||kind==='bitmaprenderer')return null;throw new TypeErrorType('Invalid OffscreenRenderingContextId');},'getContext',1)});
  define(proto,'transferToImageBitmap',{configurable:true,enumerable:true,writable:true,value:make(function transferToImageBitmap(){return state(this).transfer();},'transferToImageBitmap',0)});
  define(proto,'convertToBlob',{configurable:true,enumerable:true,writable:true,value:make(function convertToBlob(){try{state(this);return reject(new Exception('OffscreenCanvas encoding is not supported','NotSupportedError'));}catch(error){return reject(error);}},'convertToBlob',0)});
  define(proto,'constructor',{configurable:true,writable:true,value:Offscreen});define(proto,Symbol.toStringTag,{configurable:true,value:'OffscreenCanvas'});define(Offscreen,'prototype',{writable:false});
  define(g,'OffscreenCanvas',{configurable:true,writable:true,value:Offscreen});
})();
