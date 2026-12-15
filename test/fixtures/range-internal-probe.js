function probe(document, Range, getSelection) {
 const host=document.createElement('div'),text=document.createTextNode('abc');host.append(text);document.body.append(host);
 const range=document.createRange();range.setStart(text,0);range.setEnd(text,2);let calls=0;
 Object.defineProperty(range,'collapsed',{get(){calls++;throw Error('guest collapsed')}});
 for(const name of ['__extract','__extractSpan','__contains','__collapsePoint','collapse','comparePoint']) Object.defineProperty(range,name,{value(){calls++;throw Error('guest method')},configurable:true});
 let cloned=range.cloneContents().textContent;const selection=getSelection();selection.removeAllRanges();selection.addRange(range);let selected=[selection.isCollapsed,selection.type];let contained=range.isPointInRange(text,1);range.deleteContents();let remain=text.data;selection.removeAllRanges();host.remove();return {cloned,selected,contained,remain,calls};
}
