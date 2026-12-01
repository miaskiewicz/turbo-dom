(() => {
 const rows=[];
 function run(label, action, populated=true, detached=false){
  history.replaceState(null,'','https://example.com/shop/list');
  document.head.innerHTML='<base href="assets/">';document.body.innerHTML='<div id=host></div><a href="edit"></a>';
  const host=document.getElementById('host'), shadow=host.attachShadow({mode:'open'});
  if(detached)host.remove();
  if(populated){const b=document.createElement('base');b.href='wrong/';shadow.append(b);}
  history.replaceState(null,'','/new/list');
  action(host,shadow);
  rows.push({label,base:document.baseURI,anchor:document.querySelector('a').href,lightBases:Array.from(document.querySelectorAll('base')).map(b=>b.href)});
 }
 run('shadow base insertion',(h,s)=>{const b=document.createElement('base');b.href='wrong/';s.append(b);},false);
 run('shadow base href write',(h,s)=>s.querySelector('base').href='other/');
 run('shadow base same href write',(h,s)=>s.querySelector('base').href='wrong/');
 run('shadow base target write',(h,s)=>s.querySelector('base').target='_blank');
 run('shadow base class stays irrelevant',(h,s)=>s.querySelector('base').className='x');
 run('shadow base removal',(h,s)=>s.querySelector('base').remove());
 run('shadow host removal',(h,s)=>h.remove());
 run('shadow host insertion',(h,s)=>document.body.append(h),true,true);
 run('detached shadow href stays irrelevant',(h,s)=>s.querySelector('base').href='other/',true,true);
 run('shadow innerHTML replacement',(h,s)=>s.innerHTML='<base href="next/">');
 run('shadow moveBefore self',(h,s)=>s.moveBefore(s.firstChild,s.firstChild));
 run('shadow host moveBefore self',(h,s)=>document.body.moveBefore(h,h));
 return rows;
})()
