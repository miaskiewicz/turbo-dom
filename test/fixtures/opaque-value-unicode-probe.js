function probe(document){
 const cases=[['input','text','ab😀cd',2,4,'X'],['input','text','abc',1,2,'\r\nX'],['textarea',null,'abc',1,2,'\r\nX'],['input','url','abc',1,2,'  x  '],['input','url','abc',0,3,'  x  ']];const out=[];
 for(const [tag,type,old,start,end,text] of cases){const el=document.createElement(tag);if(type)el.type=type;el.value=old;const ranges=[];for(let a=0;a<=old.length;a++)for(let b=a;b<=old.length;b++)ranges.push(el.createValueRange(a,b));el.setRangeText(text,start,end);out.push([tag,type,old,start,end,el.value,ranges.map(r=>[r.startOffset,r.endOffset])]);}return out;
}
