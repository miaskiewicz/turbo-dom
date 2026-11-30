async function focusMutationCase(name) {
 const [operation, action] = name.split('/');
 const left=document.createElement('div'),right=document.createElement('div'),third=document.createElement('div');
 const target=document.createElement('input'),reference=document.createElement('button');
 const foreign=document.implementation.createHTMLDocument('foreign');
 document.body.append(left,right,third);left.append(target);right.append(reference);
 const labels=new Map([[left,'left'],[right,'right'],[third,'third'],[target,'target'],[reference,'reference'],[document.body,'body'],[foreign.body,'foreignBody']]);
 const label=node=>node===null?null:labels.get(node)||node.nodeName;
 const events=[],duringBlur=[];let duringRecords=null;
 const records=rows=>rows.map(record=>({target:label(record.target),added:[...record.addedNodes].map(label),removed:[...record.removedNodes].map(label),previous:label(record.previousSibling),next:label(record.nextSibling)}));
 target.addEventListener('blur',()=>{
  events.push('blur');
  duringBlur.push({right:[...right.childNodes].map(label),left:[...left.childNodes].map(label),referenceParent:label(reference.parentNode)});
  if(action==='observer-disconnect') observer.disconnect();
  if(action==='observer-take') duringRecords=records(observer.takeRecords());
  if(action==='observer-register') lateObserver.observe(right,{childList:true});
  if(action==='destination-remove-added'){const extra=document.createElement('i');labels.set(extra,'extra');right.appendChild(extra);extra.remove();}
  if(action==='destination-nonadjacent'){const extra=document.createElement('i'),first=document.createElement('i');labels.set(extra,'extra');labels.set(first,'first');right.appendChild(extra);right.prepend(first);}
  if(action==='destination-adjacent'){const extra=document.createElement('i'),last=document.createElement('i');labels.set(extra,'extra');labels.set(last,'last');right.append(extra,last);}
  if(action==='destination-add'){const extra=document.createElement('i');labels.set(extra,'extra');right.appendChild(extra);}
  if(action==='old-reinsert') right.appendChild(reference);
  if(action==='old-adopt') foreign.adoptNode(reference);
  if(action==='remove') target.remove();
  if(action==='reparent') third.appendChild(target);
  if(action==='adopt') foreign.adoptNode(target);
  if(action==='cycle') target.appendChild(right);
  if(action==='reference') reference.remove();
  if(action==='doctype') right.appendChild(document.createElement('span'));
  if(action==='destination-adopt') foreign.body.appendChild(right);
 });
 target.addEventListener('focusout',()=>events.push('focusout'));
 if(action==='same-parent') right.append(target);
 target.focus();
 const observer = new MutationObserver(()=>{}),lateObserver=new MutationObserver(()=>{});
 for(const node of [left,right,third]) observer.observe(node,{childList:true,subtree:true});
 let outcome;
 try {
  if(operation==='removeChild') left.removeChild(target);
  if(operation==='appendChild') right.appendChild(target);
  if(operation==='insertBefore') right.insertBefore(target,reference);
  if(operation==='replaceChild') right.replaceChild(target,reference);
  if(operation==='append') right.append(target);
  if(operation==='appendPair') right.append(target,'tail');
  if(operation==='replaceChildrenPair') right.replaceChildren(target,'tail');
  if(operation==='replaceChildren') right.replaceChildren(target);
  outcome={kind:'return'};
 }catch(e){outcome={kind:'throw',name:e.name,message:e.message};}
 const result={name,duringBlur,outcome,events,parent:label(target.parentNode),owner:target.ownerDocument===document?'document':'foreign',active:label(document.activeElement),left:[...left.childNodes].map(label),right:[...right.childNodes].map(label),third:[...third.childNodes].map(label),rightOwner:right.ownerDocument===document?'document':'foreign',referenceParent:label(reference.parentNode),connected:target.isConnected};
 result.records=records(observer.takeRecords());result.lateRecords=records(lateObserver.takeRecords());result.duringRecords=duringRecords;observer.disconnect();lateObserver.disconnect();
 const recovery=document.createElement('button');document.body.append(recovery);recovery.focus();result.recovery=document.activeElement===recovery;recovery.remove();result.residue=document.activeElement===document.body;
 return result;
}
