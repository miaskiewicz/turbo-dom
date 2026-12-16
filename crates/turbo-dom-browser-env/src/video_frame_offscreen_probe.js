// Native OffscreenCanvas frame format and immutable source snapshots.
(async()=>{
  const rows=[];
  for(const size of [1,2,16,63,64,65]){
    const source=new OffscreenCanvas(size,size);
    const inspect=async name=>{const frame=new VideoFrame(source,{timestamp:7}),dest=new Uint8Array(frame.allocationSize());await frame.copyTo(dest);let hash=2166136261;for(let i=0;i<dest.length;i++)hash=Math.imul(hash^dest[i],16777619)>>>0;rows.push([size,name,frame.format,frame.codedWidth,frame.codedHeight,hash]);frame.close();};
    try{await inspect('noContext')}catch(e){rows.push([size,'noContext',e.name])}
    const ctx=source.getContext('2d');ctx.fillStyle='#ff0000';ctx.fillRect(0,0,size,size);await inspect('red');
    const image=await createImageBitmap(source),fromBitmap=new VideoFrame(image,{timestamp:9}),bitmapBytes=new Uint8Array(fromBitmap.allocationSize());await fromBitmap.copyTo(bitmapBytes);let bitmapHash=2166136261;for(let i=0;i<bitmapBytes.length;i++)bitmapHash=Math.imul(bitmapHash^bitmapBytes[i],16777619)>>>0;rows.push([size,'bitmapRed',fromBitmap.format,fromBitmap.codedWidth,fromBitmap.codedHeight,bitmapHash]);fromBitmap.close();image.close();
    const saved=new VideoFrame(source,{timestamp:8});source.width=size;await inspect('sameWidthReset');
    ctx.fillStyle='#00ff00';ctx.fillRect(0,0,size,size);const bitmap=source.transferToImageBitmap();bitmap.close();await inspect('transferClear');
    ctx.fillStyle='#0000ff';ctx.fillRect(0,0,size,size);await inspect('blueAfterTransfer');
    const old=new Uint8Array(saved.allocationSize());await saved.copyTo(old);rows.push([size,'saved',Array.from(old.slice(0,4))]);saved.close();
  }
  const zero=new OffscreenCanvas(0,1);try{new VideoFrame(zero,{timestamp:0});rows.push(['zero','ok'])}catch(e){rows.push(['zero',e.name])}
  return JSON.stringify(rows);
})()
