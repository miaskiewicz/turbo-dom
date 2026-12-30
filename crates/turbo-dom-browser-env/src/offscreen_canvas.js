(function(){
  'use strict';
  const g=globalThis,ns=__tsNs,make=ns.makeNativeFunction,host=ns.canvasBitmapHost;delete ns.canvasBitmapHost;ns.canvasFrameHost=host;
  const define=Object.defineProperty,create=Object.create,setProto=Object.setPrototypeOf,apply=Reflect.apply,construct=Reflect.construct;
  const TypeErrorType=TypeError,Exception=DOMException,U8=Uint8Array,Target=EventTarget,BitmapProto=ImageBitmap.prototype;
  const finite=Number.isFinite,trunc=Math.trunc,resolve=Promise.resolve.bind(Promise),reject=Promise.reject.bind(Promise);
  const document=g.document,createElement=document.createElement,settings=['alpha','colorSpace','colorType','desynchronized','willReadFrequently'];
  // PNG encoder (RGBA8, filter 0, uncompressed zlib stored blocks). Chrome 158
  // parity for OffscreenCanvas.convertToBlob('image/png'): bytes decode to the
  // exact straight-alpha RGBA that getImageData reports. Byte-wise differences
  // vs Chrome's compressed stream are collapsed by the decode step in tests.
  const CRC=new Uint32Array(256);
  for(let i=0;i<256;i++){let c=i;for(let j=0;j<8;j++)c=(c&1)?(0xEDB88320^(c>>>1)):(c>>>1);CRC[i]=c;}
  const crc32=(data,start,end)=>{let c=0xFFFFFFFF;for(let i=start;i<end;i++)c=CRC[(c^data[i])&0xFF]^(c>>>8);return (c^0xFFFFFFFF)>>>0;};
  const adler32=data=>{let a=1,b=0;for(let i=0;i<data.length;i++){a=(a+data[i])%65521;b=(b+a)%65521;}return ((b<<16)|a)>>>0;};
  const be32=(buf,at,value)=>{buf[at]=(value>>>24)&0xFF;buf[at+1]=(value>>>16)&0xFF;buf[at+2]=(value>>>8)&0xFF;buf[at+3]=value&0xFF;};
  const pngChunk=(tag,data)=>{const buf=new U8(12+data.length);be32(buf,0,data.length);buf[4]=tag.charCodeAt(0);buf[5]=tag.charCodeAt(1);buf[6]=tag.charCodeAt(2);buf[7]=tag.charCodeAt(3);buf.set(data,8);be32(buf,8+data.length,crc32(buf,4,8+data.length));return buf;};
  const encodePng=(rgba,w,h)=>{
    const stride=w*4,rowLen=stride+1,filtered=new U8(h*rowLen);
    for(let y=0;y<h;y++){filtered[y*rowLen]=0;filtered.set(rgba.subarray(y*stride,(y+1)*stride),y*rowLen+1);}
    const n=filtered.length,blocks=Math.max(1,Math.ceil(n/0xFFFF));
    const zlib=new U8(2+5*blocks+n+4);zlib[0]=0x78;zlib[1]=0x01;
    let off=2,at=0;
    do{const len=Math.min(n-at,0xFFFF),last=(at+len===n)?1:0;
      zlib[off]=last;zlib[off+1]=len&0xFF;zlib[off+2]=(len>>>8)&0xFF;zlib[off+3]=(~len)&0xFF;zlib[off+4]=((~len)>>>8)&0xFF;
      zlib.set(filtered.subarray(at,at+len),off+5);off+=5+len;at+=len;}while(at<n);
    be32(zlib,off,adler32(filtered));
    const ihdr=new U8(13);be32(ihdr,0,w);be32(ihdr,4,h);ihdr[8]=8;ihdr[9]=6;
    const parts=[new U8([0x89,0x50,0x4E,0x47,0x0D,0x0A,0x1A,0x0A]),pngChunk('IHDR',ihdr),pngChunk('IDAT',zlib),pngChunk('IEND',new U8(0))];
    let total=0;for(const p of parts)total+=p.length;
    const out=new U8(total);let o=0;for(const p of parts){out.set(p,o);o+=p.length;}return out;
  };
  const canvasProto=g.HTMLCanvasElement.prototype,getContext=canvasProto.getContext;
  const width=Object.getOwnPropertyDescriptor(canvasProto,'width'),height=Object.getOwnPropertyDescriptor(canvasProto,'height');
  const dimension=value=>{const number=+value;if(!finite(number))throw new TypeErrorType('Invalid OffscreenCanvas dimension');const integer=trunc(number);if(integer<0||integer>=18446744073709551616)throw new TypeErrorType('Invalid OffscreenCanvas dimension');if(integer>2147483647)throw new Exception('OffscreenCanvas dimension exceeds the supported range','NotSupportedError');return integer;};
  const setRecord=ns.platformSetRecord,setAttributeNS=Element.prototype.setAttributeNS;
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
    const internal={__proto__:null,placeholder:null,detached:false};
    setRecord(source,{__proto__:null,kind:'OffscreenCanvas'});
    const check=()=>{
      if(internal.detached)throw new Exception("Failed to execute 'getContext' on 'OffscreenCanvas': OffscreenCanvas object is detached",'InvalidStateError');
    };
    const bind=()=>{host.setImageSourceState(source,apply(width.get,backing,[])&&apply(height.get,backing,[])?'offscreen-canvas':'empty-offscreen-canvas');host.bindOffscreen(source,backing,internal);};
    internal.width=()=>apply(width.get,backing,[]);internal.height=()=>apply(height.get,backing,[]);internal.hasContext=()=>!!context;
    internal.resize=(name,value)=>{
      apply(name==='width'?width.set:height.set,backing,[value]);
      if(internal.placeholder)apply(setAttributeNS,internal.placeholder,[null,name,''+value]);
      bind();
    };
    internal.attach=canvas=>{
      internal.placeholder=canvas;
      host.link(canvas,backing);
    };
    internal.move=()=>{
      if(internal.detached)throw new Exception("Failed to execute 'structuredClone' on 'Window': An OffscreenCanvas could not be transferred because it was detached.",'DataCloneError');
      if(context)throw new Exception("Failed to execute 'structuredClone' on 'Window': An OffscreenCanvas could not be transferred because it had a rendering context.",'InvalidStateError');
      // Without a rendering context the old bitmap is empty. Allocate before detaching.
      const copy=new Offscreen(internal.width(),internal.height());
      if(internal.placeholder)state(copy).attach(internal.placeholder);
      internal.placeholder=null;
      internal.detached=true;
      internal.resize('width',0);
      internal.resize('height',0);
      return copy;
    };
    internal.check=check;
    internal.context=(options)=>{
      if(options!=null&&typeof options!=='object'&&typeof options!=='function')throw new TypeErrorType('Canvas settings must be a dictionary');
      if(options!=null){for(let i=0;i<settings.length;i++){const name=settings[i],raw=options[name];if(raw===undefined)continue;const text=name==='colorSpace'||name==='colorType'?`${raw}`:!!raw;if((name==='alpha'&&!text)||(name==='colorSpace'&&text!=='srgb')||(name==='colorType'&&text!=='unorm8')||((name==='desynchronized'||name==='willReadFrequently')&&text))throw new Exception('OffscreenCanvas settings are not supported','NotSupportedError');}}
      if(!context){
        context=apply(getContext,backing,['2d']);host.bindOffscreenContext(source,context);setProto(context,ctxProto);define(context,'canvas',{configurable:true,enumerable:true,get:contextCanvas});
        // Chrome 158 OffscreenCanvasRenderingContext2D.getImageData: read the
        // backing's straight-alpha pixels via the host's proven snapshot path
        // (bypasses HTMLCanvas's fingerprinting-defence seed stream, which
        // page script can still trip on an HTMLCanvasElement). Pixel-work is
        // capped at 64 M samples per CLAUDE.md.
        define(context,'getImageData',{configurable:true,enumerable:true,writable:true,value:make(function getImageData(sx,sy,sw,sh){
          if(!host.offscreenContextSource(this))throw new TypeErrorType('Illegal invocation');
          if(arguments.length<4)throw new TypeErrorType('getImageData requires four arguments');
          let x=trunc(+sx),y=trunc(+sy),w=trunc(+sw),h=trunc(+sh);
          if(!finite(x)||!finite(y)||!finite(w)||!finite(h))throw new TypeErrorType('getImageData requires finite integer arguments');
          if(!w||!h)throw new Exception("Failed to execute 'getImageData' on 'OffscreenCanvasRenderingContext2D': The source width is 0.",'IndexSizeError');
          if(w<0){x+=w;w=-w;}if(h<0){y+=h;h=-h;}
          if(w*h>67108864)throw new Exception('OffscreenCanvas readback exceeds the pixel-work budget','NotSupportedError');
          const opts=arguments[4];
          if(opts!=null&&typeof opts!=='object'&&typeof opts!=='function')throw new TypeErrorType('ImageData settings must be a dictionary');
          if(opts!=null){const cs=opts.colorSpace,pf=opts.pixelFormat;if(cs!==undefined&&`${cs}`!=='srgb')throw new Exception('OffscreenCanvas readback color space is not supported','NotSupportedError');if(pf!==undefined&&`${pf}`!=='rgba-unorm8')throw new Exception('OffscreenCanvas readback pixel format is not supported','NotSupportedError');}
          const pixels=host.snapshotImageSource(source);if(!pixels)throw new Exception('OffscreenCanvas pixels or origin are not proved','NotSupportedError');
          const data=new U8(w*h*4);
          const srcW=pixels.width,srcH=pixels.height,src=pixels.rgba;
          const left=x<0?-x:0,top=y<0?-y:0,right=x+w>srcW?srcW-x:w,bottom=y+h>srcH?srcH-y:h;
          for(let row=top;row<bottom;row++)for(let col=left;col<right;col++){
            const sIdx=((y+row)*srcW+(x+col))*4,dIdx=(row*w+col)*4;
            data[dIdx]=src[sIdx];data[dIdx+1]=src[sIdx+1];data[dIdx+2]=src[sIdx+2];data[dIdx+3]=src[sIdx+3];
          }
          return new g.ImageData(new Uint8ClampedArray(data.buffer),w,h,{__proto__:null,colorSpace:'srgb',pixelFormat:'rgba-unorm8'});
        },'getImageData',4)});
      }
      return context;
    };
    internal.transfer=()=>{
      if(!context)throw new Exception('OffscreenCanvas has no rendering context','InvalidStateError');
      if(!internal.width()||!internal.height())throw new Exception('OffscreenCanvas has zero area','UnknownError');
      const pixels=host.snapshotImageSource(source);if(!pixels)throw new Exception('OffscreenCanvas pixels or origin are not proved','NotSupportedError');
      const bitmap=create(BitmapProto);host.setImageSourceState(bitmap,'image-bitmap');host.setImageSourcePixels(bitmap,pixels.width,pixels.height,new U8(pixels.rgba));host.colorRecord(bitmap,{__proto__:null,bitmapFormat:'RGBA'});
      if(!host.clearPatternSource(backing))throw new Exception('OffscreenCanvas bitmap could not be cleared','NotSupportedError');return bitmap;
    };
    internal.encode=(options)=>{
      if(options!=null&&typeof options!=='object'&&typeof options!=='function')throw new TypeErrorType('OffscreenCanvas settings must be a dictionary');
      if(internal.detached)throw new Exception('OffscreenCanvas is detached','InvalidStateError');
      const w=internal.width(),h=internal.height();
      if(!w||!h)throw new Exception("Failed to execute 'convertToBlob' on 'OffscreenCanvas': The size of the source is 0.",'IndexSizeError');
      // Chrome 158 falls back to PNG for every unsupported image type and
      // ignores quality for image/png, so this binding does too.
      const BlobCtor=g.Blob;
      if(typeof BlobCtor!=='function')throw new Exception('OffscreenCanvas encoding requires the Blob interface','NotSupportedError');
      const pixels=host.snapshotImageSource(source);if(!pixels)throw new Exception('OffscreenCanvas pixels or origin are not proved','NotSupportedError');
      return new BlobCtor([encodePng(new U8(pixels.rgba),pixels.width,pixels.height)],{__proto__:null,type:'image/png'});
    };
    bind();return source;
  },'OffscreenCanvas',2,true,true);
  Offscreen.prototype=proto;setProto(Offscreen,Target);
  for(const name of ['width','height'])define(proto,name,{configurable:true,enumerable:true,get:make(function(){return state(this)[name]();},'get '+name,0),set:make(function(value){const valueState=state(this);valueState.resize(name,dimension(value));},'set '+name,1)});
  define(proto,'getContext',{configurable:true,enumerable:true,writable:true,value:make(function getContext(kind,options){const value=state(this);if(arguments.length<1)throw new TypeErrorType('1 argument required');kind=`${kind}`;value.check();if(kind==='2d')return value.context(options);if(kind==='webgl'||kind==='webgl2'||kind==='webgpu'||kind==='bitmaprenderer')return null;throw new TypeErrorType('Invalid OffscreenRenderingContextId');},'getContext',1)});
  define(proto,'transferToImageBitmap',{configurable:true,enumerable:true,writable:true,value:make(function transferToImageBitmap(){return state(this).transfer();},'transferToImageBitmap',0)});
  define(proto,'convertToBlob',{configurable:true,enumerable:true,writable:true,value:make(function convertToBlob(options){try{return resolve(state(this).encode(options));}catch(error){return reject(error);}},'convertToBlob',0)});
  define(proto,'constructor',{configurable:true,writable:true,value:Offscreen});define(proto,Symbol.toStringTag,{configurable:true,value:'OffscreenCanvas'});define(Offscreen,'prototype',{writable:false});
  // The host serializer validates the graph before committing a direct transfer.
  host.cloneOffscreen=(source,list)=>{
    const original=state(source);
    if(!list || list.length!==1 || list[0]!==source)throw new Exception("Failed to execute 'structuredClone' on 'Window': An OffscreenCanvas could not be cloned because it was not transferred.",'DataCloneError');
    return original.move();
  };
  // DOM-DEVIATION:canvas-placeholder-size: Chrome lays out the content attributes.
  host.layoutSize=canvas=>{
    if(!ns.domSpecMode(document,'canvas-placeholder-size') || host.bitmap(canvas)===canvas)return null;
    return host.size(canvas);
  };
  host.offscreenFor=canvas=>{
    const size=host.size(canvas);
    if(!size)throw new Exception('Canvas has no live host','NotSupportedError');
    const source=new Offscreen(size[0],size[1]);
    state(source).attach(canvas);
    return source;
  };
  const error="Failed to execute 'transferControlToOffscreen' on 'HTMLCanvasElement': ";
  define(canvasProto,'transferControlToOffscreen',{configurable:true,enumerable:true,writable:true,value:make(function transferControlToOffscreen(){
    const provider=host.owner(this);
    if(provider.bitmap(this)!==this)throw new Exception(error+'Cannot transfer control from a canvas for more than one time.','InvalidStateError');
    if(provider.readContext(this))throw new Exception(error+'Cannot transfer control from a canvas that has a rendering context.','InvalidStateError');
    return provider.offscreenFor(this);
  },'transferControlToOffscreen',0)});
  define(g,'OffscreenCanvas',{configurable:true,writable:true,value:Offscreen});
})();
