(function(EventTarget) {
  const target=new EventTarget(),calls=[];
  const options={get capture(){calls.push('capture');return false},get once(){calls.push('once');return false},get passive(){calls.push('passive');return false},get signal(){calls.push('signal');return undefined}};
  target.addEventListener('x',null,options);
  const errors=[];
  for(const callback of [null,()=>{}]) for(const signal of [null,0,1,'x',true,1n,Symbol('x'),undefined]) {
    try {target.addEventListener('x',callback,{signal});errors.push('none')} catch(error) {errors.push(error.name)}
  }
  return {calls,errors};
})
