async function removeAllFocusOnce(name) {
 const destination=document.createElement('div'),first=document.createElement('input'),second=document.createElement('input');
 destination.tabIndex=0;document.body.append(destination);destination.append(first,second);
 const label=node=>node===first?'first':node===second?'second':node===destination?'destination':node===document.body?'body':null;
 const events=[];
 for(const node of [first,second,destination])for(const type of ['blur','focusout','focus','focusin'])node.addEventListener(type,event=>{if(event.target===node)events.push([label(node),type,label(document.activeElement)]);});
 if(name==='refocus-later-sibling')first.addEventListener('blur',()=>second.focus());
 if(name==='destination-self-focused')destination.focus();else first.focus();
 events.length=0;
 destination.replaceChildren();
 const result={name,events:[...events],active:label(document.activeElement),firstConnected:first.isConnected,secondConnected:second.isConnected,children:destination.childNodes.length};
 const recovery=document.createElement('input');document.body.append(recovery);recovery.focus();result.recovery=document.activeElement===recovery;
 return result;
}
