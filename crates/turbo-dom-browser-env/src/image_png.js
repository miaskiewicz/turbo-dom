(function () {
  'use strict';
  const g=globalThis,ns=__tsNs,native=g.__imagePngNative;
  delete g.__imagePngNative;
  const EventValue=g.Event,Exception=ns.DOMException,apply=Reflect.apply;
  const query=g.Document.prototype.querySelectorAll;
  const item=g.NodeList.prototype.item,length=Object.getOwnPropertyDescriptor(g.NodeList.prototype,'length').get;
  // Captured test still reads the mutable RegExp.prototype.exec.
  const exec=RegExp.prototype.exec,own=Object.hasOwn,define=Object.defineProperty;
  const save=(record,job)=>define(record,'imagePngRequest',{__proto__:null,value:job,writable:true,configurable:true});
  let api;
  const request=image=>{const r=api.record(image);return own(r,'imagePngRequest')?r.imagePngRequest:null;};
  const failure=name=>new Exception(name==='NotSupportedError'?'PNG source profile or host task scheduler is unsupported.':'The source image cannot be decoded.',name);
  const settle=(image,job,type)=>{
    if(request(image)!==job)return;
    const info=api.info(image);
    if(native('owner',image)!==job.ownerKey||info.url!==job.url||info.responsive!==job.responsive){ensure(image);return;}
    job.waiting=false;
    native('dispatch',image,new EventValue(type));
    api.flush(image);
  };
  const ensure=(image,force)=>{
    const info=api.info(image),record=api.record(image),old=request(image),active=native('active',image);
    if(!force&&old&&old.url===info.url&&(!old.builtin||(old.ownerKey===native('owner',image)&&old.active===active))&&old.responsive===info.responsive)return true;
    const png=!info.responsive&&apply(exec,/^data:image\/png(?:;|,)/i,[info.url])!==null,supported=png&&active;
    if(!old&&!png)return false;
    // Invalidate before changing the token so old decode waiters reject.
    if(old){old.waiting=false;old.error=null;}
    api.clearRequest(image);
    api.invalidate(image);
    const prior=own(record,'imageState')?record.imageState:null;
    const job={__proto__:null,url:info.url,ownerKey:native('owner',image),responsive:info.responsive,waiting:supported,error:null,builtin:png,active};
    save(record,job);
    if(png&&!active){api.publish(image,{complete:true,naturalWidth:0,naturalHeight:0,currentSrc:''},true);return true;}
    if(!supported){
      const moved=old&&old.builtin&&old.ownerKey!==native('owner',image);
      api.publish(image,{complete:!info.url&&!info.responsive,naturalWidth:moved?0:prior?prior.naturalWidth:0,
        naturalHeight:moved?0:prior?prior.naturalHeight:0,currentSrc:moved?'':prior?prior.currentSrc:''},true);
      return true;
    }
    api.publish(image,{complete:false,naturalWidth:old&&old.builtin&&old.ownerKey!==native('owner',image)?0:prior?prior.naturalWidth:0,
      naturalHeight:old&&old.builtin&&old.ownerKey!==native('owner',image)?0:prior?prior.naturalHeight:0,
      currentSrc:old&&old.builtin&&old.ownerKey!==native('owner',image)?'':prior?prior.currentSrc:''},true);
    native('microtask',image,()=>{
      if(request(image)!==job)return;
      const now=api.info(image);
      if(native('owner',image)!==job.ownerKey||now.url!==job.url||now.responsive!==job.responsive){ensure(image);return;}
      const decoded=native('decode',job.url),ready=decoded.status==='ready';
      job.error=ready?null:decoded.status==='unsupported'?'NotSupportedError':'EncodingError';
      api.publish(image,{complete:true,naturalWidth:ready?decoded.width:0,naturalHeight:ready?decoded.height:0,currentSrc:job.url},true);
      if(ready){
        const canvas=api.canvas(now.owner);
        if(!canvas||!canvas.setImageSourcePixels(image,decoded.width,decoded.height,decoded.rgba)){
          job.error='NotSupportedError';api.publish(image,{complete:true,naturalWidth:0,naturalHeight:0,currentSrc:job.url},true);
        }
      }
      const type=job.error?'error':'load';
      if(!native('schedule',image,()=>settle(image,job,type))){
        job.waiting=false;job.error='NotSupportedError';job.driverMissing=true;
        api.publish(image,{complete:true,naturalWidth:0,naturalHeight:0,currentSrc:job.url});
      }
    });
    return true;
  };
  ns.imageStateService.installProvider({__proto__:null,
    bind(value){api=value;},ensure,
    changed(image){
      const old=request(image),info=api.info(image);
      if(old&&old.builtin&&old.active&&!old.waiting&&!old.error&&old.url===info.url&&(!old.builtin||old.ownerKey===native('owner',image))&&old.responsive===info.responsive){
        old.waiting=true;
        if(!native('schedule',image,()=>settle(image,old,'load'))){old.waiting=false;old.error='NotSupportedError';api.flush(image);}
        return true;
      }
      return ensure(image,!!old&&!!old.error);
    },
    wait(image){const r=request(image);return !!r&&r.waiting;},
    error(image){const r=request(image);return r&&r.error?failure(r.error):null;},
    cancel(image){
      const info=api.info(image),old=request(image);
      if(old)old.waiting=false;
      save(api.record(image),{__proto__:null,url:info.url,ownerKey:native('owner',image),responsive:info.responsive,waiting:false,error:null,builtin:false});
    },
  });
  Object.defineProperty(ns,'imagePngActivate',{value:document=>{
    const initial=apply(query,document,['img']),count=apply(length,initial,[]);
    for(let i=0;i<count;i++){
      const image=apply(item,initial,[i]),old=request(image);
      ensure(image,!!old&&!!old.driverMissing);
    }
  },configurable:true});
})();
