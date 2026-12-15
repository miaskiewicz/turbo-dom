(() => {
  const out=[], target=document.createElement('div'), child=document.createElement('i');
  for (const [method, args] of [
    ['insertAdjacentElement',['bad',child]], ['insertAdjacentElement',['bad',null]],
    ['insertAdjacentText',['bad','x']], ['insertAdjacentText',['BEFOREEND','s']],
    ['insertAdjacentElement',['beforebegin',child]], ['insertAdjacentElement',['BEFOREEND',child]],
    ['insertAdjacentText',['aKterbegin','x']], ['insertAdjacentText',['beforeend']],
  ]) {
    try { const result=target[method](...args); out.push(result===null?'null':result===undefined?'undefined':'element'); }
    catch (error) { out.push(error.name); }
  }
  const calls=[];
  try { target.insertAdjacentText({toString(){calls.push('position');return 'bad'}}, {toString(){calls.push('text');throw Error('marker')}}); }
  catch (error) { out.push(error.message, calls.join(',')); }
  return out;
})()
