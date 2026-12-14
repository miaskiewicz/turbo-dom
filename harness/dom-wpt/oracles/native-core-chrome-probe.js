// Chrome controls for crates/turbo-dom/examples/dom_native_conformance.rs.
// This collects independent browser observations. It does not execute WPT.
(() => {
  const doc = html => new DOMParser().parseFromString(html, 'text/html');
  const ids = nodes => Array.from(nodes, n => n.id || '');
  const units = s => Array.from({length:s.length}, (_,i) => s.charCodeAt(i));
  const cases = {
    'dom-characterdata-boundaries': () => {const t=doc('<main></main>').createTextNode('A😀B');return {empty_at_start:units(t.substringData(0,0)),empty_at_end:units(t.substringData(4,4294967295)),tail_clamped:units(t.substringData(2,4294967295)),single_surrogate:units(t.substringData(1,1)),unchanged:units(t.data)};},
    'dom-characterdata-split-edges': () => {const d=doc('<main><i></i></main>'),root=d.querySelector('main'),marker=d.querySelector('i'),attached=d.createTextNode('A😀');root.insertBefore(attached,marker);const attachedTail=attached.splitText(3),detached=d.createTextNode('\ud800B'),detachedTail=detached.splitText(0);return {attached_head:units(attached.data),attached_tail:units(attachedTail.data),attached_order:attached.nextSibling===attachedTail&&attachedTail.nextSibling===marker,attached_parent:attachedTail.parentNode===root,detached_head:units(detached.data),detached_tail:units(detachedTail.data),detached_parents:[detached.parentNode===null,detachedTail.parentNode===null]};},
    'dom-characterdata-replace-edges': () => {const t=doc('<main></main>').createTextNode('A😀B');t.replaceData(0,0,'\ud800');const prefix=units(t.data);t.replaceData(5,0,'\udc00');const appended=units(t.data);t.replaceData(2,4294967295,'X');return {prefix,appended,clamped_replacement:units(t.data)};},
    'dom-detached-subtree': () => {const d=doc('<main><section id=a><em id=b></em></section><p id=c></p></main>'),root=d.querySelector('main'),a=d.getElementById('a'),b=d.getElementById('b'),c=d.getElementById('c');root.removeChild(a);const detached=a.parentNode===null&&b.parentNode===a&&a.childNodes.length===1&&a.firstChild===b,lookup_absent=d.getElementById('a')===null&&d.getElementById('b')===null;root.insertBefore(a,c);return {detached,lookup_absent,restored:[a.parentNode===root,b.parentNode===a],order:ids(root.children)};},
    'dom-empty-fragment-insert': () => {const d=doc('<main><i id=a></i><b id=b></b></main>'),root=d.querySelector('main'),a=d.getElementById('a'),b=d.getElementById('b'),frag=d.createDocumentFragment();root.insertBefore(frag,b);return {order:ids(root.children),fragment_empty:!frag.hasChildNodes(),fragment_detached:frag.parentNode===null,neighbors:[a.nextSibling===b,b.previousSibling===a]};},
    'dom-fragment-transfer': () => {const d=doc('<main><i id=a></i></main><aside><b id=b></b></aside><footer id=dest></footer>'),left=d.querySelector('main'),right=d.querySelector('aside'),dest=d.getElementById('dest'),a=d.getElementById('a'),b=d.getElementById('b'),frag=d.createDocumentFragment();frag.append(b,a);const before=ids(frag.children);dest.append(frag);return {before,after:ids(dest.children),sources_empty:[!left.hasChildNodes(),!right.hasChildNodes()],parents:[a.parentNode===dest,b.parentNode===dest],fragment_empty:!frag.hasChildNodes()};},
    'dom-replace-children-empty': () => {const d=doc('<main><i id=a></i><b id=b></b></main>'),root=d.querySelector('main'),a=d.getElementById('a'),b=d.getElementById('b');root.replaceChildren();return {empty:!root.hasChildNodes(),detached:[a.parentNode===null,b.parentNode===null],lookups_absent:[d.getElementById('a')===null,d.getElementById('b')===null]};},
    'dom-text-content-empty': () => {const d=doc('<main><i id=a>text</i><b id=b></b></main>'),root=d.querySelector('main'),a=d.getElementById('a'),b=d.getElementById('b');root.textContent='';return {empty:!root.hasChildNodes(),text:root.textContent,detached:[a.parentNode===null,b.parentNode===null]};},
    'dom-node-move': () => {
      const d=doc('<main><i id=a></i><b id=b></b><u id=c></u></main><aside id=target></aside>'), main=d.querySelector('main'),target=d.querySelector('aside'),a=d.getElementById('a'),b=d.getElementById('b'),c=d.getElementById('c');
      main.insertBefore(b,b);const self_before=ids(main.children);target.appendChild(b);
      return {self_before,left:ids(main.children),right:ids(target.children),identity:d.getElementById('b')===b,parent:b.parentNode===target,siblings:[c.previousSibling===a,a.nextSibling===c]};
    },
    'dom-fragment-insert': () => {
      const d=doc('<main><span id=end></span></main>'),root=d.querySelector('main'),end=d.getElementById('end'),f=d.createDocumentFragment(),a=d.createElement('i'),b=d.createElement('b');a.id='a';b.id='b';f.append(a,b);root.insertBefore(f,end);
      return {order:ids(root.children),drained:!f.hasChildNodes(),parents:[a.parentNode===root,b.parentNode===root],fragment_parent:f.parentNode===null};
    },
    'dom-selectors-after-mutation': () => {
      const d=doc('<main><div id=a class=x></div><div id=b></div><div id=c class=x></div></main>'),root=d.querySelector('main'),a=d.getElementById('a'),b=d.getElementById('b'),c=d.getElementById('c'),original=ids(d.querySelectorAll('.x'));b.setAttribute('class','x');a.removeAttribute('class');root.insertBefore(c,b);const changed=ids(d.querySelectorAll('.x')),first=ids(d.querySelectorAll('main > div:first-child'));root.removeChild(c);
      return {original,changed,first,detached:c.parentNode===null,after_removal:ids(d.querySelectorAll('.x'))};
    },
    'dom-namespaced-attributes': () => {
      const d=doc('<svg></svg>'),e=d.querySelector('svg');e.setAttributeNS('urn:a','p:flag','one');e.setAttributeNS('urn:b','q:flag','two');e.setAttributeNS(null,'flag','plain');const before=[e.getAttributeNS('urn:a','flag'),e.getAttributeNS('urn:b','flag'),e.getAttributeNS(null,'flag')];e.setAttributeNS('urn:a','r:flag','new');e.removeAttributeNS('urn:b','flag');return {before,after:[e.getAttributeNS('urn:a','flag'),e.getAttributeNS('urn:b','flag'),e.getAttributeNS(null,'flag')],count:e.attributes.length};
    },
    'dom-characterdata-utf16': () => {
      const d=doc('<main></main>'),root=d.querySelector('main'),text=d.createTextNode('A😀B');root.append(text);const middle=units(text.substringData(1,2)),tail=text.splitText(2),left=units(text.data),right=units(tail.data);tail.replaceData(0,1,'x');return {middle,left,right,replacement:units(tail.data),adjacent:text.nextSibling===tail};
    },
    'html-fragment-serialization': () => {
      const d=doc('<div id=root></div>'),root=d.getElementById('root'),el=d.createElement('span');el.setAttribute('title','a"&\u00a0');el.append(d.createTextNode('<&>\u00a0'));root.append(el);return {inner:root.innerHTML,outer:el.outerHTML};
    },
    'html-contextual-innerhtml': () => {
      const d=doc('<table><tbody id=x></tbody></table><select id=s></select>'),table=d.getElementById('x'),select=d.getElementById('s');table.innerHTML='<tr><td>A</td></tr>';select.innerHTML='<option>One</option><option>Two</option>';return {table:table.innerHTML,select:select.innerHTML,cell:d.querySelector('td')?.textContent ?? null};
    },
    'dom-selector-errors': () => {const d=doc('<main><p id=a></p></main>');let invalid=false;try{d.querySelectorAll('[')}catch(e){invalid=e.name==='SyntaxError'}return {match:d.querySelectorAll('main > p#a').length,invalid,missing:d.querySelector('#missing')===null};},
    'dom-cycle-detach': () => {
      const d=doc('<main><div id=a><span id=b></span></div></main>'),root=d.querySelector('main'),a=d.getElementById('a'),b=d.getElementById('b');try{b.appendChild(a)}catch(e){if(e.name!=='HierarchyRequestError')throw e}const cycle_rejected=a.parentNode===root&&b.parentNode===a;root.removeChild(a);const detached=a.parentNode===null&&b.parentNode===a;root.appendChild(a);return {cycle_rejected,detached,identity:d.getElementById('b')===b,restored:a.parentNode===root};
    },
    'dom-replace-children': () => {const d=doc('<main><i id=a></i><b id=b></b><u id=c></u></main>'),root=d.querySelector('main'),a=d.getElementById('a'),b=d.getElementById('b'),c=d.getElementById('c');root.replaceChildren(c,a);return {order:ids(root.children),removed:b.parentNode===null,same:[a.parentNode===root,c.parentNode===root]};},
    'dom-attr-ownership-errors': () => {
      const d=doc('<div id=a></div><div id=b></div>'),a=d.getElementById('a'),b=d.getElementById('b'),attr=d.createAttribute('title');attr.value='one';a.setAttributeNode(attr);const attached=attr.ownerElement===a;let in_use=null,wrong_remove=null;try{b.setAttributeNode(attr)}catch(e){in_use=e.name}try{b.removeAttributeNode(attr)}catch(e){wrong_remove=e.name}a.removeAttributeNode(attr);const detached=attr.ownerElement===null;b.setAttributeNode(attr);return {attached,in_use,wrong_remove,detached,new_owner:attr.ownerElement===b,value:b.getAttribute('title')};
    },
    'dom-attr-node-identity': () => {const d=doc('<div id=x title=old></div>'),el=d.getElementById('x'),attr=el.getAttributeNode('title');el.setAttribute('title','new');const same=el.getAttributeNode('title')===attr,value=attr.value;el.removeAttribute('title');return {same,value,detached:attr.ownerElement===null,removed:el.getAttribute('title')===null};},
    'dom-lone-surrogate-data': () => {const d=doc('<main></main>'),root=d.querySelector('main'),node=d.createTextNode('\ud800A\udc00');root.append(node);node.replaceData(1,1,'BC');const before=units(node.data),split=node.splitText(1);return {before,head:units(node.data),tail:units(split.data),content:units(root.textContent)};},
    'dom-selector-structural': () => {const d=doc('<main><p id=a class=x></p><span id=b></span><p id=c class=x></p><p id=d></p></main>'),root=d.querySelector('main'),c=d.getElementById('c'),before=ids(d.querySelectorAll('p:nth-of-type(2)')),not=ids(d.querySelectorAll('p:not(.x)'));root.insertBefore(c,root.firstChild);return {before,not,after:ids(d.querySelectorAll('p:nth-of-type(2)')),closest:c.closest('main')===root};},
    'dom-element-namespace': () => {const d=doc('<main></main>'),parent=d.querySelector('main'),svg=d.createElementNS('http://www.w3.org/2000/svg','svg'),circle=d.createElementNS('http://www.w3.org/2000/svg','circle');svg.append(circle);parent.append(svg);return {svg_ns:svg.namespaceURI,circle_ns:circle.namespaceURI,circle_name:circle.localName,parent:circle.parentNode===svg};},
    'html-table-tree-builder': () => {const d=doc('<!doctype html><table><tr><td>one<td>two</table>'),table=d.querySelector('table');return {inner:table.innerHTML,cells:Array.from(d.querySelectorAll('td'),x=>x.textContent)};},
    'html-raw-and-void': () => {const d=doc('<div id=x><br><script></script></div>'),root=d.getElementById('x'),script=d.querySelector('script'),comment=d.createComment('note');script.append(d.createTextNode('a<b&&c>d'));root.append(comment);return {inner:root.innerHTML,comment:comment.nodeValue};},
    'dom-mutation-record-order': () => {
      const d=doc('<main><i id=a></i><b id=b></b><u id=c></u></main><aside></aside>'),source=d.querySelector('main'),dest=d.querySelector('aside'),a=d.getElementById('a'),b=d.getElementById('b'),c=d.getElementById('c'),observer=new MutationObserver(()=>{});observer.observe(source,{childList:true});observer.observe(dest,{childList:true});dest.appendChild(b);const events=observer.takeRecords();return {count:events.length,remove_target:events[0].target===source,removed:events[0].removedNodes.length===1&&events[0].removedNodes[0]===b,previous:events[0].previousSibling===a,next:events[0].nextSibling===c,insert_target:events[1].target===dest,added:events[1].addedNodes.length===1&&events[1].addedNodes[0]===b};
    },
    'dom-insertion-matrix': () => {
      const failures=[];for(let first=0;first<4;first++)for(let second=0;second<4;second++)for(let third=0;third<4;third++) {const d=doc('<main><i id=a></i><i id=b></i><i id=c></i><i id=d></i></main>'),parent=d.querySelector('main'),handles=['a','b','c','d'].map(x=>d.getElementById(x)),expected=[0,1,2,3];[first,second,third].forEach((moving,step)=>{const anchor=(first+second+third+step)%4;parent.insertBefore(handles[moving],handles[anchor]);if(moving!==anchor){expected.splice(expected.indexOf(moving),1);expected.splice(expected.indexOf(anchor),0,moving)}});const want=expected.map(i=>['a','b','c','d'][i]),actual=ids(parent.children);if(JSON.stringify(actual)!==JSON.stringify(want)||handles.some(h=>h.parentNode!==parent))failures.push({moves:[first,second,third],expected:want,actual});}return {sequences:64,failures};
    },
    'html-escaping-matrix': () => {
      const examples=[['','',''],['&','&amp;','&amp;'],['<','&lt;','&lt;'],['>','&gt;','&gt;'],['"','"','&quot;'],['\u00a0','&nbsp;','&nbsp;'],['a b','a b','a b'],['&<>','&amp;&lt;&gt;','&amp;&lt;&gt;'],['🦀','🦀','🦀'],['\n','\n','\n']],failures=[];for(const [input,text,attr] of examples){const d=doc('<div></div>'),root=d.querySelector('div'),span=d.createElement('span');span.setAttribute('title',input);span.append(d.createTextNode(input));root.append(span);const actual=root.innerHTML,expected=`<span title="${attr}">${text}</span>`;if(actual!==expected)failures.push({input,expected,actual})}return {values:examples.length,failures};
    },
  };
  const results=[];
  for(const [id,run] of Object.entries(cases)) {
    if(globalThis.__nativeOracleOne && id!=='dom-node-move') continue;
    try{results.push({id,status:'ok',actual:run()})}catch(e){results.push({id,status:'error',error:{name:e.name,message:e.message}})}
  }
  document.body.textContent=btoa(unescape(encodeURIComponent(JSON.stringify(results))));
})();
