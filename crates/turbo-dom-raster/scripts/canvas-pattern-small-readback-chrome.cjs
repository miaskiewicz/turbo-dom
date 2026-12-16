// Run: node SCRIPT CHROME PLAYWRIGHT_CORE > fixture.json
const crypto=require('crypto'),fs=require('fs');const {chromium}=require(process.argv[3]);
(async()=>{
const browser=await chromium.launch({executablePath:process.argv[2],headless:true}),page=await browser.newPage();
const result=await page.evaluate(()=>{
  const rows=[];
  for(let alpha=0;alpha<256;alpha++){
    const source=document.createElement('canvas');source.width=256;source.height=1;
    const bytes=new Uint8ClampedArray(1024);for(let x=0;x<256;x++){bytes[x*4]=x;bytes[x*4+1]=(x*17)%256;bytes[x*4+2]=255-x;bytes[x*4+3]=alpha;}
    source.getContext('2d').putImageData(new ImageData(bytes,256,1),0,0);
    const target=document.createElement('canvas');target.width=256;target.height=1;const ctx=target.getContext('2d');ctx.imageSmoothingEnabled=false;ctx.fillStyle=ctx.createPattern(source,'repeat');ctx.fillRect(0,0,256,1);
    const pixels=ctx.getImageData(0,0,256,1).data;let hash=2166136261;for(let i=0;i<pixels.length;i++)hash=Math.imul(hash^pixels[i],16777619)>>>0;rows.push([alpha,hash]);
  }
  const boundaries=[];
  for(const [w,h] of [[1,1],[16,16],[1,4095],[1,4096],[4095,1],[4096,1],[63,65],[65,63],[64,64],[32,127],[32,128]]){
    const source=document.createElement('canvas');source.width=source.height=1;source.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray([24,24,24,6]),1,1),0,0);
    const target=document.createElement('canvas');target.width=w;target.height=h;const ctx=target.getContext('2d');ctx.fillStyle=ctx.createPattern(source,'repeat');ctx.fillRect(0,0,w,h);
    boundaries.push([w,h,Array.from(ctx.getImageData(0,0,w,h).data.slice(0,4))]);
  }
  const powerRows=[];
  for(const height of [16,17,256])for(const alpha of [1,2,4,8,16,32,64,128])for(const history of ['direct','clear','regions','saveRestore']){
    const source=document.createElement('canvas');source.width=256;source.height=1;
    const bytes=new Uint8ClampedArray(1024);for(let x=0;x<256;x++){bytes[x*4]=x;bytes[x*4+1]=(x*17)%256;bytes[x*4+2]=255-x;bytes[x*4+3]=alpha;}
    source.getContext('2d').putImageData(new ImageData(bytes,256,1),0,0);
    const target=document.createElement('canvas');target.width=256;target.height=height;const ctx=target.getContext('2d');ctx.imageSmoothingEnabled=false;
    if(history==='clear'){ctx.fillStyle='#123456';ctx.fillRect(0,0,256,height);ctx.clearRect(0,0,256,height);}
    ctx.fillStyle=ctx.createPattern(source,'repeat');
    if(history==='regions'){const mid=Math.floor(height/2);ctx.fillRect(0,0,256,mid);ctx.fillRect(0,mid,256,height-mid);}
    else if(history==='saveRestore'){ctx.save();ctx.translate(256,0);ctx.fillRect(-256,0,256,height);ctx.restore();}
    else ctx.fillRect(0,0,256,height);
    const pixels=ctx.getImageData(0,0,256,height).data;let hash=2166136261;for(let i=0;i<pixels.length;i++)hash=Math.imul(hash^pixels[i],16777619)>>>0;powerRows.push([alpha,history,height,hash]);
  }
  return {rows,boundaries,powerRows};
});
process.stdout.write(JSON.stringify({browser:browser.version(),probeSha256:crypto.createHash('sha256').update(fs.readFileSync(__filename)).digest('hex'),result},null,2));await browser.close();
})().catch(error=>{console.error(error);process.exit(1)});
