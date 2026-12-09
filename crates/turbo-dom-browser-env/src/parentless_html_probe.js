(async () => {
  'use strict';
  const rows=[];
  for(const name of ['beforeHTML','beforeHTMLUnsafe']) {
    const el=document.createElement('div');el.innerHTML='<i>kept</i>';
    try { rows.push([name,el[name]('<b>new</b>')??null,el.parentNode,el.innerHTML]); }
    catch(e) { rows.push([name,e.name,el.parentNode,el.innerHTML]); }
  }
  const root=document.createElement('section');root.innerHTML='<i id=a></i><b id=b></b>';
  document.body.append(root);
  const iterator=document.createNodeIterator(root);iterator.nextNode();iterator.nextNode();
  root.remove();
  rows.push(['iterator detached root',iterator.referenceNode.id,iterator.nextNode()?.id,iterator.previousNode()?.id,root.parentNode===null]);
  return JSON.stringify(rows);
})();
