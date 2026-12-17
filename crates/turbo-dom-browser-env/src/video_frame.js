(function(){
  'use strict';
  const g=globalThis,ns=__tsNs,make=ns.makeNativeFunction,host=ns.canvasFrameHost;delete ns.canvasFrameHost;
  const define=Object.defineProperty,create=Object.create,apply=Reflect.apply,own=Object.hasOwn;
  const ErrorType=TypeError,Exception=DOMException,U8=Uint8Array;
  let Rect=DOMRectReadOnly;
  const finite=Number.isFinite,trunc=Math.trunc,f32=Math.fround,floor=Math.floor,includes=Array.prototype.includes,isView=ArrayBuffer.isView;
  const resolve=Promise.resolve.bind(Promise),reject=Promise.reject.bind(Promise);
  const descriptor=Object.getOwnPropertyDescriptor,ta=Object.getPrototypeOf(U8.prototype);
  const bufferLength=descriptor(ArrayBuffer.prototype,'byteLength').get,taBuffer=descriptor(ta,'buffer').get,taLength=descriptor(ta,'byteLength').get,taOffset=descriptor(ta,'byteOffset').get;
  const dvBuffer=descriptor(DataView.prototype,'buffer').get,dvLength=descriptor(DataView.prototype,'byteLength').get,dvOffset=descriptor(DataView.prototype,'byteOffset').get;
  const has=(array,value)=>apply(includes,array,[value]);
  const fail=message=>{throw new Exception(message,'NotSupportedError');};
  const dictionary=value=>{if(value!=null&&typeof value!=='object'&&typeof value!=='function')throw new ErrorType('A dictionary is required');return value||{__proto__:null};};
  const integer=(value,unsigned)=>{const number=+value;if(!finite(number))throw new ErrorType('Invalid integer');const n=trunc(number);if(unsigned?n<0||n>=18446744073709551616:n< -9223372036854775808||n>=9223372036854775808)throw new ErrorType('Integer is outside the supported range');return n===0?0:n;};
  const bytesOf=value=>{
    let buffer,offset=0,length;
    if(isView(value)){
      try{buffer=apply(taBuffer,value,[]);offset=apply(taOffset,value,[]);length=apply(taLength,value,[]);}
      catch(_){buffer=apply(dvBuffer,value,[]);offset=apply(dvOffset,value,[]);length=apply(dvLength,value,[]);}
      try{apply(bufferLength,buffer,[]);}catch(_){fail('Shared buffers are not supported');}
    }else{
      try{length=apply(bufferLength,value,[]);buffer=value;}catch(_){return null;}
    }
    return {__proto__:null,bytes:new U8(buffer,offset,length),length:length};
  };
  const colorEnums={__proto__:null,primaries:['bt709','bt470bg','smpte170m','bt2020','smpte432'],transfer:['bt709','smpte170m','iec61966-2-1','linear','pq','hlg'],matrix:['rgb','bt709','bt470bg','smpte170m','bt2020-ncl']};
  const colorProto={};
  const Color=make(function VideoColorSpace(init){init=dictionary(init);const value={__proto__:null};const names=['fullRange','matrix','primaries','transfer'];for(let i=0;i<names.length;i++){const name=names[i];const raw=init[name];if(raw==null)value[name]=null;else if(name==='fullRange')value[name]=!!raw;else{const text=`${raw}`;if(!has(colorEnums[name],text))throw new ErrorType('Invalid VideoColorSpace enum');value[name]=text;}}host.colorRecord(this,value);},'VideoColorSpace',0,true,true);Color.prototype=colorProto;
  const colorRecord=value=>{const record=host.colorRecord(value);if(!record||!own(record,'primaries'))throw new ErrorType('Illegal invocation');return record;};
  for(const name of ['primaries','transfer','matrix','fullRange'])define(colorProto,name,{configurable:true,enumerable:true,get:make(function(){return colorRecord(this)[name];},'get '+name,0)});
  define(colorProto,'toJSON',{configurable:true,enumerable:true,writable:true,value:make(function toJSON(){const c=colorRecord(this);return {fullRange:c.fullRange,matrix:c.matrix,primaries:c.primaries,transfer:c.transfer};},'toJSON',0)});
  define(colorProto,'constructor',{configurable:true,writable:true,value:Color});define(colorProto,Symbol.toStringTag,{configurable:true,value:'VideoColorSpace'});define(Color,'prototype',{writable:false});define(g,'VideoColorSpace',{configurable:true,writable:true,value:Color});
  if(!descriptor(Rect.prototype,'x')){
    const rectProto={},min=Math.min,max=Math.max;
    const RectImpl=make(function DOMRectReadOnly(x,y,w,h){host.colorRecord(this,{__proto__:null,rect:[x===undefined?0:+x,y===undefined?0:+y,w===undefined?0:+w,h===undefined?0:+h]});},'DOMRectReadOnly',0,true,true);RectImpl.prototype=rectProto;
    const rectRecord=value=>{const m=host.colorRecord(value);if(!m||!own(m,'rect'))throw new ErrorType('Illegal invocation');return m.rect;};
    const rectValue=(r,name)=>name==='x'?r[0]:name==='y'?r[1]:name==='width'?r[2]:name==='height'?r[3]:name==='left'?min(r[0],r[0]+r[2]):name==='right'?max(r[0],r[0]+r[2]):name==='top'?min(r[1],r[1]+r[3]):max(r[1],r[1]+r[3]);
    const rectNames=['x','y','width','height','top','right','bottom','left'];
    for(let i=0;i<rectNames.length;i++){const name=rectNames[i];define(rectProto,name,{configurable:true,enumerable:true,get:make(function(){return rectValue(rectRecord(this),name);},'get '+name,0)});}
    define(rectProto,'toJSON',{configurable:true,enumerable:true,writable:true,value:make(function toJSON(){const r=rectRecord(this),out={};for(let i=0;i<rectNames.length;i++)define(out,rectNames[i],{value:rectValue(r,rectNames[i]),writable:true,enumerable:true,configurable:true});return out;},'toJSON',0)});
    define(RectImpl,'fromRect',{configurable:true,enumerable:true,writable:true,value:make(function fromRect(init){init=dictionary(init);const h=init.height,hh=h===undefined?0:+h,w=init.width,ww=w===undefined?0:+w,x=init.x,xx=x===undefined?0:+x,y=init.y,yy=y===undefined?0:+y;return new RectImpl(xx,yy,ww,hh);},'fromRect',0)});
    // Install the mutable companion with the same rectangle record and read-only parent.
    const mutableProto=create(rectProto);
    const MutableRect=make(function DOMRect(x,y,w,h){host.colorRecord(this,{__proto__:null,mutable:true,rect:[x===undefined?0:+x,y===undefined?0:+y,w===undefined?0:+w,h===undefined?0:+h]});},'DOMRect',0,true,true);MutableRect.prototype=mutableProto;
    Object.setPrototypeOf(MutableRect,RectImpl);
    const mutableRecord=value=>{const m=host.colorRecord(value);if(!m||m.mutable!==true)throw new ErrorType('Illegal invocation');return m.rect;};
    for(let i=0;i<4;i++){const name=rectNames[i];define(mutableProto,name,{configurable:true,enumerable:true,get:make(function(){return mutableRecord(this)[i];},'get '+name,0),set:make(function(value){mutableRecord(this)[i]=+value;},'set '+name,1)});}
    define(MutableRect,'fromRect',{configurable:true,enumerable:true,writable:true,value:make(function fromRect(init){init=dictionary(init);const h=init.height,hh=h===undefined?0:+h,w=init.width,ww=w===undefined?0:+w,x=init.x,xx=x===undefined?0:+x,y=init.y,yy=y===undefined?0:+y;return new MutableRect(xx,yy,ww,hh);},'fromRect',0)});
    define(mutableProto,'constructor',{configurable:true,writable:true,value:MutableRect});define(mutableProto,Symbol.toStringTag,{configurable:true,value:'DOMRect'});define(MutableRect,'prototype',{writable:false});define(g,'DOMRect',{configurable:true,writable:true,value:MutableRect});
    define(rectProto,'constructor',{configurable:true,writable:true,value:RectImpl});define(rectProto,Symbol.toStringTag,{configurable:true,value:'DOMRectReadOnly'});define(RectImpl,'prototype',{writable:false});Rect=RectImpl;define(g,'DOMRectReadOnly',{configurable:true,writable:true,value:Rect});
  }
  ns.captureEditContextRect(g.DOMRect);
  const defaultColor={__proto__:null,fullRange:true,matrix:'rgb',primaries:'bt709',transfer:'iec61966-2-1'};
  const proto={};
  const record=source=>{const m=host.frameRecord(source);if(!m||typeof m.clone!=='function')throw new ErrorType('Illegal invocation');return m;};
  const active=source=>{const m=record(source);if(host.imageSourceState(source)!==6)throw new Exception('VideoFrame is closed','InvalidStateError');return m;};
  const copyOptions=(value,m)=>{
    value=dictionary(value);const space=value.colorSpace,format=value.format,layout=value.layout,rect=value.rect;
    if(space!==undefined||layout!==undefined||rect!==undefined)fail('VideoFrame copy layout, rect and color conversion are not supported');
    const text=format===undefined?m.format:`${format}`;if(text!=='RGBA'&&text!=='BGRA')fail('Only packed RGBA and BGRA copy formats are supported');return text;
  };
  const premul=(c,a)=>floor((c*a+127)/255);
  const canonical=(c,a)=>{
    if(!a)return 0;if(a===255)return c;
    const unit=f32(1/255),scale=f32(1/f32(a*unit));
    const value=f32(f32(f32(premul(c,a)*unit)*scale)*255),low=floor(value),fraction=value-low;
    return fraction>.5?low+1:fraction<.5?low:low%2?low+1:low;
  };
  const partial=bytes=>{const length=apply(taLength,bytes,[]);for(let i=3;i<length;i+=4)if(bytes[i]!==0&&bytes[i]!==255)return true;return false;};
  const publish=(rgba,w,h,timestamp,duration,format,planes,instance)=>{
    const source=instance||create(proto),m={__proto__:null,width:w,height:h,timestamp:timestamp,duration:duration,format:format,planes:new U8(planes||rgba)};
    const currentPixels=()=>{const pixels=host.snapshotImageSource(source);if(!pixels||pixels!==m.pixelRecord)fail('VideoFrame pixels, generation or origin are not proved');return pixels;};
    m.rect=()=>new Rect(0,0,w,h);m.color=closed=>new Color(closed?undefined:defaultColor);
    m.clone=()=>{active(source);const pixels=currentPixels();return publish(pixels.rgba,w,h,timestamp,duration,format,m.planes);};
    m.copy=(destination,options)=>{
      active(source);const outputFormat=copyOptions(options,m);active(source);const target=bytesOf(destination);if(!target)throw new ErrorType('VideoFrame.copyTo requires a byte buffer');if(target.length<w*h*4)throw new ErrorType('VideoFrame copy buffer is too small');currentPixels();
      const convert=outputFormat!==m.format;if(convert&&w*h>=4096&&partial(m.planes))fail('Large partial-alpha frame format conversion is not supported');
      for(let i=0;i<w*h*4;i+=4){const a=m.planes[i+3],r=convert?canonical(m.planes[i],a):m.planes[i],g=convert?canonical(m.planes[i+1],a):m.planes[i+1],b=convert?canonical(m.planes[i+2],a):m.planes[i+2];target.bytes[i]=outputFormat==='BGRA'?b:r;target.bytes[i+1]=g;target.bytes[i+2]=outputFormat==='BGRA'?r:b;target.bytes[i+3]=a;}
      return [{offset:0,stride:w*4}];
    };
    host.setImageSourceState(source,'video-frame');host.setImageSourcePixels(source,w,h,new U8(rgba));m.pixelRecord=host.snapshotImageSource(source);host.frameRecord(source,m);return source;
  };
  const Frame=make(function VideoFrame(source,init){
    if(arguments.length<1)throw new ErrorType('1 argument required');
    const input=bytesOf(source),sourceState=host.imageSourceState(source),prior=sourceState===6||sourceState===7?host.frameRecord(source):null;
    if(sourceState===7)throw new Exception('VideoFrame is closed','InvalidStateError');
    init=dictionary(init);const values={__proto__:null};
    const names=input?['codedHeight','codedWidth','colorSpace','displayHeight','displayWidth','duration','flip','format','layout','rotation','timestamp','transfer','visibleRect']:['alpha','displayHeight','displayWidth','duration','flip','rotation','timestamp','visibleRect'];
    for(let i=0;i<names.length;i++){
      const name=names[i],raw=init[name];
      if(raw===undefined){if(input&&(name==='codedHeight'||name==='codedWidth'||name==='format'||name==='timestamp'))throw new ErrorType(name+' is required');continue;}
      if(name==='timestamp')values[name]=integer(raw,false);
      else if(name==='duration')values[name]=integer(raw,true);
      else if(name==='codedHeight'||name==='codedWidth'||name==='displayHeight'||name==='displayWidth'){const n=integer(raw,true);if(n>=4294967296)throw new ErrorType('Invalid frame dimension');values[name]=n;}
      else if(name==='format'||name==='alpha')values[name]=`${raw}`;
      else if(name==='flip')values[name]=!!raw;
      else if(name==='rotation')values[name]=+raw;
      else values[name]=raw;
    }
    const timestamp=values.timestamp===undefined?(prior?prior.timestamp:undefined):integer(values.timestamp,false);if(timestamp===undefined)throw new ErrorType('VideoFrame timestamp is required');
    const duration=values.duration===undefined?(prior?prior.duration:null):integer(values.duration,true);
    if(values.alpha!==undefined&&`${values.alpha}`!=='keep')fail('Alpha discard is not supported');
    if(values.colorSpace!==undefined||values.layout!==undefined||values.transfer!==undefined||values.visibleRect!==undefined||values.rotation!==undefined&&+values.rotation!==0||values.flip!==undefined&&!!values.flip)fail('VideoFrame color, layout, crop, rotation and transfer options are not supported');
    if((values.displayWidth===undefined)!==(values.displayHeight===undefined))throw new ErrorType('displayWidth and displayHeight must be specified together');
    const displayWidth=values.displayWidth===undefined?undefined:integer(values.displayWidth,true),displayHeight=values.displayHeight===undefined?undefined:integer(values.displayHeight,true);
    let pixels,planes,w,h,format;
    if(input){
      if(values.format===undefined||values.codedWidth===undefined||values.codedHeight===undefined)throw new ErrorType('VideoFrame buffer format and dimensions are required');
      format=`${values.format}`;if(format!=='RGBA'&&format!=='BGRA')fail('Only packed RGBA and BGRA buffers are supported');w=integer(values.codedWidth,true);h=integer(values.codedHeight,true);if(!w||!h||w>32767||h>32767)throw new ErrorType('Invalid VideoFrame dimensions');if(w*h>1048576)fail('VideoFrame exceeds the pixel budget');const fresh=bytesOf(source);if(!fresh||fresh.length<w*h*4)throw new ErrorType('VideoFrame buffer is too small');
      pixels=new U8(w*h*4);for(let i=0;i<w*h*4;i+=4){pixels[i]=fresh.bytes[i+(format==='BGRA'?2:0)];pixels[i+1]=fresh.bytes[i+1];pixels[i+2]=fresh.bytes[i+(format==='BGRA'?0:2)];pixels[i+3]=fresh.bytes[i+3];}
    }else{
      if(!host.isImageSource(source)||host.isImageData(source))throw new ErrorType('Invalid VideoFrame image source');
      const current=host.imageSourceState(source),offscreen=(current===4||current===5)&&host.offscreenState(source);
      if(current===5||offscreen&&(!offscreen.hasContext()||!offscreen.width()||!offscreen.height()))throw new Exception('OffscreenCanvas has no usable source state','InvalidStateError');
      if(current===3||current===7)throw new Exception('VideoFrame source is detached or closed','InvalidStateError');
      const snapshot=host.snapshotImageSource(source);if(!snapshot)fail('VideoFrame source pixels or origin are not proved');w=snapshot.width;h=snapshot.height;if(w>32767||h>32767)throw new ErrorType('Invalid VideoFrame dimensions');
      const decoded=own(snapshot,'bitmapFormat')&&snapshot.bitmapFormat;
      const bitmap=sourceState===2&&host.colorRecord(source);format=prior&&prior.format||bitmap&&bitmap.bitmapFormat||decoded&&'BGRA'||(offscreen?'RGBA':host.canvasSourceKind(source)==='canvas'?'BGRA':null);if(format!=='RGBA'&&format!=='BGRA')fail('VideoFrame source format is not proved');
      pixels=new U8(snapshot.rgba);
      if(prior){if(snapshot!==prior.pixelRecord)fail('VideoFrame source generation is not proved');planes=prior.planes;}
      else{
        if(w*h>=4096&&partial(pixels))fail('Large partial-alpha image-source frame conversion is not supported');
        planes=new U8(w*h*4);const premultipliedBitmap=sourceState===2&&format==='BGRA';
        for(let i=0;i<w*h*4;i+=4){const a=pixels[i+3];for(let c=0;c<3;c++){planes[i+c]=premultipliedBitmap?premul(pixels[i+c],a):canonical(pixels[i+c],a);if(!premultipliedBitmap)pixels[i+c]=planes[i+c];}planes[i+3]=a;}
      }
    }
    if(displayWidth!==undefined&&displayWidth!==w||displayHeight!==undefined&&displayHeight!==h)fail('VideoFrame display resize is not supported');
    return publish(pixels,w,h,timestamp,duration,format,planes,this);
  },'VideoFrame',1,true,true);Frame.prototype=proto;
  for(const name of ['format','codedWidth','codedHeight','codedRect','visibleRect','displayWidth','displayHeight','timestamp','duration','colorSpace','rotation','flip'])define(proto,name,{configurable:true,enumerable:true,get:make(function(){const m=record(this),closed=host.imageSourceState(this)!==6;if(name==='timestamp'||name==='duration')return m[name];if(name==='rotation')return 0;if(name==='flip')return false;if(name==='colorSpace')return m.color(closed);if(name==='codedRect'||name==='visibleRect')return closed?null:m.rect();if(name==='format')return closed?null:m.format;if(name==='codedWidth'||name==='displayWidth')return closed?0:m.width;return closed?0:m.height;},'get '+name,0)});
  define(proto,'clone',{configurable:true,enumerable:true,writable:true,value:make(function clone(){return active(this).clone();},'clone',0)});
  define(proto,'close',{configurable:true,enumerable:true,writable:true,value:make(function close(){const m=record(this);m.planes=null;m.pixelRecord=null;host.setImageSourceState(this,'closed-video-frame');},'close',0)});
  define(proto,'allocationSize',{configurable:true,enumerable:true,writable:true,value:make(function allocationSize(options){const m=active(this);copyOptions(options,m);active(this);return m.width*m.height*4;},'allocationSize',0)});
  define(proto,'copyTo',{configurable:true,enumerable:true,writable:true,value:make(function copyTo(destination,options){try{return resolve(active(this).copy(destination,options));}catch(error){return reject(error);}},'copyTo',1)});
  host.captureFrame = (canvas, timestamp, enabled, size) => {
    if(enabled)return new Frame(canvas, {__proto__:null,timestamp});
    // A disabled video track delivers black without reading the source.
    const codedWidth=size[0],codedHeight=size[1],length=codedWidth*codedHeight*4;
    if(length>4194304)fail('VideoFrame exceeds the pixel budget');
    const rgba=new U8(length);
    for(let i=3;i<length;i+=4)rgba[i]=255;
    return new Frame(rgba,{__proto__:null,timestamp,codedWidth,codedHeight,format:'RGBA'});
  };
  define(proto,'constructor',{configurable:true,writable:true,value:Frame});define(proto,Symbol.toStringTag,{configurable:true,value:'VideoFrame'});define(Frame,'prototype',{writable:false});define(g,'VideoFrame',{configurable:true,writable:true,value:Frame});
})();
