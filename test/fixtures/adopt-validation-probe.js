function probe(document) {
 const doc = document.implementation.createHTMLDocument('x'), host = document.createElement('div'), shadow = host.attachShadow({mode:'closed'});
 const adopt = Document.prototype.adoptNode, out = [];
 for (const [receiver,args] of [[doc,[]],[{},[doc]],[doc,[null]],[doc,[{}]],[doc,[document]],[doc,[doc]],[doc,[shadow]]]) {
  try { adopt.apply(receiver,args); out.push('ok'); } catch (e) { out.push(e.name); }
 }
 const fake = document.createDocumentFragment(); fake.__isShadowRoot = true;
 try { out.push(adopt.call(doc,fake) === fake); } catch (e) { out.push(e.name); }
 return out;
}
