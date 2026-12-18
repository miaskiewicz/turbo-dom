// Run with: node canvas-pattern-chrome-control.cjs CHROME PLAYWRIGHT_CORE > fixture.json
const fs = require('fs');
const crypto = require('crypto');
const { chromium } = require(process.argv[3]);
(async () => {
  const executable = process.argv[2];
  const browser = await chromium.launch({ executablePath: executable, headless: true });
  const page = await browser.newPage();
  const cases = await page.evaluate(() => {
    const sources = [
      [255,0,0,255,0,255,0,255,0,0,255,255,255,255,0,255],
      [137,31,213,1,16,128,255,63,254,1,7,128,22,153,220,254],
    ];
    const rows = [];
    for (const rgba of sources) for (const repetition of ['repeat','repeat-x','repeat-y','no-repeat'])
      for (const transform of [[1,0,0,1,0,0],[1,0,0,1,1,1],[1,0,0,1,1048575,0],[1,0,0,1,1048576,0],[1,0,0,1,-1048575,0],[1,0,0,1,-1048576,0]]) for (const smoothing of [false,true]) for (const quality of ['low','medium','high']) {
        const source = document.createElement('canvas'); source.width = source.height = 2;
        source.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(rgba),2,2),0,0);
        const target = document.createElement('canvas'); target.width = 6; target.height = 4;
        const context = target.getContext('2d'); context.imageSmoothingEnabled = smoothing; context.imageSmoothingQuality = quality;
        const pattern = context.createPattern(source,repetition); pattern.setTransform(new DOMMatrix(transform));
        context.fillStyle = pattern; context.fillRect(0,0,6,4);
        const paint = {__canvasPattern:{width:2,height:2,rgba,repetition,transform,smoothing,smoothingQuality:quality}};
        rows.push({ops:[['fillRect',[0,0,6,4],paint,'#000','10px sans-serif','alphabetic','start',1,'source-over']],rgba:Array.from(context.getImageData(0,0,6,4).data)});
      }
    for (const repetition of ['repeat','repeat-x','repeat-y','no-repeat']) for (const alpha of [0.25,0.5,1]) for (const background of ['rgba(30,40,50,0.5)','rgb(12,34,56)']) {
      const rgba=sources[1],source=document.createElement('canvas');source.width=source.height=2;
      source.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(rgba),2,2),0,0);
      const target=document.createElement('canvas');target.width=6;target.height=4;const context=target.getContext('2d');
      context.fillStyle=background;context.fillRect(0,0,6,4);context.globalAlpha=alpha;
      context.fillStyle=context.createPattern(source,repetition);context.fillRect(0,0,6,4);
      const paint={__canvasPattern:{width:2,height:2,rgba,repetition,transform:[1,0,0,1,0,0],smoothing:true,smoothingQuality:'low'}};
      rows.push({ops:[['fillRect',[0,0,6,4],background,'#000','10px sans-serif','alphabetic','start',1,'source-over'],['fillRect',[0,0,6,4],paint,'#000','10px sans-serif','alphabetic','start',alpha,'source-over']],rgba:Array.from(context.getImageData(0,0,6,4).data)});
    }
    return rows;
  });
  const hash = data => crypto.createHash('sha256').update(data).digest('hex');
  process.stdout.write(JSON.stringify({browser:await browser.version(),executableSha256:hash(fs.readFileSync(executable)),probeSha256:hash(fs.readFileSync(__filename)),cases})+'\n');
  await browser.close();
})().catch(error => { console.error(error); process.exitCode = 1; });
