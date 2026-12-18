(() => {
  const out = [];
  const select = document.createElement('select');
  select.innerHTML = '<option>A</option><optgroup><option>B</option></optgroup><option>C</option>';
  document.body.append(select);
  const [a,b,c] = select.querySelectorAll('option');
  const row = () => out.push([a.selected,b.selected,c.selected,select.selectedIndex]);
  row(); document.body.moveBefore(a,null); row(); document.body.moveBefore(b,null); row(); select.moveBefore(a,c); row();
  const second = document.createElement('select');second.innerHTML='<option>X</option><option>Y</option>';document.body.append(second);
  const [x,y] = second.querySelectorAll('option'); second.moveBefore(a,x);out.push([a.selected,x.selected,y.selected,second.selectedIndex,c.selected,select.selectedIndex]);
  const group = document.createElement('optgroup'), g = document.createElement('option');group.append(g);select.append(group);g.selected=true;
  second.moveBefore(group,y);out.push([g.selected,a.selected,x.selected,y.selected,select.selectedIndex,second.selectedIndex]);
  const empty=document.createElement('select'),u=document.createElement('option'),v=document.createElement('option');empty.append(u);document.body.append(empty,v);empty.selectedIndex=-1;empty.moveBefore(v,null);out.push([empty.selectedIndex,u.selected,v.selected]);
  empty.selectedIndex=-1;empty.moveBefore(u,null);out.push([empty.selectedIndex,u.selected,v.selected]);
  empty.selectedIndex=-1;document.body.moveBefore(u,null);out.push([empty.selectedIndex,u.selected,v.selected]);
  const clean=document.createElement('select');clean.innerHTML='<option>P</option><option>Q</option>';document.body.append(clean);const p=clean.firstChild,q=clean.lastChild;
  document.body.moveBefore(p,null);document.body.moveBefore(q,null);p.setAttribute('selected','');q.setAttribute('selected','');p.removeAttribute('selected');q.removeAttribute('selected');out.push([p.selected,q.selected]);
  const dirty=document.createElement('option');document.body.append(dirty);dirty.selected=true;clean.moveBefore(dirty,null);document.body.moveBefore(dirty,null);dirty.setAttribute('selected','');dirty.removeAttribute('selected');out.push([dirty.selected]);
  return out;
})()
