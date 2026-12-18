(async () => {
  const crc32=bytes=>{let crc=0xffffffff;for(const byte of bytes){crc^=byte;for(let i=0;i<8;i++)crc=(crc>>>1)^((crc&1)?0xedb88320:0);}return (crc^0xffffffff)>>>0;};
  const u32=n=>[n>>>24,(n>>>16)&255,(n>>>8)&255,n&255];
  const chunk=(type,payload)=>{const body=[...Array.from(type,c=>c.charCodeAt(0)),...payload];return [...u32(payload.length),...body,...u32(crc32(body))];};
  const png=(depth,color,width,height,truncated)=>{
    const count=1<<depth,raw=[];
    for(const [x0,y0,dx,dy] of [[0,0,8,8],[4,0,8,8],[0,4,4,8],[2,0,4,4],[0,2,2,4],[1,0,2,2],[0,1,1,2]]){
      if(x0>=width||y0>=height)continue;
      for(let y=y0;y<height;y+=dy){
        const row=[],samples=[];
        for(let x=x0;x<width;x+=dx){
          const gray=depth===16?((x*257+y*1021)*17)&65535:(x*37+y*53)&255;
          const put=value=>{if(depth===16)row.push(value>>>8,value&255);else row.push(value);};
          if(depth<8)samples.push((x*3+y*5)%count);
          else if(color===3)row.push((x*3+y*5)&255);
          else {
            put(gray);
            if(color===2||color===6)row.push((x*71+y*13)&255,(x*17+y*97)&255);
            if(color===4||color===6)put(depth===16?((x+y)&1?65535:0):(x*83+y*29+17)&255);
          }
        }
        if(depth<8){
          const packed=new Array(Math.ceil(samples.length*depth/8)).fill(0);
          for(let i=0;i<samples.length;i++)packed[Math.floor(i*depth/8)]|=samples[i]<<(8-depth-(i*depth)%8);
          const unused=(8-(samples.length*depth)%8)%8;if(unused)packed[packed.length-1]|=(1<<unused)-1;
          row.push(...packed);
        }
        raw.push(0,...row);
      }
    }
    if(truncated)raw.splice(5);
    const palette=[];if(color===3)for(let i=0;i<count;i++){const c=i*255/(count-1);palette.push(c,255-c,(i*17)&255);}
    let trns=[];if(color===3)for(let i=0;i<count-1;i++)trns.push(Math.floor(i*255/(count-1)));if(color===0&&depth<=8)trns=[0,depth<8?count>>1:127];
    let a=1,b=0;for(const byte of raw){a=(a+byte)%65521;b=(b+a)%65521;}
    const length=raw.length,zlib=[0x78,0x01,1,length&255,length>>>8,(~length)&255,((~length)>>>8)&255,...raw,...u32((b<<16)|a)];
    const bytes=[137,80,78,71,13,10,26,10,...chunk('IHDR',[...u32(width),...u32(height),depth,color,0,0,1]),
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
  for(const [color,depth] of [[0,1],[0,2],[0,4],[0,8],[0,16],[2,8],[3,1],[3,2],[3,4],[3,8],[4,8],[4,16],[6,8]])for(const [width,height] of [[1,1],[1,2],[2,1],[3,5],[5,3],[7,7],[8,8],[9,9],[15,17],[17,15],[31,33],[33,31]]){
    const image=new Image();image.src=png(depth,color,width,height);await image.decode();
    const label=[color,depth,width,height].join('-');result.push([label,'image',sample(image)]);
    const bitmap=await createImageBitmap(image);result.push([label,'bitmap',sample(bitmap)]);bitmap.close();
  }
  const broken=new Image();broken.src=png(8,6,3,3,true);const error=await broken.decode().then(()=>'ready',e=>e.name);result.push(['truncated','decode',error]);
  return JSON.stringify(result);
})()
