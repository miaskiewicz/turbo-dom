(() => {
  const rows = [];
  const host = document.createElement('div'); document.body.append(host);
  const shadow = host.attachShadow({mode:'closed'});
  shadow.innerHTML = '<label for=x id=l></label><input id=x type=checkbox>';
  const label = shadow.querySelector('label'), input = shadow.querySelector('input');
  const take = name => rows.push({name,control:label.control?.id??null,labels:input.labels===null?null:Array.from(input.labels??[],item=>item.id)});
  take('closed shadow'); input.id='y'; take('id changed'); label.htmlFor='y'; take('for changed');
  input.type='HIDDEN'; take('hidden'); input.type='checkbox'; take('visible');
  const foreign = document.createElement('input'); foreign.id='y'; document.body.append(foreign); take('foreign duplicate ignored');
  label.remove(); take('detached label'); shadow.append(label); take('reattached label');
  label.removeAttribute('for'); label.append(input); take('implicit after move');
  label.setAttribute('for',''); take('explicit empty');
  host.remove(); foreign.remove();
  const root = document.createElement('input'); root.id='root'; root.type='checkbox';
  const childLabel=document.createElement('label'); childLabel.htmlFor='root'; root.append(childLabel);
  rows.push({name:'detached root itself',control:childLabel.control?.id??null});
  return rows;
})()
