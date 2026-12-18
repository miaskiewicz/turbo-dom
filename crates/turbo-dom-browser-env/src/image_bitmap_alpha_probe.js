// Actual small bitmap pattern readback over every byte alpha and channel.
(async()=>{
  const rows=[];
  for(const alpha of Array.from({length:256},(_,i)=>i)){
    const width=256,bytes=new Uint8ClampedArray(width*4);
    for(let i=0;i<width;i++){bytes[i*4]=i;bytes[i*4+1]=(i*17)%256;bytes[i*4+2]=255-i;bytes[i*4+3]=alpha;}
    const image=new ImageData(bytes,width,1),bitmap=await createImageBitmap(image),copy=await createImageBitmap(bitmap);bitmap.close();
    const output=document.createElement('canvas');output.width=width;output.height=1;
    const ctx=output.getContext('2d');ctx.imageSmoothingEnabled=false;ctx.fillStyle=ctx.createPattern(copy,'repeat');copy.close();ctx.fillRect(0,0,width,1);
    if(typeof __canvasRestoreHost==='object')rows.push([alpha,width,__canvasRestoreHost.snapshotJSON(ctx)]);
    else{const pixels=ctx.getImageData(0,0,width,1).data;let hash=2166136261;for(let i=0;i<pixels.length;i++)hash=Math.imul(hash^pixels[i],16777619)>>>0;rows.push([alpha,width,hash]);}
  }
  const input=new ImageData(new Uint8ClampedArray([137,31,213,127,11,220,47,63]),2,1);
  const resized=await createImageBitmap(input,{resizeWidth:4,resizeHeight:1,resizeQuality:'pixelated'});
  const output=document.createElement('canvas');output.width=4;output.height=1;
  const ctx=output.getContext('2d');ctx.imageSmoothingEnabled=false;ctx.fillStyle=ctx.createPattern(resized,'repeat');resized.close();ctx.fillRect(0,0,4,1);
  if(typeof __canvasRestoreHost==='object')rows.push(['resize',4,__canvasRestoreHost.snapshotJSON(ctx)]);
  else{const pixels=ctx.getImageData(0,0,4,1).data;let hash=2166136261;for(let i=0;i<pixels.length;i++)hash=Math.imul(hash^pixels[i],16777619)>>>0;rows.push(['resize',4,hash]);}
  const power=await createImageBitmap(new ImageData(new Uint8ClampedArray([128,0,0,2]),1,1));
  const large=document.createElement('canvas');large.width=large.height=64;const lc=large.getContext('2d');lc.fillStyle=lc.createPattern(power,'repeat');power.close();lc.fillRect(0,0,64,64);
  if(typeof __canvasRestoreHost==='object')rows.push(['largePower2',64,__canvasRestoreHost.snapshotJSON(lc),64]);
  else{const pixels=lc.getImageData(0,0,64,64).data;let hash=2166136261;for(let i=0;i<pixels.length;i++)hash=Math.imul(hash^pixels[i],16777619)>>>0;rows.push(['largePower2',64,hash,64]);}
  return JSON.stringify(rows);
})()
