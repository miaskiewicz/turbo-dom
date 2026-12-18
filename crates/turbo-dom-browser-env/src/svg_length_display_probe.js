(() => {
 const ns='http://www.w3.org/2000/svg', root=document.createElementNS(ns,'svg'), r=document.createElementNS(ns,'rect');root.setAttribute('viewBox','0 0 400 80');r.setAttribute('width','25%');root.append(r);document.body.append(root);
 const a=fn=>{try{return fn()}catch(e){return e.name}};const read=()=>a(()=>r.width.baseVal.value);
 const result={normal:read()};root.style.display='none';result.none=read();root.style.display='';root.style.visibility='hidden';result.hidden=read();root.remove();return JSON.stringify(result);
})()
