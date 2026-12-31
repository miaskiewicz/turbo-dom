(function () {
  'use strict';
  const g=globalThis,ns=__tsNs,make=ns.makeNativeFunction;
  const host=g.__getCollectionRecord(g.document).canvasHost;
  ns.canvasBitmapHost=host;
  const define=Object.defineProperty,create=Object.create,apply=Reflect.apply,own=Object.hasOwn;
  const TypeErrorType=TypeError,RangeErrorType=RangeError,Exception=DOMException,U8=Uint8Array;
  const finite=Number.isFinite,trunc=Math.trunc,floor=Math.floor,ceil=Math.ceil,f32=Math.fround,includes=Array.prototype.includes;
  const sampleFloat=new Float32Array(1),sampleBits=new Uint32Array(sampleFloat.buffer);
  const nearest=(coordinate,ratio)=>{sampleFloat[0]=f32((coordinate+.5)*ratio);sampleBits[0]--;return floor(sampleFloat[0]);};
  const resolve=Promise.resolve.bind(Promise),reject=Promise.reject.bind(Promise);
  const proto={};
  const Bitmap=make(function ImageBitmap(){throw new TypeErrorType('Illegal constructor');},'ImageBitmap',0,true,false,false);
  Bitmap.prototype=proto;
  const size=source=>{const value=host.bitmapSize(source);if(!value)throw new TypeErrorType('Illegal invocation');return value;};
  for(const [name,index] of [['width',0],['height',1]])define(proto,name,{configurable:true,enumerable:true,get:make(function(){return size(this)[index];},'get '+name,0)});
  define(proto,'close',{configurable:true,enumerable:true,writable:true,value:make(function close(){size(this);host.setImageSourceState(this,'detached-image-bitmap');},'close',0)});
  define(proto,'constructor',{configurable:true,writable:true,value:Bitmap});
  define(proto,Symbol.toStringTag,{configurable:true,value:'ImageBitmap'});
  define(Bitmap,'prototype',{writable:false});
  define(g,'ImageBitmap',{configurable:true,writable:true,value:Bitmap});
  const enums={colorSpaceConversion:['default','none'],imageOrientation:['from-image','flipY','none'],premultiplyAlpha:['default','premultiply','none'],resizeQuality:['low','medium','high','pixelated']};
  const defaults={colorSpaceConversion:'default',imageOrientation:'from-image',premultiplyAlpha:'default',resizeQuality:'low'};
  const options=value=>{
    if(value!=null&&typeof value!=='object'&&typeof value!=='function')throw new TypeErrorType('ImageBitmapOptions must be a dictionary');
    const result={__proto__:null};
    const names=['colorSpaceConversion','imageOrientation','premultiplyAlpha','resizeHeight','resizeQuality','resizeWidth'];
    for(let i=0;i<names.length;i++){
      const name=names[i];
      const raw=value==null?undefined:value[name];
      if(name==='resizeHeight'||name==='resizeWidth'){
        if(raw===undefined)continue;const number=+raw;
        if(!finite(number))throw new TypeErrorType('Invalid bitmap resize dimension');
        const integer=trunc(number);
        if(integer<0||integer>=4294967296)throw new TypeErrorType('Invalid bitmap resize dimension');
        result[name]=integer;
      }else{
        const text=raw===undefined?defaults[name]:`${raw}`;
        if(!apply(includes,enums[name],[text]))throw new TypeErrorType('Invalid ImageBitmapOptions enum');result[name]=text;
      }
    }
    return result;
  };
  define(g,'createImageBitmap',{configurable:true,enumerable:true,writable:true,value:make(function createImageBitmap(source){
    try{
      if(arguments.length<1)throw new TypeErrorType('1 argument required');
      if(!host.isImageSource(source))throw new TypeErrorType('Invalid image source');
      const crop=arguments.length>=3;
      if(crop&&arguments.length<5)throw new TypeErrorType('5 arguments required');
      const sx=crop?+arguments[1]>>0:0,sy=crop?+arguments[2]>>0:0;
      let sw=crop?+arguments[3]>>0:0,sh=crop?+arguments[4]>>0:0;
      const opts=options(arguments[crop?5:1]);
      if(crop&&(!sw||!sh))throw new RangeErrorType('The crop rectangle has zero area');
      if(opts.resizeWidth===0||opts.resizeHeight===0)throw new Exception('The resize dimension is zero','InvalidStateError');
      if(opts.premultiplyAlpha!=='default'||opts.colorSpaceConversion!=='default')throw new Exception('Bitmap conversion is not supported','NotSupportedError');
      if(host.imageSourceState(source)===3)throw new Exception('The source ImageBitmap is detached','InvalidStateError');
      const pixels=host.snapshotImageSource(source);
      if(!pixels)throw new Exception('Image source pixels or origin are not proved','NotSupportedError');
      let left=sx,top=sy;if(!crop){sw=pixels.width;sh=pixels.height;}
      if(sw<0){left+=sw;sw=-sw;}if(sh<0){top+=sh;sh=-sh;}
      if(!sw||!sh)throw new Exception('The source has zero area','InvalidStateError');
      const width=opts.resizeWidth===undefined?(opts.resizeHeight===undefined?sw:ceil(sw*opts.resizeHeight/sh)):opts.resizeWidth;
      const height=opts.resizeHeight===undefined?(opts.resizeWidth===undefined?sh:ceil(sh*opts.resizeWidth/sw)):opts.resizeHeight;
      const resized=width!==sw||height!==sh;
      if(resized&&(opts.resizeQuality!=='pixelated'||sw>64||sh>64||width>64||height>64))throw new Exception('Only bounded pixelated bitmap resize is supported','NotSupportedError');
      if(width*height>1048576)throw new Exception('Bitmap exceeds the pixel budget','NotSupportedError');
      const bytes=new U8(width*height*4),ratioX=f32(1/f32(width/sw)),ratioY=f32(1/f32(height/sh));
      for(let y=0;y<height;y++)for(let x=0;x<width;x++){
        // Skia inverts the forward float scale, then biases nearest ties down.
        const sampleX=resized?nearest(x,ratioX):x;
        const outputY=opts.imageOrientation==='flipY'?height-1-y:y;
        const sampleY=resized?nearest(outputY,ratioY):outputY;
        const px=left+sampleX,py=top+sampleY;
        if(px<0||py<0||px>=pixels.width||py>=pixels.height)continue;
        const from=(py*pixels.width+px)*4,to=(y*width+x)*4,alpha=pixels.rgba[from+3];
        if(alpha){bytes[to]=pixels.rgba[from];bytes[to+1]=pixels.rgba[from+1];bytes[to+2]=pixels.rgba[from+2];bytes[to+3]=alpha;}
      }
      const bitmap=create(proto);host.setImageSourceState(bitmap,'image-bitmap');host.setImageSourcePixels(bitmap,width,height,bytes);
      const prior=host.colorRecord(source),offscreen=host.imageSourceState(source)===4&&host.offscreenState(source);
      const directOffscreen=offscreen&&offscreen.hasContext()&&!crop&&opts.imageOrientation==='from-image'&&opts.resizeWidth===undefined&&opts.resizeHeight===undefined;
      const format=host.isImageData(source)||host.canvasSourceKind(source)==='canvas'?'BGRA':directOffscreen?'RGBA':prior&&prior.bitmapFormat==='BGRA'?'BGRA':own(pixels,'bitmapFormat')?pixels.bitmapFormat:null;
      if(format)host.colorRecord(bitmap,{__proto__:null,bitmapFormat:format});
      return resolve(bitmap);
    }catch(error){return reject(error);}
  },'createImageBitmap',1)});
  // A bitmap transferred via `postMessage(bmp, [bmp])` is pre-allocated in the
  // destination realm by this factory. The serializer validates each source in
  // the sending realm, pre-creates destinations before `read_value`, and
  // detaches the sources after commit. Guest code never reaches this symbol:
  // the deserializer resolves it on `__tsNs` directly.
  ns.makeTransferredImageBitmap=(width,height,bytes)=>{
    const bitmap=create(proto);
    host.setImageSourceState(bitmap,'image-bitmap');
    host.setImageSourcePixels(bitmap,width,height,bytes);
    return bitmap;
  };
})();
