// Deep counter math controls captured from Chrome 158.
(async () => JSON.stringify((() => {
  const expressions=['1 + 1','1 / 3','0.1 + 0.2','(3 + 5) * 2','min(2, 3)','max(-1, 4)','clamp(0, 7, 5)','pi','e','abs(-2)','sign(-2)','abs(calc(1 / 0))','1e999 / 2','min(calc(1 / 0),2)','1 +1','0.123456789 + 0.000000049','0.1 * 0.1 / 0.3','1e-8 * 2','1e-50','1e-100','1e39','1 / -0','0 / -0','-0 * 1','min(-0,0)','max(-0,0)','1 / min(-0,0)','1 / max(-0,0)','1px'];
  const rows=[];
  for(const depth of [1,12,13,16,24,40,60]) for(const expr of expressions) {
    const value='calc('.repeat(depth)+expr+')'.repeat(depth);
    const style=document.createElement('style');style.textContent='@counter-style a {system:fixed 1;symbols:"a"}';document.head.append(style);
    const rule=style.sheet.cssRules[0];rule.pad=value+' "0"';rows.push([depth,expr,rule.pad]);style.remove();
  }
  let seed=0x9e3779b9;
  const rnd=()=>{seed=(Math.imul(seed,1664525)+1013904223)>>>0;return seed;};
  for(const depth of [13,60]) for(let i=0;i<20;i++) {
    const a=(rnd()%1000000+1)/100003,b=(rnd()%1000000+1)/100019,c=(rnd()%1000000+1)/100043;
    const expr='('+a+' / '+b+') * '+c,value='calc('.repeat(depth)+expr+')'.repeat(depth);
    const style=document.createElement('style');style.textContent='@counter-style a {system:fixed 1;symbols:"a"}';document.head.append(style);
    const rule=style.sheet.cssRules[0];rule.pad=value+' "0"';rows.push([depth,expr,rule.pad]);style.remove();
  }
  return rows;
})()))()
