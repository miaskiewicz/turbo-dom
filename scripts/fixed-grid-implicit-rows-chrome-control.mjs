import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
const { values } = parseArgs({options:{chrome:{type:"string"},out:{type:"string"}}});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE) throw new Error("Pass --chrome, --out, and PLAYWRIGHT_CORE");
const hash = (data) => createHash("sha256").update(data).digest("hex");
const executableSha256 = hash(readFileSync(values.chrome));
if (executableSha256 !== "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97") throw new Error("Chrome pin mismatch");
const { chromium } = createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE);
const browser = await chromium.launch({executablePath:values.chrome,headless:true});
const configs=[
 {display:'inline-grid',tracks:[40,60],count:1},
 {display:'inline-grid',tracks:[40,60],count:5},
 {display:'inline-grid',tracks:[50,50],trackSpec:'repeat(2, minmax(0,1fr))',rows:[30,30],rootHeight:60,count:4},
 {tracks:[40,60],count:5,gap:'align-items:normal;justify-items:normal;align-content:normal;justify-content:normal;grid-template-rows:none;grid-auto-columns:minmax(0,1fr)',itemDefaults:'align-self:auto;justify-self:auto;'},
 {tracks:[40,60],count:5,gap:'align-items:stretch;justify-items:stretch;align-content:stretch;justify-content:stretch',itemDefaults:'align-self:normal;justify-self:normal;'},
 {tracks:[40,60],rows:[30,30,30],rootHeight:90,rootWidth:160,count:5,gap:'align-items:normal;justify-items:stretch;align-content:stretch;justify-content:normal',itemDefaults:'align-self:stretch;justify-self:stretch;'},
 {tracks:[40,80],trackSpec:'minmax(0, 1fr) minmax(0px, 2fr)',count:5},
 {tracks:[50,50],trackSpec:'repeat(2, minmax(0, 1fr))',count:5},
 {tracks:[20,40,40],trackSpec:'20px repeat(2, minmax(0, 1fr))',count:5},
 {tracks:[40,60],rows:[20,40],rowSpec:'minmax(0, 1fr) minmax(0, 2fr)',rootHeight:60,count:4},
 {tracks:[40,60],rows:[30,30],rowSpec:'repeat(2, minmax(0, 1fr))',rootHeight:60,count:4},
 {tracks:[40,60],trackSpec:'40% 60%',count:5},
 {tracks:[30,90],trackSpec:'25% 1fr',count:5},
 {tracks:[40.5,59.5],count:5},
 {tracks:[40,60],rows:[20,40],rowSpec:'1fr 2fr',rootHeight:60,count:4},
 {tracks:[40,60],rows:[30,60],rowSpec:'30px 1fr',rootHeight:90,count:4},
 {tracks:[40,60],rows:[20,60],rowSpec:'25% 75%',rootHeight:80,count:4},
 {tracks:[40,60],rows:[20.5,39.5],rootHeight:60,count:4},
 {tracks:[50,50],rootWidth:100,count:5,gap:"gap:1px",rowGap:1,columnGap:1},
 {tracks:[40,60],rootWidth:160,count:5},
 {tracks:[40,60],rootWidth:80,count:5},
 {tracks:[25,25],trackSpec:'0.25fr 0.25fr',rootWidth:100,count:5},
 {tracks:[20,20,20],trackSpec:'20px 0.25fr 0.25fr',rootWidth:100,count:5},
 {tracks:[40,40],trackSpec:'repeat(2, 40px)',count:5},
 {tracks:[20,40,20,40],trackSpec:'repeat(2, 20px 40px)',count:7},
 {tracks:[20,40,40],trackSpec:'20px repeat(2, 1fr)',count:5},
 {tracks:[40,40],trackSpec:'repeat(2, 1fr)',rows:[20,30,20,30],rowSpec:'repeat(2, 20px 30px)',count:7},
 {tracks:[40,80],trackSpec:'1fr 2fr',count:5},
 {tracks:[40,60],trackSpec:'0.4fr 0.6fr',count:5},
 {tracks:[20,40,60],trackSpec:'20px 1fr 1.5fr',count:5},
 {tracks:[40,80],trackSpec:'1fr 2fr',count:5,gap:'gap:4px 8px',rowGap:4,columnGap:8},
 {tracks:[40,60],count:5},
 {tracks:[20,30,40],rows:[30,50],count:8},
 {tracks:[40,60],rows:[30],count:5},
 {tracks:[40,60],count:1},
 {tracks:[40,60],rows:[30,40,50],count:3},
 {tracks:[40,60],count:5,gap:"gap:4px 8px",rowGap:4,columnGap:8},
 {tracks:[40,60],count:5,gap:"row-gap:5px;column-gap:3px;grid-auto-flow:row dense;grid-auto-rows:auto;grid-auto-columns:auto",rowGap:5,columnGap:3},
 {tracks:[40,60],rows:[30],count:5,gap:"row-gap:0.5px;column-gap:1.25px",rowGap:0.5,columnGap:1.25},
 {tracks:[40,60],count:5,gap:"grid-auto-rows:20px"},
 {tracks:[40,60],rows:[30,50,20],count:5,rootHeight:120,gap:"gap:2px 4px",rowGap:2,columnGap:4},
 {tracks:[40,60],count:5,rootHeight:100,gap:"grid-auto-rows:20px 30px"},
 {tracks:[40,60],count:5,gap:"grid-auto-rows:20px 30px;gap:4px 8px",rowGap:4,columnGap:8},
 {tracks:[40,60],rows:[10],count:7,gap:"grid-auto-rows:20px 30px;gap:2px 4px",rowGap:2,columnGap:4},
 {tracks:[40,60],count:5,gap:"grid-auto-rows:0px 20px;gap:4px 0px",rowGap:4},
 {tracks:[40,60],count:5,gap:"grid-auto-rows:auto 20px;gap:3px 2px",rowGap:3,columnGap:2},
];
try {
 if(browser.version()!=="158.0.8127.88")throw new Error("Chrome version mismatch");
 const page=await browser.newPage({viewport:{width:240,height:200},deviceScaleFactor:1}),cases=[],inputs=[];
 for(const config of configs)for(const owner of [...new Set([0,Math.floor(config.count/2),config.count-1])])for(const width of ['auto','50%'])for(const heightMode of ['fixed','auto','percent','auto-owner'])for(const tag of ['div','span'])inputs.push({...config,owner,width,heightMode,tag});
 inputs.push({tracks:[40,60],count:5,owner:4,width:'auto',heightMode:'fixed',tag:'div',gap:'grid-auto-rows:minmax(10px,20px)',unsupported:true});
 inputs.push({tracks:[40,60],count:5,owner:4,width:'auto',heightMode:'fixed',tag:'div',gap:'grid-auto-flow:column',unsupported:true});
 inputs.push({tracks:[40,60],count:5,owner:4,width:'auto',heightMode:'fixed',tag:'div',rootHeight:100,unsupported:true});
 inputs.push({tracks:[40,60],trackSpec:'1fr 2fr',count:5,owner:4,width:'auto',heightMode:'fixed',tag:'div',unsupported:true});
 inputs.push({tracks:[40,60],rootWidth:100.1,count:5,owner:4,width:'auto',heightMode:'fixed',tag:'div',unsupported:true});
 inputs.push({tracks:[40,60],rows:[30,50,20],rootHeight:100.1,count:5,owner:4,width:'auto',heightMode:'fixed',tag:'div',unsupported:true});
 inputs.push({tracks:[40,60],rows:[80,80],rowSpec:'1fr 2fr',rootHeight:60,count:4,owner:3,width:'auto',heightMode:'fixed',tag:'div',unsupported:true});
 inputs.push({tracks:[20,30],count:5,owner:4,width:'auto',heightMode:'fixed',tag:'div',gap:'grid-auto-flow:column;grid-auto-columns:20px 30px',targetPosition:'absolute'});
 for(const config of [{display:'inline-grid',columnSizes:'20px 30px'}, {columnSizes:'20px 30px',rowSpec:'2fr 3fr'},{columnSizes:'20px 30px',rowSpec:'40% 60%'},{columnSizes:'20px 30px'},{columnSizes:'20px 30px',columns:[40]},{columnSizes:'20px 30px',columnGap:4,rowGap:2}])for(const owner of [0,2,4])for(const width of ['auto','50%'])for(const heightMode of ['auto','percent'])for(const tag of ['div','span'])inputs.push({...config,column:true,tracks:[20,30],count:5,owner,width,heightMode,tag});
 for(const align of ['normal','stretch'])inputs.push({tracks:[40,60],trackSpec:'none',count:3,owner:1,width:'auto',heightMode:'fixed',tag:'div',gap:`justify-content:${align}`,targetPosition:'absolute'});
 for(const input of inputs) {
  const {tracks,rows,count,owner,width,heightMode,tag}=input;
  const items=Array.from({length:count},(_,i)=>{const h=rows?.[Math.min(Math.floor(i/tracks.length),rows.length-1)]??30;const size=heightMode==='auto'||(heightMode==='auto-owner'&&i===owner)?'auto':heightMode==='percent'&&i===owner?'50%':`${h}px`;return `<div ${i===owner?'id=p':''} style="width:${width};height:${size};${input.itemDefaults||''}${i===owner?'transform:translate(1px,2px)':''}">${i===owner?`\n <${tag} id=f style="position:${input.targetPosition||'fixed'};left:50%;top:50%;width:25%;height:50%"></${tag}>\n `:''}</div>`;}).join('\n ');
  let html=`<!doctype html><body style="margin:0;height:1000px">\n <div style="position:absolute;left:40px;top:30px">\n <div id=g style="display:${input.display||'grid'};${input.rootHeight?`height:${input.rootHeight}px;`:''}width:${input.rootWidth||tracks.reduce((a,b)=>a+b,0)+(input.columnGap||0)*(tracks.length-1)}px;grid-template-columns:${input.trackSpec||tracks.map(w=>`${w}px`).join(' ')};${rows?`grid-template-rows:${input.rowSpec||rows.map(h=>`${h}px`).join(' ')};`:''}${input.gap||''}">\n ${items}\n </div>\n </div>\n </body>`;
  if(input.column) {
   const columnItems=Array.from({length:count},(_,i)=>`<div ${i===owner?'id=p':''} style="width:${width};height:${heightMode==='percent'?'50%':'auto'};${i===owner?'transform:translate(1px,2px)':''}">${i===owner?`<${tag} id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%"></${tag}>`:''}</div>`).join('\n ');
   html=`<!doctype html><body style="margin:0;height:1000px"><div style="position:absolute;left:40px;top:30px"><div id=g style="display:${input.display||'grid'};width:120px;height:${50+(input.rowGap||0)}px;grid-template-rows:${input.rowSpec||'20px 30px'};grid-auto-flow:column dense;grid-auto-columns:${input.columnSizes};${input.columns?`grid-template-columns:${input.columns.map(v=>v+'px').join(' ')};`:''}gap:${input.rowGap||0}px ${input.columnGap||0}px">${columnItems}</div></div></body>`;
  }
  await page.setContent(html);
  await page.evaluate(()=>scrollTo(0,0));
  const sample=()=>{const rects=['g','p','f'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height];});const r=document.getElementById('f').getBoundingClientRect();return {rects,hit:document.elementFromPoint(r.x+r.width/2,r.y+r.height/2)?.id||''};};
  const initial=await page.evaluate(sample);
  await page.evaluate(()=>scrollTo(0,20));
  const scrolled=await page.evaluate(sample);
  cases.push({...input,html,initial,scrolled});
 }
 writeFileSync(values.out,JSON.stringify({browser:browser.version(),executableSha256,probeSha256:hash(readFileSync(new URL(import.meta.url))),cases},null,2)+"\n",{flag:"wx"});
} finally {await browser.close();}
