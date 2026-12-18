// Run with: node canvas-pattern-double-chrome.cjs CHROME PLAYWRIGHT_CORE > fixture.json
const crypto = require('crypto');
const fs = require('fs');
const { chromium } = require(process.argv[3]);
(async () => {
  const browser = await chromium.launch({executablePath: process.argv[2], headless: true});
  const page = await browser.newPage();
  const cases = await page.evaluate(() => {
    const rows = [];
    for (const mode of ['random', 'boundary', 'ctm']) {
      let seed = 0x12345678;
      const rnd = () => { seed = (Math.imul(seed,1664525)+1013904223)>>>0; return seed>>>24; };
      const count = mode === 'random' ? 8 : mode === 'boundary' ? 2 : 4;
      const shifts = mode === 'boundary' ? [1048574,1048575,1048576,-1048574,-1048575,-1048576] : [0,1,-1];
      for (let k=0;k<count;k++) {
        const rgba=Array.from({length:16},rnd);
        for (const repetition of ['repeat','repeat-x','repeat-y','no-repeat']) for (const shift of shifts) for (const rotation of [[0,1,-1,0],[0,-1,1,0],[-1,0,0,-1]]) {
          const source=document.createElement('canvas'); source.width=source.height=2;
          source.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(rgba),2,2),0,0);
          const target=document.createElement('canvas'); target.width=6; target.height=4;
          const ctx=target.getContext('2d'), background='rgba(30,40,50,0.5)';
          ctx.fillStyle=background; ctx.fillRect(0,0,6,4); ctx.imageSmoothingEnabled=false;
          const pattern=ctx.createPattern(source,repetition), transform=[...rotation,shift,shift];
          pattern.setTransform(new DOMMatrix(transform)); ctx.fillStyle=pattern;
          if (mode === 'ctm') ctx.translate(1,-1);
          ctx.fillRect(0,0,6,4);
          const paint={__canvasPattern:{width:2,height:2,rgba,repetition,transform,smoothing:false,smoothingQuality:'low'}};
          const ops=[['fillRect',[0,0,6,4],background,'#000','10px sans-serif','alphabetic','start',1,'source-over']];
          if (mode === 'ctm') ops.push(['translate',[1,-1]]);
          ops.push(['fillRect',[0,0,6,4],paint,'#000','10px sans-serif','alphabetic','start',1,'source-over']);
          rows.push({ops,rgba:Array.from(ctx.getImageData(0,0,6,4).data)});
        }
      }
    }
    return rows;
  });
  const probeSha256=crypto.createHash('sha256').update(fs.readFileSync(__filename)).digest('hex');
  process.stdout.write(JSON.stringify({browser:browser.version(),probeSha256,cases}));
  await browser.close();
})().catch(error=>{console.error(error);process.exit(1)});
