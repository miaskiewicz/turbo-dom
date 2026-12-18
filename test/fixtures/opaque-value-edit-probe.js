function probe(document){
 const ranges=[[0,0],[1,1],[2,5],[3,7],[8,10],[10,10]],edits=[[0,0,'X'],[2,2,''],[2,5,'XY'],[0,10,'xy'],[10,10,'W'],[1,8,''],[3,3,'ab'],[4,6,'XYZ']];const out=[];
 for(const [start,end,text] of edits){const input=document.createElement('input');input.value='0123456789';const rows=ranges.map(([a,b])=>input.createValueRange(a,b));input.setRangeText(text,start,end);out.push([start,end,text,input.value,rows.map(r=>[r.startOffset,r.endOffset,r.collapsed])]);}
 const input=document.createElement('input');input.value='abcdef';const r=input.createValueRange(2,5);input.value='abcdef';out.push(['same',r.startOffset,r.endOffset]);input.value='xyz';out.push(['full',r.startOffset,r.endOffset]);r.disconnect();r.disconnect();out.push(['disconnect',r.startOffset,r.endOffset,r.collapsed]);return out;
}
