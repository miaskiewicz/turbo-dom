(() => {
 const r=document.createElementNS('http://www.w3.org/2000/svg','rect'), x=r.width.baseVal;
 const attempt=fn=>{try{return {value:fn()}}catch(e){return {error:e.name}}};
 const inputs=['12.','12.px','\u00a012px','12px\u00a0','\f12px\f','12px','-.5px','2e2px'];
 const out=[]; for(const input of inputs){r.setAttribute('width',input); const read=[x.unitType,x.valueAsString,x.value]; const set=attempt(()=>{x.valueAsString=input;return [r.getAttribute('width'),x.valueAsString]});out.push({read,set});}
 return JSON.stringify(out);
})()
