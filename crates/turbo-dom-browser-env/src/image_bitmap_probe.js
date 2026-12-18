// Bounded ImageBitmap pixels and lifecycle, shared with pinned Chrome 158.
(async () => {
  const source=new ImageData(new Uint8ClampedArray([255,0,0,255,0,255,0,255,0,0,255,255,0,0,0,0]),2,2);
  const out=[];
  for(const [name,args] of [['plain',[]],['crop',[1,0,1,2]],['negative',[2,2,-1,-2]],['outside',[-1,-1,2,2]],['flip',[{imageOrientation:'flipY'}]]]){
    const bitmap=await createImageBitmap(source,...args),width=bitmap.width,height=bitmap.height;
    let pixels;
    if(typeof __canvasRestoreHost==='object')pixels=Array.from(__canvasRestoreHost.snapshotImageSource(bitmap).rgba);
    else{const c=document.createElement('canvas');c.width=width;c.height=height;const x=c.getContext('2d');x.drawImage(bitmap,0,0);pixels=Array.from(x.getImageData(0,0,width,height).data);}
    const branded=bitmap instanceof ImageBitmap;bitmap.close();bitmap.close();
    out.push([name,width,height,pixels,branded,bitmap.width,bitmap.height]);
  }
  for(const [name,args] of [['zero',[source,0,0,0,2]],['missing',[]],['object',[{}]],['symbol',[source,{imageOrientation:Symbol()}]],['enum',[source,{resizeQuality:'bad'}]]]){
    try{await createImageBitmap(...args);out.push([name,'ok'])}catch(e){out.push([name,e.name,e instanceof RangeError])}
  }
  const spoof=Object.create(ImageBitmap.prototype);let getterError,closeError;
  try{Object.getOwnPropertyDescriptor(ImageBitmap.prototype,'width').get.call(spoof)}catch(e){getterError=e.name}
  try{ImageBitmap.prototype.close.call(spoof)}catch(e){closeError=e.name}
  out.push(['spoof',getterError,closeError]);
  return JSON.stringify(out);
})()
