(() => {
  const host=document.createElement('div');host.innerHTML='<style>input{color:rgb(1,2,3);background-color:rgb(7,8,9)}input:checked{color:rgb(4,5,6)}input:focus{background-color:rgb(10,11,12)}.dim input{color:rgb(13,14,15)}</style><form><label for=c>Check</label><input id=c type=checkbox><input id=r1 type=radio name=g checked><input id=r2 type=radio name=g></form>';
  document.body.append(host);
  const [c,r1,r2]=host.querySelectorAll('input'),label=host.querySelector('label'),form=host.querySelector('form');
  const rows=[];
  const take=phase=>rows.push({phase,items:[c,r1,r2].map(input=>({checked:input.checked,color:getComputedStyle(input).color,background:getComputedStyle(input).backgroundColor}))});
  take('initial');c.checked=true;take('setter');c.checked=false;take('setter inverse');
  c.click();take('input click');label.click();take('label click');
  const cancel=event=>event.preventDefault();c.addEventListener('click',cancel);c.click();take('cancelled click');c.removeEventListener('click',cancel);
  r2.click();take('radio group');form.reset();take('reset');
  c.focus();take('focus');c.blur();take('blur');
  host.className='dim';take('ancestor class');host.className='';take('class inverse');
  c.style.color='rgb(16,17,18)';take('inline style');c.style.color='';take('inline inverse');
  host.remove();return rows;
})()
