// Real OffscreenCanvas 2D pixels, transfer, clear and dimension reset.
(()=>{
  const source=new OffscreenCanvas(2,1),ctx=source.getContext('2d'),out=[];
  const pixels=image=>{
    const width=image.width,height=image.height;
    if(typeof __canvasRestoreHost==='object')return Array.from(__canvasRestoreHost.snapshotImageSource(image).rgba);
    const target=document.createElement('canvas');target.width=width;target.height=height;const t=target.getContext('2d');t.drawImage(image,0,0);return Array.from(t.getImageData(0,0,width,height).data);
  };
  out.push(['shape',source instanceof OffscreenCanvas,source instanceof EventTarget,ctx instanceof OffscreenCanvasRenderingContext2D,ctx.canvas===source,source.width,source.height,source.getContext('2d')===ctx]);
  ctx.fillStyle='#ff0000';ctx.fillRect(0,0,1,1);out.push(['paint',pixels(source)]);
  const retained=document.createElement('canvas');retained.width=4;retained.height=1;const rc=retained.getContext('2d');rc.fillStyle=rc.createPattern(source,'repeat');
  const bitmap=source.transferToImageBitmap();out.push(['transfer',bitmap instanceof ImageBitmap,bitmap.width,bitmap.height,pixels(bitmap),pixels(source),ctx.fillStyle]);
  ctx.fillRect(1,0,1,1);out.push(['newPaint',pixels(source),pixels(bitmap)]);bitmap.close();
  rc.fillRect(0,0,4,1);out.push(['retainedPattern',typeof __canvasRestoreHost==='object'?__canvasRestoreHost.snapshotJSON(rc):Array.from(rc.getImageData(0,0,4,1).data)]);
  source.width=2;out.push(['resize',source.getContext('2d')===ctx,ctx.fillStyle,pixels(source)]);
  source.height=0;
  for(const [name,fn] of [['zeroPattern',()=>document.createElement('canvas').getContext('2d').createPattern(source,'repeat')],['zeroTransfer',()=>source.transferToImageBitmap()],['noContext',()=>new OffscreenCanvas(1,1).transferToImageBitmap()],['missing',()=>new OffscreenCanvas()],['negative',()=>new OffscreenCanvas(-1,1)],['kind',()=>source.getContext('bad')]]){try{fn();out.push([name,'ok'])}catch(e){out.push([name,e.name])}}
  const frame=document.createElement('iframe');document.body.append(frame);const foreign=new frame.contentWindow.OffscreenCanvas(1,1);const fc=OffscreenCanvas.prototype.getContext.call(foreign,'2d');
  out.push(['foreign',fc.canvas===foreign,fc instanceof frame.contentWindow.OffscreenCanvasRenderingContext2D,Object.getOwnPropertyDescriptor(OffscreenCanvas.prototype,'width').get.call(foreign)]);
  return JSON.stringify(out);
})()
