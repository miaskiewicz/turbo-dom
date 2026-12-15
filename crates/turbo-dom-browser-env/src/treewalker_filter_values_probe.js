(() => {
  const values = [false, 0, 4, 65535, 65539, true, null, NaN, -65535, undefined];
  return values.map(value => {
    const root=document.createElement('div'),branch=document.createElement('section'),leaf=document.createElement('b'),end=document.createElement('i');
    root.append(branch,end);branch.append(leaf);
    const filter=node=>node===branch ? value : NodeFilter.FILTER_ACCEPT;
    const w=document.createTreeWalker(root,NodeFilter.SHOW_ALL,filter);
    const identify=node=>node===null?null:node===root?'root':node===branch?'branch':node===leaf?'leaf':'end';
    const first=identify(w.firstChild());w.currentNode=root;const next=identify(w.nextNode());
    w.currentNode=end;const previous=identify(w.previousNode());
    const it=document.createNodeIterator(root,NodeFilter.SHOW_ALL,filter);let iter=[],n;while((n=it.nextNode()))iter.push(identify(n));
    return {first,next,previous,iter};
  });
})()
