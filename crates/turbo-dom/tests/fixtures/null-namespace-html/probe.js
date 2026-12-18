(() => {
 const root = document.createElement('main'); document.body.append(root);
 const nodes = ['HIDDEN', 'hidden'].map((value, i) => {const node = document.createElementNS(null, 'input'); node.setAttribute('id', i ? 'null-lower' : 'null-upper'); node.setAttribute('type', value); node.setAttribute('data-eq', i ? 'abc' : 'AbC'); root.append(node); return node;});
 const cases = ['[type=hidden]', '[TYPE=hidden]', '[type=HIDDEN]', '[TYPE=HIDDEN]', '[type=hidden i]', '[TYPE=hidden i]', '[data-eq=abc]', '[DATA-EQ=abc]', '[data-eq=abc i]', '[DATA-EQ=abc i]'].map(selector => ({selector, selectorUnits: Array.from(selector, x=>x.charCodeAt(0)), all: {value:Array.from(root.querySelectorAll(selector), x=>x.id)}, matches: nodes.map(node=>({id:node.id,result:{value:node.matches(selector)}}))}));
 return {fixtureHtml: root.outerHTML, documentContentType: document.contentType, namespace: nodes[0].namespaceURI, cases, xmlCases:[]};
})()
