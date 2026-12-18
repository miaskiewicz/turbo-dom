(function(document, Event) {
  const root=document.createElement('div'),child=document.createElement('span');root.appendChild(child);
  const values=[undefined,null,true,false,2.3,-1,NaN,0,'','x',0n,1n,Symbol('x'),{capture:true},{capture:false}];
  const phases=[],removed=[];
  for(const value of values){let phase=0;const listener=e=>{phase=e.eventPhase};root.addEventListener('x',listener,value);child.dispatchEvent(new Event('x',{bubbles:true}));phases.push(phase);root.removeEventListener('x',listener,value);phase=0;child.dispatchEvent(new Event('x',{bubbles:true}));removed.push(phase===0);}
  let calls=0;const old=Object.getOwnPropertyDescriptor(Number.prototype,'capture');Object.defineProperty(Number.prototype,'capture',{configurable:true,get(){calls++;throw Error('guest')}});
  try {const fn=()=>{};root.addEventListener('x',fn,2);root.removeEventListener('x',fn,2);} finally {if(old)Object.defineProperty(Number.prototype,'capture',old);else delete Number.prototype.capture;}
  return {phases,removed,primitiveGetterCalls:calls};
})
