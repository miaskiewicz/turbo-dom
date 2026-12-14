// Direct core control only; no WPT or live Range claim.
(()=>{
  const units=s=>Array.from({length:s.length},(_,i)=>s.charCodeAt(i));
  const record=(r,names)=>({type:r.type,target:names.get(r.target),old:r.oldValue===null?null:units(r.oldValue),removed:[...r.removedNodes].map(n=>names.get(n))});
  function run(xml){
    const d=new DOMParser().parseFromString(xml?'<main><span/></main>':'<main><span></span></main>',xml?'application/xml':'text/html');
    const root=d.querySelector('main'),nested=d.querySelector('span'),a=d.createTextNode(xml?'\ud800A':'A'),empty=d.createTextNode(''),b=d.createTextNode(xml?'\udc00':'B'),c=xml?d.createCDATASection('C'):d.createTextNode('C'),x=d.createTextNode('D'),y=d.createTextNode('E');
    for(const n of [a,empty,b,c])root.insertBefore(n,nested);nested.append(x,y);
    const names=new Map([[root,'root'],[nested,'nested'],[a,'a'],[empty,'empty'],[b,'b'],[c,'c'],[x,'x'],[y,'y']]);
    const observer=new MutationObserver(()=>{});observer.observe(root,{subtree:true,childList:true,characterData:true,characterDataOldValue:true});root.normalize();
    return {children:[...root.childNodes].map(n=>names.get(n)),first:units(a.data),nested:[...nested.childNodes].map(n=>names.get(n)),nestedText:units(x.data),records:observer.takeRecords().map(r=>record(r,names))};
  }
  document.body.textContent=btoa(JSON.stringify({html:run(false),xml:run(true)}));
})();
