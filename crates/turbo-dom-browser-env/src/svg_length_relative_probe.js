(() => {
 const ns='http://www.w3.org/2000/svg';
 const attempt=fn=>{try{return {value:fn()}}catch(e){return {error:e.name}}};
 const root=document.createElementNS(ns,'svg'); root.setAttribute('width','200');root.setAttribute('height','100');root.setAttribute('viewBox','0 0 400 80');root.style.fontSize='20px';
 const rect=document.createElementNS(ns,'rect');rect.setAttribute('width','25%');rect.setAttribute('height','50%');root.append(rect);
 const circle=document.createElementNS(ns,'circle');circle.setAttribute('r','25%');root.append(circle);
 const result={detached:attempt(()=>rect.width.baseVal.value), detachedEm:attempt(()=>{rect.setAttribute('x','2em');return rect.x.baseVal.value;})};
 document.body.append(root);
 result.connected={width:attempt(()=>rect.width.baseVal.value),height:attempt(()=>rect.height.baseVal.value),r:attempt(()=>circle.r.baseVal.value),em:attempt(()=>rect.x.baseVal.value)};
 result.setWidth=attempt(()=>{rect.width.baseVal.value=80;return [rect.getAttribute('width'),rect.width.baseVal.value]});
 result.toPercent=attempt(()=>{rect.height.baseVal.valueAsString='20px';rect.height.baseVal.convertToSpecifiedUnits(2);return [rect.getAttribute('height'),rect.height.baseVal.value]});
 const nested=document.createElementNS(ns,'svg');nested.setAttribute('width','100');nested.setAttribute('height','40');nested.setAttribute('viewBox','0 0 40 20');const inside=document.createElementNS(ns,'rect');inside.setAttribute('width','50%');inside.setAttribute('height','50%');nested.append(inside);root.append(nested);
 result.nested=[attempt(()=>inside.width.baseVal.value),attempt(()=>inside.height.baseVal.value)];
 const noBox=document.createElementNS(ns,'svg');noBox.setAttribute('width','200');noBox.setAttribute('height','100');const noBoxRect=document.createElementNS(ns,'rect');noBoxRect.setAttribute('width','50%');noBox.append(noBoxRect);document.body.append(noBox);
 result.noBox=attempt(()=>noBoxRect.width.baseVal.value);
 root.remove();noBox.remove();return JSON.stringify(result);
})()
