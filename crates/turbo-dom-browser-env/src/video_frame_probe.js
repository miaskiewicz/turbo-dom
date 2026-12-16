// RGBA VideoFrame metadata, private copies, pattern snapshot and close behavior.
(async()=>{
  const rect=r=>r===null?null:[r.x,r.y,r.width,r.height];
  const meta=f=>[f.format,f.codedWidth,f.codedHeight,rect(f.codedRect),rect(f.visibleRect),f.displayWidth,f.displayHeight,f.timestamp,f.duration,f.colorSpace.toJSON()];
  const bytes=new Uint8Array([255,0,0,255,0,255,0,255]),frame=new VideoFrame(bytes,{format:'RGBA',codedWidth:2,codedHeight:1,timestamp:123,duration:7}),out=[];
  out.push(['open',meta(frame)]);bytes[0]=4;
  const copy=frame.clone();frame.close();frame.close();out.push(['closed',meta(frame)]);
  const dest=new Uint8Array(copy.allocationSize());const layout=await copy.copyTo(dest);out.push(['copy',Array.from(dest),layout]);
  const canvas=document.createElement('canvas');canvas.width=4;canvas.height=1;const ctx=canvas.getContext('2d');ctx.fillStyle=ctx.createPattern(copy,'repeat');copy.close();ctx.fillRect(0,0,4,1);
  out.push(['pattern',typeof __canvasRestoreHost==='object'?__canvasRestoreHost.snapshotJSON(ctx):Array.from(ctx.getImageData(0,0,4,1).data)]);
  const source=document.createElement('canvas');source.width=source.height=1;source.getContext('2d').fillRect(0,0,1,1);const imageFrame=new VideoFrame(source,{timestamp:2});out.push(['canvas',meta(imageFrame)]);imageFrame.close();
  const rawBitmap=await createImageBitmap(new ImageData(new Uint8ClampedArray([255,0,0,255]),1,1)),canvasBitmap=await createImageBitmap(source),offscreen=new OffscreenCanvas(1,1);offscreen.getContext('2d').fillRect(0,0,1,1);const offscreenBitmap=offscreen.transferToImageBitmap();
  for(const [name,image] of [['rgbaBitmap',rawBitmap],['canvasBitmap',canvasBitmap],['offscreenBitmap',offscreenBitmap]]){const f=new VideoFrame(image,{timestamp:5});const data=new Uint8Array(f.allocationSize());await f.copyTo(data);out.push([name,meta(f),Array.from(data)]);f.close();}rawBitmap.close();canvasBitmap.close();offscreenBitmap.close();
  const bgra=new VideoFrame(new Uint8Array([0,0,255,255]),{format:'BGRA',codedWidth:1,codedHeight:1,timestamp:9}),bgraBytes=new Uint8Array(4),rgbaBytes=new Uint8Array(4);await bgra.copyTo(bgraBytes);await bgra.copyTo(rgbaBytes,{format:'RGBA'});out.push(['bgra',meta(bgra),Array.from(bgraBytes),Array.from(rgbaBytes)]);bgra.close();
  const alpha=new VideoFrame(new Uint8Array([137,31,213,127,11,220,47,63]),{format:'RGBA',codedWidth:2,codedHeight:1,timestamp:0}),alphaCopy=new Uint8Array(8);await alpha.copyTo(alphaCopy);out.push(['alphaCopy',Array.from(alphaCopy)]);
  const alphaCanvas=document.createElement('canvas');alphaCanvas.width=2;alphaCanvas.height=1;const ac=alphaCanvas.getContext('2d');ac.fillStyle=ac.createPattern(alpha,'repeat');alpha.close();ac.fillRect(0,0,2,1);out.push(['alphaPattern',typeof __canvasRestoreHost==='object'?__canvasRestoreHost.snapshotJSON(ac):Array.from(ac.getImageData(0,0,2,1).data)]);
  for(const [name,fn] of [['cloneClosed',()=>frame.clone()],['allocateClosed',()=>frame.allocationSize()],['copyClosed',()=>frame.copyTo(new Uint8Array(8))],['closedSource',()=>new VideoFrame(frame)],['missingTime',()=>new VideoFrame(new Uint8Array(4),{format:'RGBA',codedWidth:1,codedHeight:1})],['short',()=>new VideoFrame(new Uint8Array(3),{format:'RGBA',codedWidth:1,codedHeight:1,timestamp:0})],['object',()=>new VideoFrame({},{timestamp:0})],['imageData',()=>new VideoFrame(new ImageData(1,1),{timestamp:0})]]){
    try{await fn();out.push([name,'ok'])}catch(e){out.push([name,e.name])}
  }
  const detach=new Uint8Array([255,0,0,255]);try{new VideoFrame(detach,{format:'RGBA',codedWidth:1,codedHeight:1,timestamp:{valueOf(){detach.buffer.transfer();return 0}}});out.push(['detachedDuringInit','ok'])}catch(e){out.push(['detachedDuringInit',e.name,detach.byteLength])}
  const changing=new Uint8Array([0,0,0,255]),changed=new VideoFrame(changing,{format:'RGBA',codedWidth:1,codedHeight:1,timestamp:0,displayHeight:1,displayWidth:{valueOf(){changing[0]=255;return 1}}}),changedBytes=new Uint8Array(4);await changed.copyTo(changedBytes);out.push(['displayCoercionCopy',Array.from(changedBytes)]);changed.close();
  const closing=new VideoFrame(new Uint8Array(4),{format:'RGBA',codedWidth:1,codedHeight:1,timestamp:0});try{new VideoFrame(closing,{timestamp:{valueOf(){closing.close();return 1}}});out.push(['closedDuringInit','ok'])}catch(e){out.push(['closedDuringInit',e.name])}
  const iframe=document.createElement('iframe');document.body.append(iframe);const foreign=new iframe.contentWindow.VideoFrame(new Uint8Array([0,0,0,255]),{format:'RGBA',codedWidth:1,codedHeight:1,timestamp:0});
  const cloned=VideoFrame.prototype.clone.call(foreign);out.push(['foreignClone',cloned instanceof VideoFrame,cloned instanceof iframe.contentWindow.VideoFrame]);foreign.close();cloned.close();
  class Child extends VideoFrame{}const child=new Child(new Uint8Array(4),{format:'RGBA',codedWidth:1,codedHeight:1,timestamp:0}),childClone=child.clone();out.push(['subclass',child instanceof Child,childClone instanceof Child,childClone instanceof VideoFrame]);child.close();childClone.close();
  const limits=[];for(const width of [16384,16385,32767,32768,65535]){try{const f=new VideoFrame(new Uint8Array(width*4),{format:'RGBA',codedWidth:width,codedHeight:1,timestamp:0});limits.push([width,'ok',f.codedWidth]);f.close();}catch(e){limits.push([width,e.name])}}out.push(['codedLimits',limits]);
  const bufferReads=[],bufferInit=new Proxy({format:'RGBA',codedWidth:1,codedHeight:1,timestamp:0},{get(target,key){bufferReads.push(key);return target[key]}}),bufferOrder=new VideoFrame(new Uint8Array(4),bufferInit);bufferOrder.close();out.push(['bufferInitOrder',bufferReads]);
  const imageReads=[],imageInit=new Proxy({timestamp:0},{get(target,key){imageReads.push(key);return target[key]}}),imageOrder=new VideoFrame(source,imageInit);imageOrder.close();out.push(['imageInitOrder',imageReads]);
  return JSON.stringify(out);
})()
