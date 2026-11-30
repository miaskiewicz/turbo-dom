async function focusMutationBoundary(name) {
 const source=document.createElement('div'),destination=document.createElement('div');
 const target=document.createElement('input'),old=document.createElement('input'),tail=document.createElement('b');
 document.body.append(source,destination);source.append(target);destination.append(old,tail);
 const names=new Map([[source,'source'],[destination,'destination'],[target,'target'],[old,'old'],[tail,'tail']]);
 const label=node=>node===null?null:names.get(node)||node.nodeName;
 const records=rows=>rows.map(row=>({target:label(row.target),added:[...row.addedNodes].map(label),removed:[...row.removedNodes].map(label),previous:label(row.previousSibling),next:label(row.nextSibling)}));
 const observer=new MutationObserver(()=>{});observer.observe(source,{childList:true});observer.observe(destination,{childList:true});
 let result,events=[];
 if(name==='focused-replace-retains-following-sibling') {
  target.addEventListener('blur',()=>events.push('blur'));target.focus();
  result=destination.replaceChild(target,old)===old;
 } else if(name==='focused-old-self-removal') {
  tail.remove();observer.takeRecords();old.addEventListener('blur',()=>{events.push('blur');old.remove();});old.focus();
  destination.replaceChildren();result=destination.childNodes.length===0;
 } else if(name==='focused-old-stays-until-replacement') {
  tail.remove();observer.takeRecords();old.addEventListener('blur',()=>events.push('blur'));old.focus();
  destination.replaceChildren();result=destination.childNodes.length===0;
 } else if(name==='fragment-cycle-remains-atomic') {
  const fragment=document.createDocumentFragment();fragment.append(source);observer.takeRecords();
  try{source.appendChild(fragment);result='returned';}catch(error){result=error.name;}
  events=[source.parentNode===fragment,fragment.firstChild===source,target.parentNode===source];
 } else if(name==='fragment-inserts-in-order') {
  const fragment=document.createDocumentFragment();fragment.append(target,source);observer.takeRecords();
  destination.insertBefore(fragment,tail);
  result=[fragment.childNodes.length,destination.childNodes[1]===target,destination.childNodes[2]===source];
 } else if(name==='doctype-rejected-before-removal') {
  const doctype=document.implementation.createDocumentType('html','','');
  try{destination.replaceChildren(doctype);result='returned';}catch(error){result=error.name;}
  events=[old.parentNode===destination,tail.parentNode===destination,doctype.parentNode===null];
 } else if(name==='shadow-root-rejected-before-removal') {
  const shadow=source.attachShadow({mode:'open'});
  try{destination.replaceChildren(shadow);result='returned';}catch(error){result=error.name;}
  events=[old.parentNode===destination,tail.parentNode===destination,shadow.host===source];
 } else throw Error('Unknown case '+name);
 const pending=records(observer.takeRecords());observer.disconnect();
 const recovery=document.createElement('i');destination.append(recovery);
 return {name,result,events,source:[...source.childNodes].map(label),destination:[...destination.childNodes].filter(node=>node!==recovery).map(label),oldParent:label(old.parentNode),targetParent:label(target.parentNode),records:pending,recovery:recovery.parentNode===destination};
}
