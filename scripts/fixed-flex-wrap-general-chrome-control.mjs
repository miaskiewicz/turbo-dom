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
const scenarios=[
 {width:124,widths:[40,60,30,50,20],heights:[20,40,30,20,50],rowGap:4},
 {width:128,widths:[40,60,40,60,40],heights:[20,40,30,20,50],columnGap:4,rowGap:6},
 {width:100,widths:[40,40,40,40],heights:[20,40,20,40],bases:[60,60,20,20],grows:[1,1,1,1],rowGap:4},
 {width:104,widths:[40,40,40,40],heights:[20,40,20,40],bases:[20,20,20,20],grows:[1,1,1,1],columnGap:4,rowGap:6},
 {width:108,widths:[160,40,40],heights:[20,40,20],columnGap:4,rowGap:6},
 {width:100,widths:[40,40,40,40],heights:[20,40,20,40],bases:[0,0,0,0],grows:[.25,.25,.25,.25],rowGap:6},
 {width:108,widths:[160,40,40],heights:[20,40,20],shrinks:[0,1,1],columnGap:4,rowGap:6,onlyStart:true},
];
const profiles=[
 {justify:'flex-start',align:'stretch',content:'stretch'},
 {justify:'center',align:'center',content:'center'},
 {justify:'flex-end',align:'flex-end',content:'flex-end'},
 {justify:'space-between',align:'flex-start',content:'space-between'},
 {justify:'space-around',align:'center',content:'space-around'},
 {justify:'space-evenly',align:'flex-end',content:'space-evenly'},
];
const inputs=[];
for(const scenario of scenarios)for(const wrap of ['wrap','wrap-reverse'])for(const direction of ['row','row-reverse'])for(const autoHeight of [false,true])for(const profile of scenario.onlyStart?profiles.slice(0,1):profiles)for(const owner of [...new Set([0,Math.floor(scenario.widths.length/2),scenario.widths.length-1])])inputs.push({...scenario,...profile,wrap,direction,autoHeight,owner});
const legacy={width:100,widths:[60,60],heights:[60,60],wrap:'wrap',direction:'row',autoHeight:false,height:120,owner:1,justify:'flex-start',align:'stretch',content:'flex-start',ownerStyle:'overflow:hidden;transform:translate(1px,0px);',fixedStyle:'position:fixed;left:5px;top:7px;width:20px;height:10px'};
for(const parentOverride of ['flex-wrap:wrap-reverse','height:140px','align-content:center','align-items:center','justify-content:center','column-gap:1px','flex-direction:row-reverse'])inputs.push({...legacy,parentOverride});
for(const firstStyle of ['width:40px;','height:50px;','flex:1;'])inputs.push({...legacy,firstStyle});
inputs.push({...legacy,ownerStyle:legacy.ownerStyle+'width:50px;'});
for(const gapOverride of ['gap:1px','row-gap:1px','column-gap:2px;gap:4px'])inputs.push({width:100,widths:[60,60],heights:[80,80],wrap:'nowrap',direction:'row',autoHeight:false,height:80,owner:1,...profiles[0],gapOverride});
inputs.push({...scenarios[0],width:100.1,wrap:'wrap',direction:'row',autoHeight:true,owner:0,...profiles[0],unsupported:true});
inputs.push({width:100,widths:[30,30,30],heights:[20,20,20],grows:[1,1,1],wrap:'wrap',direction:'row',autoHeight:true,owner:0,...profiles[0],unsupported:true});
inputs.push({...scenarios[0],wrap:'wrap',direction:'row',autoHeight:true,owner:0,...profiles[0],flow:true,unsupported:true});
inputs.push({...scenarios[0],wrap:'wrap',direction:'row',autoHeight:false,height:10,owner:0,...profiles[0],unsupported:true});
inputs.push({...scenarios[0],wrap:'wrap',direction:'column',autoHeight:true,owner:0,...profiles[0],unsupported:true});
try {
 if(browser.version()!=='158.0.8127.88')throw new Error('Chrome version mismatch');
 const page=await browser.newPage({viewport:{width:240,height:200},deviceScaleFactor:1}),cases=[];
 for(const input of inputs){
  const {width,widths,heights,bases,grows,shrinks,wrap,direction,autoHeight,owner,justify,align,content}=input;
  let main=0,cross=0,natural=0,inLine=0;
  for(let i=0;i<widths.length;i++){
   const basis=bases?.[i]??widths[i],next=main+(inLine?input.columnGap||0:0)+basis;
   if(inLine>0&&next>width){natural+=cross+(input.rowGap||0);cross=0;main=basis;inLine=1;}else{main=next;inLine++;}
   cross=Math.max(cross,heights[i]);
  }
  natural+=cross;
  const height=input.height??natural+60;
  const items=widths.map((w,i)=>`<div ${i===owner?'id=p':''} style="width:${w}px;height:${heights[i]}px;${bases?`flex-basis:${bases[i]}px;`:''}${grows?`flex-grow:${grows[i]};`:''}${shrinks?`flex-shrink:${shrinks[i]};`:''}${i===owner?'transform:translate(1px,2px);':''}${i===owner?input.ownerStyle||'':i===0?input.firstStyle||'':''}">${i===owner?`<div id=f style="${input.fixedStyle||'position:fixed;left:50%;top:50%;width:25%;height:50%'}"></div>`:input.flow&&i===1?'text':''}</div>`).join('\n ');
  const html=`<!doctype html><body style="margin:0;height:1000px"><div style="position:absolute;left:40px;top:10px"><div id=g style="display:flex;width:${width}px;height:${autoHeight?'auto':`${height}px`};flex-wrap:${wrap};flex-direction:${direction};justify-content:${justify};align-items:${align};align-content:${content};gap:${input.rowGap||0}px ${input.columnGap||0}px;${input.gapOverride||''};${input.parentOverride||''}">${items}</div></div></body>`;
  await page.setContent(html);await page.evaluate(()=>scrollTo(0,0));
  const sample=()=>{const rects=['g','p','f'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height];});const r=document.getElementById('f').getBoundingClientRect();return {rects,hit:document.elementFromPoint(r.x+r.width/2,r.y+r.height/2)?.id||''};};
  const initial=await page.evaluate(sample);await page.evaluate(()=>scrollTo(0,20));const scrolled=await page.evaluate(sample);
  cases.push({...input,html,initial,scrolled});
 }
 writeFileSync(values.out,JSON.stringify({browser:browser.version(),executableSha256,probeSha256:hash(readFileSync(new URL(import.meta.url))),cases},null,2)+'\n',{flag:'wx'});
}finally{await browser.close();}
