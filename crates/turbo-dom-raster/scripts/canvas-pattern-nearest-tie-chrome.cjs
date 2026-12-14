// Run with: node canvas-pattern-nearest-tie-chrome.cjs CHROME PLAYWRIGHT_CORE > fixture.json
const crypto=require('crypto'),fs=require('fs');
const {chromium}=require(process.argv[3]);
(async()=>{
 const browser=await chromium.launch({executablePath:process.argv[2],headless:true}),page=await browser.newPage();
 const cases=await page.evaluate(()=>{
  const out=[];
  for(const scale of [0.5,1.25,1.5]) {
   const src=document.createElement('canvas');src.width=4;src.height=1;
   const rgba=[10,0,0,255,40,0,0,255,80,0,0,255,160,0,0,255];
   src.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(rgba),4,1),0,0);
   const dst=document.createElement('canvas');dst.width=12;dst.height=1;
   const ctx=dst.getContext('2d');ctx.imageSmoothingEnabled=false;
   const pattern=ctx.createPattern(src,'repeat'),transform=[scale,0,0,1,0,0];
   pattern.setTransform(new DOMMatrix(transform));ctx.fillStyle=pattern;ctx.fillRect(0,0,12,1);
   const paint={__canvasPattern:{width:4,height:1,rgba,repetition:'repeat',transform,smoothing:false}};
   out.push({ops:[['fillRect',[0,0,12,1],paint,'#000','10px sans-serif','alphabetic','start',1,'source-over']],rgba:Array.from(ctx.getImageData(0,0,12,1).data)});
  }
  return out;
 });
 process.stdout.write(JSON.stringify({browser:browser.version(),probeSha256:crypto.createHash('sha256').update(fs.readFileSync(__filename)).digest('hex'),cases}));await browser.close();
})().catch(error=>{console.error(error);process.exit(1)});
