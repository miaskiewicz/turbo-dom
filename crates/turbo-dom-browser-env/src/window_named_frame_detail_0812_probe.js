(() => {
  const key='__detail0812', rows=[];
  const frame=document.createElement('iframe');frame.name=key;document.body.append(frame);
  const first=frame.contentWindow;
  const identity=value=>value===undefined?'undefined':value===first?'first':value===second?'second':value===frame?'frame':'other';
  let second=null;
  rows.push(['initial',frame.name,first.name,identity(window[key])]);
  frame.name=key+'New';
  rows.push(['attribute rename',frame.name,first.name,identity(window[key]),identity(window[key+'New'])]);
  first.name=key+'Window';
  rows.push(['window rename',frame.name,first.name,identity(window[key]),identity(window[key+'New']),identity(window[key+'Window'])]);
  first.name=key;
  const next=document.createElement('iframe');next.name=key;document.body.append(next);second=next.contentWindow;
  rows.push(['duplicate',identity(window[key])]);
  document.body.insertBefore(next,frame);
  rows.push(['move',next.contentWindow===second,identity(window[key]),window[key]===next.contentWindow,next.contentWindow.name]);
  next.remove();frame.remove();
  rows.push(['removed',identity(window[key])]);
  document.body.append(frame);
  rows.push(['reinserted',frame.contentWindow===first,frame.contentWindow.name,window[key+'New']===frame.contentWindow,identity(window[key])]);
  frame.remove();return JSON.stringify(rows);
})()
