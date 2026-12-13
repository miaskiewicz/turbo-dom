(() => {
 const ns='http://www.w3.org/2000/svg', root=document.createElementNS(ns,'svg');
 root.setAttribute('viewBox','0 0 400 100');
 const result={};
 for (const tag of ['circle','ellipse']) {
  const element=document.createElementNS(ns,tag);element.setAttribute('cx','50%');element.setAttribute('cy','50%');root.append(element);
  result[tag]=()=>[element.cx.baseVal.value,element.cy.baseVal.value];
 }
 document.body.append(root);
 const out={circle:result.circle(),ellipse:result.ellipse()};root.remove();return JSON.stringify(out);
})()
