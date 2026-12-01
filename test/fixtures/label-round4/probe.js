(() => {
 const rows=[];
 for(const [name,markup,target] of [
 ['hidden input','<input id=t type=hidden>','t'],
 ['disabled input','<input id=t disabled>','t'],
 ['text input','<input id=t>','t'],
 ['output descendant','<output id=t>text</output>','t'],
 ['object descendant','<object id=t></object>','t'],
 ['summary descendant','<summary id=t>text</summary>','t'],
 ['anchor no href','<a id=t>text</a>','t'],
 ['area no href','<area id=t>','t'],
 ['non-primary span','<span id=t>text</span>','t']]){
  document.body.innerHTML='<label id=l for=c>'+markup+'</label><input id=c type=checkbox>';
  const c=document.getElementById('c'), t=document.getElementById(target); let clicks=0;
  c.addEventListener('click',()=>clicks++);
  t.dispatchEvent(new MouseEvent('click',{bubbles:true,cancelable:true,button:name==='non-primary span'?2:0}));
  rows.push({name,checked:c.checked,clicks});
 }
 return rows;
})()
