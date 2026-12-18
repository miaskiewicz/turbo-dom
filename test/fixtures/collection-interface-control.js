(w) => {
  const doc=w.document, parent=doc.createElement('div'), first=doc.createElement('span');
  first.id='first';parent.append(first);doc.body.append(parent);
  const html=parent.getElementsByTagName('span'),live=parent.childNodes;
  const fail=fn=>{try{return fn()}catch(error){return error.name}};
  const descriptor=(proto,key)=>{const d=Object.getOwnPropertyDescriptor(proto,key);return [d.enumerable,d.configurable,typeof d.get,typeof d.value]};
  const before=[[typeof w.NodeList,w.NodeList.length,typeof w.HTMLCollection,w.HTMLCollection.length],[Object.prototype.toString.call(html),Object.prototype.toString.call(live)],[html instanceof w.HTMLCollection,html instanceof w.NodeList,live instanceof w.NodeList],[html.item===w.HTMLCollection.prototype.item,html.namedItem===w.HTMLCollection.prototype.namedItem,live.item===w.NodeList.prototype.item],[descriptor(w.NodeList.prototype,'length'),descriptor(w.HTMLCollection.prototype,'length'),descriptor(w.NodeList.prototype,'item')],[w.NodeList.prototype.forEach===Array.prototype.forEach,w.HTMLCollection.prototype[Symbol.iterator]===Array.prototype.values],[fail(()=>new w.NodeList()),fail(()=>new w.HTMLCollection()),fail(()=>w.NodeList.prototype.item.call({},0)),fail(()=>w.HTMLCollection.prototype.item.call({},0))],[Object.hasOwn(live,'length'),live.item(99),html.namedItem('first')===first],[Object.getOwnPropertyNames(w.NodeList.prototype),Object.getOwnPropertyNames(w.HTMLCollection.prototype),Object.getOwnPropertyDescriptor(w.NodeList,'prototype').writable]];
  const second=doc.createElement('span');second.id='second';parent.append(second);
  const changed=[live.length,html.length,html.namedItem({toString(){const third=doc.createElement('span');third.id='third';parent.append(third);return 'third'}})?.id];
  parent.remove();return [before,changed];
}
