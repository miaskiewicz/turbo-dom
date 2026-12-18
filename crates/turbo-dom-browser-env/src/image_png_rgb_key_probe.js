(async () => {
  const crc32=bytes=>{let crc=0xffffffff;for(const byte of bytes){crc^=byte;for(let i=0;i<8;i++)crc=(crc>>>1)^((crc&1)?0xedb88320:0);}return (crc^0xffffffff)>>>0;};
  const u32=n=>[n>>>24,(n>>>16)&255,(n>>>8)&255,n&255];
  const chunk=(type,payload)=>{const body=[...Array.from(type,c=>c.charCodeAt(0)),...payload];return [...u32(payload.length),...body,...u32(crc32(body))];};
  const png=(key,interlace)=>{
    const width=interlace?19:256,height=interlace?7:1,raw=[];
    for(const [x0,y0,dx,dy] of interlace?[[0,0,8,8],[4,0,8,8],[0,4,4,8],[2,0,4,4],[0,2,2,4],[1,0,2,2],[0,1,1,2]]:[[0,0,1,1]]){
      if(x0>=width||y0>=height)continue;
      for(let y=y0;y<height;y+=dy){raw.push(0);for(let x=x0;x<width;x+=dx){const c=interlace?(x*13+y*37)&255:x;raw.push(c,255-c,(c*17)&255);}}
    }
    let a=1,b=0;for(const byte of raw){a=(a+byte)%65521;b=(b+a)%65521;}
    const length=raw.length,zlib=[0x78,0x01,1,length&255,length>>>8,(~length)&255,((~length)>>>8)&255,...raw,...u32((b<<16)|a)];
    const bytes=[137,80,78,71,13,10,26,10,...chunk('IHDR',[...u32(width),...u32(height),8,2,0,0,+interlace]),...chunk('tRNS',key.flatMap(c=>[0,c])),...chunk('IDAT',zlib),...chunk('IEND',[])];
    return 'data:image/png,'+bytes.map(byte=>'%'+byte.toString(16).padStart(2,'0')).join('');
  };
  const sample=(source,side)=>{
    const canvas=document.createElement('canvas');canvas.width=side||('naturalWidth'in source?source.naturalWidth:source.width);canvas.height=side||('naturalHeight'in source?source.naturalHeight:source.height);
    const ctx=canvas.getContext('2d');ctx.fillStyle=ctx.createPattern(source,'repeat');ctx.fillRect(0,0,canvas.width,canvas.height);
    if(typeof __canvasPngTest!=='undefined')return {snapshot:__canvasPngTest.snapshotJSON(ctx),width:canvas.width,height:canvas.height};
    let hash=2166136261;for(const byte of ctx.getImageData(0,0,canvas.width,canvas.height).data)hash=Math.imul(hash^byte,16777619)>>>0;
    return hash;
  };
  const result=[];
  const check=async(label,key,interlace)=>{const image=new Image();image.src=png(key,interlace);await image.decode();result.push([label,'image',sample(image)]);const bitmap=await createImageBitmap(image);result.push([label,'bitmap',sample(bitmap)]);bitmap.close();};
  for(const interlace of [false,true]){
    for(let c=0;c<256;c++)await check((interlace?'adam7-':'plain-')+c,[c,255-c,(c*17)&255],interlace);
    for(const [i,key] of [[124,132,43],[123,133,43],[123,132,44]].entries())await check((interlace?'adam7-':'plain-')+'miss'+i,key,interlace);
  }
  return JSON.stringify(result);
})()
