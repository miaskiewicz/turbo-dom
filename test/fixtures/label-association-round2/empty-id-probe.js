(() => {
  const rows=[];
  for(const id of ['', ' ', 'x']) {
    const group=document.createElement('div'), label=document.createElement('label'), input=document.createElement('input');
    input.setAttribute('id',id);label.setAttribute('for',id);label.append(input);group.append(label);document.body.append(group);
    rows.push({id,control:label.control===input,labels:input.labels.length});group.remove();
  }
  return rows;
})()
