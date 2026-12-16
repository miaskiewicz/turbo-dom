// Actual bitmap pattern readback. Odd alphas avoid the known raster half-tie limit.
(async()=>{
  const rows=[];
  for(const alpha of [0,...Array.from({length:128},(_,i)=>i*2+1),254]){
    const width=alpha===254?1:256,bytes=new Uint8ClampedArray(width*4);
    for(let i=0;i<width;i++){bytes[i*4]=alpha===254?137:i;bytes[i*4+1]=alpha===254?31:(i*17)%256;bytes[i*4+2]=alpha===254?213:255-i;bytes[i*4+3]=alpha;}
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
  return JSON.stringify(rows);
})()
