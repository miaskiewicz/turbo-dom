// Run with: node canvas-pattern-large-tile-chrome.cjs CHROME PLAYWRIGHT_CORE > fixture.json
const crypto=require('crypto'),fs=require('fs');
const {chromium}=require(process.argv[3]);
(async()=>{
 const browser=await chromium.launch({executablePath:process.argv[2],headless:true}),page=await browser.newPage();
 const cases=await page.evaluate(()=>{
  const rows=[];let seed=0x29184;
  const rnd=()=>{seed=(Math.imul(seed,1664525)+1013904223)>>>0;return seed>>>24;};
  const width=17,height=13,rgba=Array.from({length:width*height*4},rnd);
  for(const rotation of [[0,1,-1,0],[0,-1,1,0],[-1,0,0,-1]]) for(const repetition of ['repeat','repeat-x','repeat-y','no-repeat'])
   for(const shift of [0,-16,-15,-1048575,1048575]) for(const ctm of [-1,1]) for(const alpha of [0,1]) {
    const source=document.createElement('canvas');source.width=width;source.height=height;
    source.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(rgba),width,height),0,0);
    const target=document.createElement('canvas');target.width=6;target.height=4;
    const ctx=target.getContext('2d');ctx.imageSmoothingEnabled=false;ctx.globalAlpha=alpha;
    const pattern=ctx.createPattern(source,repetition),transform=[...rotation,shift,0];
    pattern.setTransform(new DOMMatrix(transform));ctx.fillStyle=pattern;ctx.translate(ctm,-ctm);ctx.fillRect(-6,-6,18,18);
    const paint={__canvasPattern:{width,height,rgba,repetition,transform,smoothing:false,smoothingQuality:'low'}};
    rows.push({ops:[['translate',[ctm,-ctm]],['fillRect',[-6,-6,18,18],paint,'#000','10px sans-serif','alphabetic','start',alpha,'source-over']],rgba:Array.from(ctx.getImageData(0,0,6,4).data)});
   }
  return rows;
 });
 process.stdout.write(JSON.stringify({browser:browser.version(),probeSha256:crypto.createHash('sha256').update(fs.readFileSync(__filename)).digest('hex'),cases}));await browser.close();
})().catch(error=>{console.error(error);process.exit(1)});
