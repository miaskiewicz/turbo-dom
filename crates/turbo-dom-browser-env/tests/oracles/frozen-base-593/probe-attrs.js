(() => {
  const rows=[];
  function reset() {
    history.replaceState(null,'','https://example.com/start/list');
    document.head.innerHTML='<base id="b" href="assets/"><base id="c" href="other/">';
    document.body.innerHTML='<a href="edit"></a>';
    history.replaceState(null,'','https://example.com/new/list');
  }
  function state(label,attr) {
    rows.push({label,base:document.baseURI,anchor:document.querySelector('a').href,raw:document.getElementById('b').getAttribute('href'),value:attr?.value ?? null});
  }
  for(const [label,read] of [
    ['getAttributeNode', b=>b.getAttributeNode('href')],
    ['getNamedItem',b=>b.attributes.getNamedItem('href')],
    ['item',b=>b.attributes.item(1)],
    ['index',b=>b.attributes[1]],
    ['iterator',b=>[...b.attributes][1]],
  ]) { reset(); const attr=read(document.getElementById('b'));attr.value='assets/';state(label,attr); }
  reset();let base=document.getElementById('b');let attr=base.getAttributeNode('href');base.removeAttribute('href');history.replaceState(null,'','https://example.com/final/list');attr.value='detached/';state('removed Attr stays detached',attr);
  reset();base=document.getElementById('b');attr=base.getAttributeNode('href');base.removeAttribute('href');base.href='new/';history.replaceState(null,'','https://example.com/final/list');attr.value='detached/';state('replaced Attr does not update new attribute',attr);
  reset();base=document.getElementById('b');attr=base.getAttributeNode('href');attr.value={toString(){base.removeAttribute('href');base.href='replacement/';return 'converted/';}};state('conversion replaces attribute first',attr);
  reset();base=document.getElementById('b');attr=base.getAttributeNode('href');attr.value={toString(){base.remove();return 'converted/';}};document.head.appendChild(base);state('conversion detaches base before value write',attr);
  reset();base=document.getElementById('b');attr=base.getAttributeNode('href');const foreign=document.implementation.createHTMLDocument('');foreign.adoptNode(base);attr.value='adopted/';document.head.appendChild(base);state('adopted base Attr writes follow owner',attr);
  reset();attr=document.getElementById('c').attributes.getNamedItem('href');attr.value='changed/';state('inactive NamedNodeMap write refreshes first',attr);
  reset();base=document.getElementById('b');attr=base.getAttributeNode('href');const replacement=document.createAttribute('href');replacement.value='replacement/';base.setAttributeNode(replacement);history.replaceState(null,'','https://example.com/final/list');attr.value='detached/';state('setAttributeNode replacement detaches old Attr',attr);
  for(const raw of ['',' ','\t\n',' #','?','data:text/plain,x','javascript:1']) {
    reset();base=document.getElementById('b');base.href=raw;history.replaceState(null,'','https://example.com/final/list');state('whitespace and empty '+JSON.stringify(raw));
  }
  return rows;
})()
