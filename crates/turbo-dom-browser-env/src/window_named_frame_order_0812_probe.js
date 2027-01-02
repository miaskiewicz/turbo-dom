(() => {
  const rows=[];
  for(const method of ['moveBefore','insertBefore']){
    const key='__order0812'+method,first=document.createElement('iframe'),second=document.createElement('iframe');
    first.name=second.name=key;document.body.append(first,second);
    const a=first.contentWindow,b=second.contentWindow;
    rows.push([method,'initial',window[key]===a]);
    document.body[method](second,first);
    rows.push([method,'moved',second.contentWindow===b,window[key]===a,window[key]===second.contentWindow]);
    first.remove();rows.push([method,'first removed',window[key]===second.contentWindow]);
    second.remove();
  }
  return JSON.stringify(rows);
})()
