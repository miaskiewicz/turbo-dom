function probe(document){
 const old='012345',out=[];
 for(const tag of ['input','textarea'])for(let a=0;a<=old.length;a++)for(let end=a;end<=old.length;end++)for(const text of ['','X','YZ','012']){
  const el=document.createElement(tag);el.value=old;const ranges=[];
  for(let start=0;start<=old.length;start++)for(let stop=start;stop<=old.length;stop++)ranges.push(el.createValueRange(start,stop));
  el.setRangeText(text,a,end);out.push([tag,a,end,text,el.value,ranges.map(r=>[r.startOffset,r.endOffset])]);
 }
 return out;
}
