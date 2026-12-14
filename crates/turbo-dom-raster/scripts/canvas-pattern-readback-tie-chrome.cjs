// Run with: node canvas-pattern-readback-tie-chrome.cjs CHROME PLAYWRIGHT_CORE > fixture.json
const crypto=require('crypto'),fs=require('fs');const {chromium}=require(process.argv[3]);
(async()=>{const browser=await chromium.launch({executablePath:process.argv[2],headless:true}),page=await browser.newPage();
const cases=await page.evaluate(()=>{
 const rows=[];
 for(const size of [1,16,64,256]) {
  const src=document.createElement('canvas');src.width=src.height=size;
  const rgba=new Uint8ClampedArray(size*size*4);
  for(let i=0;i<size*size;i++)rgba.set([24,24,24,6],i*4);
  src.getContext('2d').putImageData(new ImageData(rgba,size,size),0,0);
  const dst=document.createElement('canvas');dst.width=dst.height=size;
  const ctx=dst.getContext('2d');ctx.fillStyle=ctx.createPattern(src,'repeat');ctx.fillRect(0,0,size,size);
  rows.push({size,rgba:Array.from(ctx.getImageData(0,0,size,size).data.slice(0,4))});
 }
 return rows;
});process.stdout.write(JSON.stringify({browser:browser.version(),probeSha256:crypto.createHash('sha256').update(fs.readFileSync(__filename)).digest('hex'),cases}));await browser.close()})().catch(error=>{console.error(error);process.exit(1)});
