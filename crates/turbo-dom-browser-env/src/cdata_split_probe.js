(() => {
      const doc = document.implementation.createDocument(null, 'root');
      const root = doc.documentElement;
      const original = doc.createCDATASection('A\ud83d\ude00B');
      root.appendChild(original);
      const observer = new MutationObserver(() => {});
      observer.observe(original, {characterData:true, characterDataOldValue:true});
      observer.observe(root, {childList:true});
      const tail = original.splitText(2), records = observer.takeRecords();
      const detached = doc.createCDATASection('\ud800B');
      const detachedTail = detached.splitText(0);
      const units = s => Array.from({length:s.length}, (_,i) => s.charCodeAt(i));
      return {types:[original.nodeType,tail.nodeType,detachedTail.nodeType],
        brands:[tail instanceof CDATASection, detachedTail instanceof CDATASection],
        head:units(original.data),tail:units(tail.data),detached:units(detachedTail.data),
        parents:[tail.parentNode===root,detachedTail.parentNode===null],
        records:records.map(r=>({type:r.type,old:r.oldValue===null?null:units(r.oldValue),added:r.addedNodes.length}))};
    })()
