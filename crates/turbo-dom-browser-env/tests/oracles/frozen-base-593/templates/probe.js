(() => {
 const rows=[];
 const state=label=>rows.push({label,url:document.URL,base:document.baseURI,anchor:document.querySelector('a').href,bases:Array.from(document.querySelectorAll('base')).map(b=>b.href)});
 history.replaceState(null,'','https://example.com/shop/list');
 document.head.innerHTML='';
 document.body.innerHTML='<template id=t><base href="wrong/"></template><a href="edit"></a>';
 state('unaccessed parsed template base is inert');
 history.replaceState(null,'','/new/list');state('unaccessed template remains inert after history');
 document.head.appendChild(document.getElementById('t').content);state('template content inserted into head');
 history.replaceState(null,'','/last/list');state('inserted content base stays frozen');
 history.replaceState(null,'','https://example.com/shop/list');
 document.head.innerHTML='<base href="assets/">';document.body.innerHTML='<div id=host></div><a href="edit"></a>';
 history.replaceState(null,'','/new/list');
 const shadow=document.getElementById('host').attachShadow({mode:'open'});shadow.innerHTML='<base href="wrong/">';
 shadow.querySelector('base').href='other/';shadow.querySelector('base').target='_blank';
 state('shadow base href and target writes stay inert');
 return rows;
})()
