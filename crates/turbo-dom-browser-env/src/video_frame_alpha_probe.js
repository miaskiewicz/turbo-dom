// Frame plane bytes and rendered pixels can have different premultiplication state.
(async()=>{
  const hash=bytes=>{let value=2166136261;for(let i=0;i<bytes.length;i++)value=Math.imul(value^bytes[i],16777619)>>>0;return value;},rows=[];
  for(const kind of ['raw','canvas','bitmap','offscreen','transferred'])for(let alpha=0;alpha<256;alpha++){
    const bytes=new Uint8ClampedArray(1024);for(let x=0;x<256;x++){bytes[x*4]=x;bytes[x*4+1]=(x*17)%256;bytes[x*4+2]=255-x;bytes[x*4+3]=alpha;}
    let source,frame;
    if(kind==='raw')frame=new VideoFrame(bytes,{format:'RGBA',codedWidth:256,codedHeight:1,timestamp:0});
    else{if(kind==='canvas'){source=document.createElement('canvas');source.width=256;source.height=1;source.getContext('2d').putImageData(new ImageData(bytes,256,1),0,0);}else if(kind==='bitmap')source=await createImageBitmap(new ImageData(bytes,256,1));else{source=new OffscreenCanvas(256,1);source.getContext('2d').putImageData(new ImageData(bytes,256,1),0,0);if(kind==='transferred')source=source.transferToImageBitmap();}frame=new VideoFrame(source,{timestamp:0});}
    const rewrapped=new VideoFrame(frame);frame.close();const cloned=rewrapped.clone();rewrapped.close();const format=cloned.format,plain=new Uint8Array(1024),converted=new Uint8Array(1024);await cloned.copyTo(plain);await cloned.copyTo(converted,{format:format==='RGBA'?'BGRA':'RGBA'});
    const canvas=document.createElement('canvas');canvas.width=256;canvas.height=1;const ctx=canvas.getContext('2d');ctx.imageSmoothingEnabled=false;ctx.fillStyle=ctx.createPattern(cloned,'repeat');cloned.close();ctx.fillRect(0,0,256,1);
    rows.push([kind,alpha,format,hash(plain),hash(converted),typeof __canvasRestoreHost==='object'?__canvasRestoreHost.snapshotJSON(ctx):hash(ctx.getImageData(0,0,256,1).data)]);
    if(source?.close)source.close();
  }
  for(const kind of ['raw','canvas','bitmap','offscreen','transferred'])for(const [width,height] of [[1,1],[16,16],[63,65]]){
    const bytes=new Uint8ClampedArray(width*height*4);for(let i=0;i<bytes.length;i+=4)bytes.set([24,24,24,6],i);let source,frame;
    if(kind==='raw')frame=new VideoFrame(bytes,{format:'RGBA',codedWidth:width,codedHeight:height,timestamp:0});
    else{if(kind==='canvas'){source=document.createElement('canvas');source.width=width;source.height=height;source.getContext('2d').putImageData(new ImageData(bytes,width,height),0,0);}else if(kind==='bitmap')source=await createImageBitmap(new ImageData(bytes,width,height));else{source=new OffscreenCanvas(width,height);source.getContext('2d').putImageData(new ImageData(bytes,width,height),0,0);if(kind==='transferred')source=source.transferToImageBitmap();}frame=new VideoFrame(source,{timestamp:0});}
    const plain=new Uint8Array(frame.allocationSize()),converted=new Uint8Array(frame.allocationSize());await frame.copyTo(plain);await frame.copyTo(converted,{format:frame.format==='RGBA'?'BGRA':'RGBA'});
    const canvas=document.createElement('canvas');canvas.width=width;canvas.height=height;const ctx=canvas.getContext('2d');ctx.fillStyle=ctx.createPattern(frame,'repeat');const format=frame.format;frame.close();ctx.fillRect(0,0,width,height);
    rows.push([kind+'Boundary',6,format,hash(plain),hash(converted),typeof __canvasRestoreHost==='object'?__canvasRestoreHost.snapshotJSON(ctx):hash(ctx.getImageData(0,0,width,height).data),width,height]);if(source?.close)source.close();
  }
  return JSON.stringify(rows);
})()
