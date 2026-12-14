(async () => {
  const out = [];
  {
    const parent = document.createElement('div'), child = document.createElement('div');
    parent.appendChild(child);
    const observer = new MutationObserver(() => {});
    observer.observe(parent, {subtree:true, attributes:true, attributeOldValue:true});
    child.remove(); child.setAttribute('data-a', 'one');
    out.push(['transient', ...observer.takeRecords().map(r => [r.type, r.attributeName, r.oldValue])]);
    await Promise.resolve();
    child.setAttribute('data-a', 'two');
    out.push(['expired', observer.takeRecords().length]); observer.disconnect();
  }
  {
    const parent = document.createElement('div'), child = document.createElement('div');
    parent.appendChild(child);
    const observer = new MutationObserver(() => {});
    observer.observe(parent, {subtree:true, attributes:true});
    observer.observe(child, {attributes:true, attributeOldValue:true});
    child.setAttribute('x', 'one'); observer.takeRecords(); child.setAttribute('x', 'two');
    out.push(['overlap', ...observer.takeRecords().map(r => [r.attributeName, r.oldValue])]); observer.disconnect();
  }
  {
    const target=document.createElement('div'), order=[];
    const observer=new MutationObserver(()=>order.push('observer'));
    observer.observe(target,{attributes:true,subtree:true});
    target.append('text');
    Promise.resolve().then(()=>order.push('promise'));
    target.setAttribute('x','1');
    await Promise.resolve(); await Promise.resolve();
    out.push(['insertion-order',...order]);observer.disconnect();
  }
  {
    const firstTarget=document.createElement('div'), secondTarget=document.createElement('div'), order=[];
    const first=new MutationObserver(records=>{order.push(['first',records.length]);secondTarget.setAttribute('again','1')});
    const second=new MutationObserver(records=>order.push(['second',records.length]));
    first.observe(firstTarget,{attributes:true}); second.observe(secondTarget,{attributes:true});
    secondTarget.setAttribute('x','1'); firstTarget.setAttribute('x','1');
    await Promise.resolve(); await Promise.resolve();
    out.push(['order',...order]); first.disconnect(); second.disconnect();
  }
  {
    const parent=document.createElement('div'), child=document.createElement('div');parent.appendChild(child);
    const observer=new MutationObserver(()=>{});observer.observe(parent,{subtree:true,childList:true,attributes:true});
    child.remove();const other=document.implementation.createHTMLDocument('other');other.adoptNode(child);child.setAttribute('moved','1');
    out.push(['adoption',...observer.takeRecords().map(r=>[r.type,r.attributeName])]);
    observer.observe(parent,{subtree:true,childList:true,attributes:true});child.setAttribute('after','1');
    out.push(['reobserve',observer.takeRecords().length]);observer.disconnect();
  }
  {
    const node=document.createElement('div'),order=[];
    const first=new MutationObserver(()=>order.push('first')),second=new MutationObserver(()=>order.push('second'));
    Object.defineProperty(first,'__id',{get(){throw Error('guest id accessed')}});
    second.__id=-1;first.observe(node,{attributes:true});second.observe(node,{attributes:true});
    node.setAttribute('x','1');await Promise.resolve();out.push(['private-order',...order]);first.disconnect();second.disconnect();
  }
  {
    const other=document.implementation.createHTMLDocument('other'), node=document.createElement('div');
    const observer=new MutationObserver(()=>{});observer.observe(node,{attributes:true});other.adoptNode(node);node.setAttribute('after','1');
    out.push(['direct-adoption',...observer.takeRecords().map(r=>[r.type,r.attributeName])]);observer.disconnect();
  }
  {
    const other=document.implementation.createHTMLDocument('other'),host=document.createElement('div');
    const shadow=host.attachShadow({mode:'open'}), nested=document.createElement('div');shadow.appendChild(nested);
    const inner=nested.attachShadow({mode:'closed'}), target=document.createElement('span');inner.appendChild(target);
    const observer=new MutationObserver(()=>{});observer.observe(nested,{attributes:true});observer.observe(target,{attributes:true});
    other.adoptNode(host);nested.setAttribute('a','1');target.setAttribute('b','2');
    out.push(['shadow-adoption',...observer.takeRecords().map(r=>[r.type,r.attributeName])]);observer.disconnect();
  }
  return JSON.stringify(out);
})();
