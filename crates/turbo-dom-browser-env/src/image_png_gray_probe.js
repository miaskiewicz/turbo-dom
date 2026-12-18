(async () => {
  const crc32=bytes=>{let crc=0xffffffff;for(const byte of bytes){crc^=byte;for(let i=0;i<8;i++)crc=(crc>>>1)^((crc&1)?0xedb88320:0);}return (crc^0xffffffff)>>>0;};
  const u32=n=>[n>>>24,(n>>>16)&255,(n>>>8)&255,n&255];
  const chunk=(type,payload)=>{const body=[...Array.from(type,c=>c.charCodeAt(0)),...payload];return [...u32(payload.length),...body,...u32(crc32(body))];};
  const png=(alpha,color,key,srgb)=>{
    const raw=[0];for(let c=0;c<256;c++){raw.push(c);if(color===4)raw.push(alpha);}
    let a=1,b=0;for(const byte of raw){a=(a+byte)%65521;b=(b+a)%65521;}
    const length=raw.length,zlib=[0x78,0x01,1,length&255,length>>>8,(~length)&255,((~length)>>>8)&255,...raw,...u32((b<<16)|a)];
    const bytes=[137,80,78,71,13,10,26,10,...chunk('IHDR',[...u32(256),...u32(1),8,color,0,0,0]),
      ...(srgb?chunk('sRGB',[0]):[]),...(key===undefined?[]:chunk('tRNS',[0,key])),...chunk('IDAT',zlib),...chunk('IEND',[])];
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
  const check=async(alpha,label,color,key,srgb)=>{
    const image=new Image();image.src=png(alpha,color,key,srgb);await image.decode();
    result.push([alpha,'image-'+label,sample(image)]);
    const bitmap=await createImageBitmap(image);result.push([alpha,'bitmap-'+label,sample(bitmap)]);bitmap.close();
  };
  await check(255,'gray',0);
  for(let alpha=0;alpha<256;alpha++)await check(alpha,'grayalpha',4);
  for(const key of [0,1,127,254,255])await check(key,'gray-trns',0,key);
  await check(255,'gray-srgb',0,undefined,true);await check(127,'grayalpha-srgb',4,undefined,true);
  const large=new Image();large.src=png(6,4);await large.decode();result.push([4096,'large-readback',sample(large,64)]);
  return JSON.stringify(result);
})()
