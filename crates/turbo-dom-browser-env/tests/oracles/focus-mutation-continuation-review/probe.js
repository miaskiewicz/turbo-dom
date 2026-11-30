async function mutationReviewCase(name) {
 const left=document.createElement('div'),right=document.createElement('div'),target=document.createElement('input'),old=document.createElement('div'),leaf=document.createElement('span'),extra=document.createElement('i');
 document.body.append(left,right);left.append(target);right.append(old);old.append(leaf);
 const labels=new Map([[left,'left'],[right,'right'],[target,'target'],[old,'old'],[leaf,'leaf'],[extra,'extra']]);
 const label=node=>node===null?null:labels.get(node)||node.nodeName;
 const rows=records=>records.map(row=>({type:row.type,target:label(row.target),added:[...row.addedNodes].map(label),removed:[...row.removedNodes].map(label),previous:label(row.previousSibling),next:label(row.nextSibling),attribute:row.attributeName}));
 const list=new MutationObserver(()=>{}),attributes=new MutationObserver(()=>{});
 if(name==='attributes-only-transient'){
  list.observe(right,{childList:true});attributes.observe(right,{attributes:true,subtree:true});
 }
 target.addEventListener('blur',()=>{
  if(name==='first-observer-during-blur'){list.observe(right,{childList:true});right.append(extra);}
  if(name==='attributes-only-transient')leaf.setAttribute('data-lifecycle','changed');
 });
 target.focus();let outcome;
 try{right.replaceChildren(target);outcome='return';}catch(error){outcome={name:error.name,message:error.message};}
 return {name,outcome,list:rows(list.takeRecords()),attributes:rows(attributes.takeRecords()),children:[...right.childNodes].map(label),active:document.activeElement===document.body};
}
