(() => {
 const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),r=document.createElementNS(ns,'rect');svg.setAttribute('viewBox','0 0 400 80');svg.style.fontSize='20px';r.setAttribute('width','25%');r.setAttribute('x','2em');svg.append(r);document.body.append(svg);
 const oldStyle=window.getComputedStyle, oldProperty=CSSStyleDeclaration.prototype.getPropertyValue, oldParent=Object.getOwnPropertyDescriptor(Node.prototype,'parentElement');
 const bad=()=>{throw new Error('poison')};let result;
 try {window.getComputedStyle=bad; CSSStyleDeclaration.prototype.getPropertyValue=bad;Object.defineProperty(Node.prototype,'parentElement',{configurable:true,get:bad});try{result=[r.width.baseVal.value,r.x.baseVal.value]}catch(e){result=e.name}}
 finally {window.getComputedStyle=oldStyle;CSSStyleDeclaration.prototype.getPropertyValue=oldProperty;Object.defineProperty(Node.prototype,'parentElement',oldParent);svg.remove()}
 return JSON.stringify(result);
})()
