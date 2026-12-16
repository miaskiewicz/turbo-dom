(async () => {
  const crc32=bytes=>{let crc=0xffffffff;for(const byte of bytes){crc^=byte;for(let i=0;i<8;i++)crc=(crc>>>1)^((crc&1)?0xedb88320:0);}return (crc^0xffffffff)>>>0;};
  const u32=n=>[n>>>24,(n>>>16)&255,(n>>>8)&255,n&255];
  const chunk=(type,payload)=>{const body=[...Array.from(type,c=>c.charCodeAt(0)),...payload];return [...u32(payload.length),...body,...u32(crc32(body))];};
  const png=(depth,color,alpha,key,short)=>{
    const count=1<<depth,width=depth===8?256:19,height=depth===8?1:3,raw=[];
    for(let y=0;y<height;y++){
      const row=new Array(Math.ceil(width*depth/8)).fill(0);
      for(let x=0;x<width;x++){const shift=8-depth-(x*depth)%8;row[Math.floor(x*depth/8)]|=((x+y*width)%count)<<shift;}
      const unused=(8-(width*depth)%8)%8;if(unused)row[row.length-1]|=(1<<unused)-1;
      raw.push(0,...row);
    }
    const palette=[];for(let i=0;i<count;i++){const c=i*255/(count-1);palette.push(c,255-c,(i*17)&255);}
    let trns=[];
    if(color===0&&key!==undefined)trns=[0,key];
    if(color===3&&alpha!==undefined){const length=short?Math.min(count-1,7):count;for(let i=0;i<length;i++)trns.push(alpha==='mixed'?Math.floor(i*255/(count-1)):alpha);}
    let a=1,b=0;for(const byte of raw){a=(a+byte)%65521;b=(b+a)%65521;}
    const length=raw.length,zlib=[0x78,0x01,1,length&255,length>>>8,(~length)&255,((~length)>>>8)&255,...raw,...u32((b<<16)|a)];
    const bytes=[137,80,78,71,13,10,26,10,...chunk('IHDR',[...u32(width),...u32(height),depth,color,0,0,0]),
      ...(color===3?chunk('PLTE',palette):[]),...(trns.length?chunk('tRNS',trns):[]),...chunk('IDAT',zlib),...chunk('IEND',[])];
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
  const check=async(value,label,depth,color,alpha,key,short)=>{
    const image=new Image();image.src=png(depth,color,alpha,key,short);await image.decode();
    result.push([value,'image-'+label,sample(image)]);
    const bitmap=await createImageBitmap(image);result.push([value,'bitmap-'+label,sample(bitmap)]);bitmap.close();
  };
  for(let alpha=0;alpha<256;alpha++)await check(alpha,'palette8',8,3,alpha);
  await check(8,'palette8-opaque',8,3);await check(8,'palette8-short-alpha',8,3,'mixed',undefined,true);
  for(const depth of [1,2,4]){
    await check(depth,'palette-opaque',depth,3);await check(depth,'palette-mixed-alpha',depth,3,'mixed');await check(depth,'palette-short-alpha',depth,3,'mixed',undefined,true);
    await check(depth,'gray',depth,0);
    for(let key=0;key<(1<<depth);key++)await check(key,'gray-trns'+depth,depth,0,undefined,key);
  }
  const large=new Image();large.src=png(8,3,6);await large.decode();result.push([4096,'large-readback',sample(large,64)]);
  return JSON.stringify(result);
})()
