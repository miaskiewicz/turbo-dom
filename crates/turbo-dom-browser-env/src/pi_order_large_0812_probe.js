(() => {
  const rows=[];
  for(const count of [65536,131072,262144]) {
    const data=Array.from({length:count},(_,i)=>`a${i}="${i}"`).join(' ');
    const pi=document.createProcessingInstruction('p',data);
    const names=pi.getAttributeNames();
    rows.push({count,route:'initial',names});
    const clone=pi.cloneNode();
    rows.push({count,route:'clone',names:clone.getAttributeNames()});
  }
  return JSON.stringify(rows);
})()
