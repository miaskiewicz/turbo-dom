(async () => {
  const crc32=bytes=>{let crc=0xffffffff;for(const byte of bytes){crc^=byte;for(let i=0;i<8;i++)crc=(crc>>>1)^((crc&1)?0xedb88320:0);}return (crc^0xffffffff)>>>0;};
  const u32=n=>[n>>>24,(n>>>16)&255,(n>>>8)&255,n&255];
  const chunk=(type,payload)=>{const body=[...Array.from(type,c=>c.charCodeAt(0)),...payload];return [...u32(payload.length),...body,...u32(crc32(body))];};
  const png=alpha=>{
    const raw=[0];for(let c=0;c<256;c++)raw.push(c,255-c,(c*17)&255,alpha);
    let a=1,b=0;for(const byte of raw){a=(a+byte)%65521;b=(b+a)%65521;}
    const length=raw.length,zlib=[0x78,0x01,1,length&255,length>>>8,(~length)&255,((~length)>>>8)&255,...raw,...u32((b<<16)|a)];
    const bytes=[137,80,78,71,13,10,26,10,...chunk('IHDR',[...u32(256),...u32(1),8,6,0,0,0]),...chunk('IDAT',zlib),...chunk('IEND',[])];
    return 'data:image/png,'+bytes.map(byte=>'%'+byte.toString(16).padStart(2,'0')).join('');
  };
  const sample=(source,side)=>{
    const canvas=document.createElement('canvas');canvas.width=side||256;canvas.height=side||1;
    const ctx=canvas.getContext('2d');ctx.fillStyle=ctx.createPattern(source,'repeat');ctx.fillRect(0,0,canvas.width,canvas.height);
    if(typeof __canvasPngTest!=='undefined')return {snapshot:__canvasPngTest.snapshotJSON(ctx)};
    let hash=2166136261;for(const byte of ctx.getImageData(0,0,canvas.width,canvas.height).data)hash=Math.imul(hash^byte,16777619)>>>0;
    return hash;
  };
  const result=[];
  for(let alpha=0;alpha<256;alpha++){
    const image=new Image();image.src=png(alpha);await image.decode();
    result.push([alpha,'image',sample(image)]);
    const bitmap=await createImageBitmap(image);result.push([alpha,'bitmap',sample(bitmap)]);bitmap.close();
  }
  const large=new Image();large.src=png(6);await large.decode();result.push([4096,'large-readback',sample(large,64)]);
  return JSON.stringify(result);
})()
