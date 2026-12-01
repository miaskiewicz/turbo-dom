(() => {
 const rows=[];
 for(const raw of ['\u0000','\u0001','\u000b','\u001f','\u007f','\u0085']) {
  history.replaceState(null,'','https://example.com/start/list');
  document.head.innerHTML='<base><a href="edit"></a>';
  document.querySelector('base').href=raw;
  history.replaceState(null,'','https://example.com/new/list');
  rows.push({raw,base:document.baseURI});
 }
 return rows;
})()
