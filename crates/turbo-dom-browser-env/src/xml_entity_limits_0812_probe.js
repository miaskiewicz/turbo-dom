(() => {
  const rows=[];
  for(const [name,chunk,count,site]of [['small-text',32,2,'text'],['bounded-text',1000,900,'text'],['large-text',100000,30,'text'],['small-attribute',32,2,'attribute'],['large-attribute',100000,30,'attribute'],['large-default',100000,30,'default']]){
    const value='a'.repeat(chunk),references='&e;'.repeat(count),entity='<!ENTITY e "'+value+'">';
    const declarations=site==='default'?entity+'<!ATTLIST r a CDATA "'+references+'">':entity;
    const body=site==='attribute'?'<r a="'+references+'"/>':site==='default'?'<r/>':'<r>'+references+'</r>';
    const source='<!DOCTYPE r ['+declarations+']>'+body;
    const doc=new DOMParser().parseFromString(source,'application/xml'),root=doc.documentElement,error=doc.getElementsByTagName('parsererror').length>0;
    rows.push({name,sourceUnits:source.length,expectedUnits:chunk*count,root:root.localName,error,valueUnits:error?null:(site==='text'?root.textContent:root.getAttribute('a')).length,entityTooBig:error&&doc.documentElement.textContent.includes('Entity too big')});
  }
  return JSON.stringify(rows);
})()
