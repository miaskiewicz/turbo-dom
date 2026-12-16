// Pinned nearest bitmap resize pixels from opaque RGBA8 sources.
(async()=>{
  const source=new ImageData(new Uint8ClampedArray([255,0,0,255,0,255,0,255,0,0,255,255,255,255,0,255,255,0,255,255,0,255,255,255]),3,2),rows=[];
  for(const [name,opts,crop] of [['up',{resizeWidth:6,resizeHeight:4}],['width',{resizeWidth:6}],['height',{resizeHeight:4}],['arbitrary',{resizeWidth:4,resizeHeight:3}],['down',{resizeWidth:1,resizeHeight:1}],['roundWidth',{resizeWidth:2}],['roundHeight',{resizeHeight:3}],['flipDown',{resizeWidth:1,resizeHeight:1,imageOrientation:'flipY'}],['cropUp',{resizeWidth:6,resizeHeight:4},[-1,-1,3,2]]]){
    const bitmap=await createImageBitmap(source,...(crop||[]),{...opts,resizeQuality:'pixelated'}),w=bitmap.width,h=bitmap.height;
    let pixels;if(typeof __canvasRestoreHost==='object')pixels=Array.from(__canvasRestoreHost.snapshotImageSource(bitmap).rgba);
    else{const c=document.createElement('canvas');c.width=w;c.height=h;const x=c.getContext('2d');x.drawImage(bitmap,0,0);pixels=Array.from(x.getImageData(0,0,w,h).data);}
    rows.push([name,w,h,pixels]);bitmap.close();
  }
  const sweep=[];
  for(const axis of ['x','y'])for(let sw=1;sw<=64;sw++){
    const bytes=new Uint8ClampedArray(sw*4);for(let x=0;x<sw;x++){bytes[x*4]=x*3+5;bytes[x*4+1]=x*2+7;bytes[x*4+2]=x+11;bytes[x*4+3]=255;}
    const input=new ImageData(bytes,axis==='x'?sw:1,axis==='x'?1:sw);let hash=2166136261;
    for(let width=1;width<=64;width++){
      const bitmap=await createImageBitmap(input,{resizeWidth:axis==='x'?width:1,resizeHeight:axis==='x'?1:width,resizeQuality:'pixelated'});
      let pixels;if(typeof __canvasRestoreHost==='object')pixels=__canvasRestoreHost.snapshotImageSource(bitmap).rgba;
      else{const c=document.createElement('canvas');c.width=axis==='x'?width:1;c.height=axis==='x'?1:width;const ctx=c.getContext('2d');ctx.drawImage(bitmap,0,0);pixels=ctx.getImageData(0,0,c.width,c.height).data;}
      for(let i=0;i<pixels.length;i++)hash=Math.imul(hash^pixels[i],16777619)>>>0;
      bitmap.close();
    }
    sweep.push([axis,sw,hash]);
  }
  return JSON.stringify({examples:rows,sweep});
})()
