// Real canvas sources: private proof replay must match Chrome pixels.
(() => {
  const results=[];
  for(const mode of ['opaque','clip','negative','replace','resize','snapshot']) {
    const source=document.createElement('canvas');source.width=source.height=2;
    const s=source.getContext('2d');s.fillStyle='#ff0000';s.fillRect(0,0,2,2);
    if(mode==='clip'){s.fillStyle='#00ff00';s.fillRect(-1,-1,2,2);s.fillStyle='#0000ff';s.fillRect(1,1,9,9);}
    if(mode==='negative'){s.fillStyle='#00ff00';s.fillRect(2,2,-1,-2);}
    if(mode==='replace'){s.fillStyle='#0000ff';s.fillRect(0,0,2,2);}
    if(mode==='resize'){source.width=2;s.fillStyle='#00ff00';s.fillRect(0,0,1,2);}
    const dest=document.createElement('canvas');dest.width=4;dest.height=2;
    const ctx=dest.getContext('2d');ctx.imageSmoothingEnabled=false;
    const pattern=ctx.createPattern(source,'repeat');
    if(mode==='snapshot'){source.width=3;s.fillStyle='#0000ff';s.fillRect(0,0,3,2);}
    ctx.fillStyle=pattern;ctx.fillRect(0,0,4,2);
    results.push(typeof __canvasRestoreHost==='object'?__canvasRestoreHost.snapshotJSON(ctx):Array.from(ctx.getImageData(0,0,4,2).data));
  }
  return JSON.stringify(results);
})()
