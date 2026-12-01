(() => {
 const f=document.createElement('form'), rows=[];
 for(const input of ['http://bad host/a b','http://[INVALID]/a b?q=a b#c d','http://%zz/a/../b','http://bad host/😀','http://bad host/a\\b',' http://bad host/a b ','http://bad host?x=a b','http://user:pa ss@bad host:bad/a b','http://[::1]:bad/a b']) {
  f.action=input; rows.push([input,f.action]);
 }
 return rows;
})()
