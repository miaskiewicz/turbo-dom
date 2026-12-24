(() => {
  const rows=[],key='__named0812';
  const first=document.createElement('iframe');first.name=key;document.body.append(first);
  const a=first.contentWindow;
  rows.push(['attached',a!==null&&window[key]===a]);
  first.name=key+'Renamed';
  rows.push(['renamed',window[key]===undefined&&window[key+'Renamed']===first.contentWindow]);
  const id=document.createElement('div');id.id=key+'Renamed';document.body.append(id);
  rows.push(['frame before id',window[key+'Renamed']===first.contentWindow]);
  first.name='';rows.push(['empty name keeps id',window[key+'Renamed']===id]);
  first.name=key;const second=document.createElement('iframe');second.name=key;document.body.append(second);
  rows.push(['duplicate first',window[key]===first.contentWindow]);
  document.body.insertBefore(second,first);rows.push(['duplicate reordered',window[key]===second.contentWindow]);
  second.remove();rows.push(['duplicate removed',window[key]===first.contentWindow]);
  first.remove();rows.push(['removed',window[key]===undefined]);
  document.body.append(first);rows.push(['reinserted',window[key]===first.contentWindow]);
  const current=first.contentWindow,fake={};
  Object.defineProperty(first,'contentWindow',{configurable:true,value:fake});
  Object.defineProperty(first,'name',{configurable:true,get(){throw Error('guest name getter')}});
  window.frameWindowForElement=()=>fake;
  rows.push(['private provider',window[key]===current]);
  delete first.name;delete first.contentWindow;delete window.frameWindowForElement;
  Object.defineProperty(window,key,{configurable:true,value:fake});rows.push(['own shadow',window[key]===fake]);
  delete window[key];rows.push(['own shadow removed',window[key]===first.contentWindow]);
  first.remove();id.remove();return JSON.stringify(rows);
})()
