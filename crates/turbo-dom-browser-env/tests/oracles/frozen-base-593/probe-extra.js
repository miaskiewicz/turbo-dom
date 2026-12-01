(() => {
 const rows=[];
 function run(label, action, html='<base id="b" href="assets/">') {
  history.replaceState(null,'','https://example.com/shop/list');
  document.head.innerHTML=html; document.body.innerHTML='<a href="edit"></a>';
  history.replaceState(null,'','https://example.com/new/list');
  action();
  rows.push({label,url:document.URL,base:document.baseURI,anchor:document.querySelector('a').href});
 }
 const b=()=>document.getElementById('b');
 run('active class does not refresh',()=>b().setAttribute('class','x'));
 run('active data attribute does not refresh',()=>b().setAttribute('data-x','x'));
 run('active target refreshes',()=>b().setAttribute('target','_blank'));
 run('active same target refreshes',()=>b().setAttribute('target','_self'),'<base id="b" href="assets/" target="_self">');
 run('active target removal refreshes',()=>b().removeAttribute('target'),'<base id="b" href="assets/" target="_self">');
 run('absent target removal does not refresh',()=>b().removeAttribute('target'));
 run('inactive href refreshes first',()=>document.getElementById('c').href='new/','<base id="b" href="assets/"><base id="c" href="other/">');
 run('inactive target refreshes first',()=>document.getElementById('c').setAttribute('target','x'),'<base id="b" href="assets/"><base id="c" href="other/">');
 run('inactive class does not refresh',()=>document.getElementById('c').setAttribute('class','x'),'<base id="b" href="assets/"><base id="c" href="other/">');
 run('inactive base insertion refreshes first',()=>{const c=document.createElement('base');c.href='other/';document.head.appendChild(c);});
 run('href-less base insertion refreshes first',()=>document.head.appendChild(document.createElement('base')));
 run('inactive base removal refreshes first',()=>document.getElementById('c').remove(),'<base id="b" href="assets/"><base id="c" href="other/">');
 run('href-less base removal refreshes first',()=>document.getElementById('c').remove(),'<base id="b" href="assets/"><base id="c">');
 run('detached href change does not refresh',()=>{const c=document.createElement('base');c.href='other/';});
 run('detached target change does not refresh',()=>{const c=document.createElement('base');c.setAttribute('target','x');});
 run('ordinary href change does not refresh',()=>document.querySelector('a').href='next');
 run('SVG base insertion does not refresh',()=>{const c=document.createElementNS('http://www.w3.org/2000/svg','base');c.setAttribute('href','wrong/');document.head.appendChild(c);});
 run('href conversion navigates first',()=>b().setAttribute('href',{toString(){history.replaceState(null,'','https://example.com/converted/list');return 'converted/';}}));
 run('target conversion navigates first',()=>b().setAttribute('target',{toString(){history.replaceState(null,'','https://example.com/converted/list');return '_self';}}));
 run('throwing href conversion preserves frozen value',()=>{const e={};try{b().setAttribute('href',{toString(){history.replaceState(null,'','https://example.com/thrown/list');throw e;}});}catch(x){if(x!==e)throw x;}});
 run('href conversion replacing active base preserves new insertion',()=>{const old=b();old.setAttribute('href',{toString(){document.head.innerHTML='<base href="replacement/">';return 'detached/';}});});
 run('active same href via attribute node refreshes',()=>{const attr=b().getAttributeNode('href');attr.value='assets/';});
 return rows;
})()
