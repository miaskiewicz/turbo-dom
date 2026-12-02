async function focusMutationCase(name) {
 const [operation, action] = name.split('/');
 const left=document.createElement('div'),right=document.createElement('div'),third=document.createElement('div');
 const target=document.createElement('input'),reference=document.createElement('button');
 const foreign=document.implementation.createHTMLDocument('foreign');
 document.body.append(left,right,third);left.append(target);right.append(reference);
 const labels=new Map([[left,'left'],[right,'right'],[third,'third'],[target,'target'],[reference,'reference'],[document.body,'body'],[foreign.body,'foreignBody']]);
 const label=node=>node===null?null:labels.get(node)||node.nodeName;
 const events=[];
 target.addEventListener('blur',()=>{
  events.push('blur');
  if(action==='remove') target.remove();
  if(action==='reparent') third.appendChild(target);
  if(action==='adopt') foreign.adoptNode(target);
  if(action==='cycle') target.appendChild(right);
  if(action==='reference') reference.remove();
  if(action==='doctype') right.appendChild(document.createElement('span'));
  if(action==='destination-adopt') foreign.body.appendChild(right);
 });
 target.addEventListener('focusout',()=>events.push('focusout'));
 target.focus();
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
 const result={name,outcome,events,parent:label(target.parentNode),owner:target.ownerDocument===document?'document':'foreign',active:label(document.activeElement),left:[...left.childNodes].map(label),right:[...right.childNodes].map(label),third:[...third.childNodes].map(label),rightOwner:right.ownerDocument===document?'document':'foreign',referenceParent:label(reference.parentNode),connected:target.isConnected};
 const recovery=document.createElement('button');document.body.append(recovery);recovery.focus();result.recovery=document.activeElement===recovery;recovery.remove();result.residue=document.activeElement===document.body;
 return result;
}
