// Counter math controls captured from Chrome 158.
(async () => JSON.stringify((() => {
  const values=['calc(1 / 0)','calc(-1 / 0)','calc(0 / 0)','calc(infinity)','calc(-infinity)','calc(NaN)','calc(infinity + 1)','calc(1 / -0)','calc(1 / 0 + 2)','calc(1e999)','calc(-1e999)','calc(1px)','calc(1 +1)','calc(1/0)','max(1, calc(1 / 0))','min(2, calc(0 / 0))','calc(3e38 * 2)','calc(1e999 / 2)','calc(1e999 * 0)','calc(infinity * 0)','calc(1 / 1e-999)','clamp(0, calc(1 / 0), 2)','calc(1+ 1)','calc((1 / 0) * -1)','calc(1/**/ + 1 / 0)','calc(1 +/**/ 1 / 0)','calc(1 + /*a*/ 1 / 0)','calc(1/**/+/**/1 / 0)'];
  const rows=[];
  for(const field of ['pad','system','range','additiveSymbols']) for(const value of values){
    const style=document.createElement('style');style.textContent='@counter-style a {system:fixed 1;symbols:"a"}';document.head.append(style);
    const rule=style.sheet.cssRules[0];let input=field==='pad'?value+' "0"':field==='system'?'fixed '+value:field==='range'?value+' 2':value+' "a"';
    rule[field]=input;rows.push([field,input,rule[field],rule.cssText]);style.remove();
  }
  return rows;
})()))()
