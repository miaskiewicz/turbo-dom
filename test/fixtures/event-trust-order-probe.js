function probe(window) {
 const {document,Event,CustomEvent,MouseEvent,EventTarget}=window;
 const own=e=>Object.getOwnPropertyDescriptor(e,'isTrusted');
 const first=new Event('x'),getter=own(first).get,custom=new CustomEvent('x'),mouse=new MouseEvent('x',{isTrusted:true});
 let bad;try{getter.call({})}catch(e){bad=e.name}
 const target=[];for(const item of [new EventTarget(),document.createElement('i'),window]){const rows=[];item.addEventListener('x',()=>rows.push('bubble'));item.addEventListener('x',()=>rows.push('capture'),true);item.dispatchEvent(new Event('x'));target.push(rows)}
 const root=document.createElement('section'),host=document.createElement('div');root.append(host);document.body.append(root);const shadow=host.attachShadow({mode:'closed'}),p=document.createElement('p'),span=document.createElement('span');shadow.append(p);p.append(span);
 const nodes=[root,host,shadow,p,span],order=[];for(const node of nodes){node.addEventListener('t',()=>order.push('bubble '+node.nodeName));node.addEventListener('t',()=>order.push('capture '+node.nodeName),true)}span.dispatchEvent(new CustomEvent('t',{bubbles:true,composed:true}));
 let stopped=[];span.addEventListener('s',()=>stopped.push('bubble'));span.addEventListener('s',e=>{stopped.push('capture');e.stopPropagation()},true);span.dispatchEvent(new Event('s'));
 root.remove();return {descriptor:[typeof getter,own(first).enumerable,own(first).configurable,typeof own(first).set],sameEvent:getter===own(new Event('y')).get,otherClass:getter===own(custom).get,mouseClass:own(mouse).get===own(new MouseEvent('y')).get,values:[first.isTrusted,mouse.isTrusted,getter.call(mouse)],bad,target,order,stopped};
}
