async function focusedRemovalSnapshot(name) {
 const destination=document.createElement('div'),third=document.createElement('div'),old=document.createElement('input');
 const foreign=document.implementation.createHTMLDocument('foreign');
 document.body.append(destination,third);destination.append(old);
 const labels=new Map([[destination,'destination'],[third,'third'],[old,'old'],[foreign.body,'foreignBody']]);
 const label=node=>node===null?null:labels.get(node)||node.nodeName;
 const observer=new MutationObserver(()=>{});observer.observe(destination,{childList:true});observer.observe(third,{childList:true});
 let blur=0,error=null;
 old.addEventListener('blur',()=>{
  blur++;
  if(name==='remove')old.remove();
  if(name==='reparent')third.appendChild(old);
  if(name==='adopt')foreign.adoptNode(old);
  if(name==='reinsert')destination.appendChild(old);
  if(name==='failed-removal')try{destination.removeChild(third);}catch(caught){error=caught.name;}
 });
 old.focus();destination.replaceChildren();
 const records=observer.takeRecords().map(row=>({target:label(row.target),added:[...row.addedNodes].map(label),removed:[...row.removedNodes].map(label),previous:label(row.previousSibling),next:label(row.nextSibling)}));
 observer.disconnect();
 const result={name,blur,error,parent:label(old.parentNode),foreignOwner:old.ownerDocument===foreign,destination:[...destination.childNodes].map(label),third:[...third.childNodes].map(label),records};
 const recovery=document.createElement('input');destination.append(recovery);recovery.focus();result.recovery=document.activeElement===recovery;
 return result;
}
