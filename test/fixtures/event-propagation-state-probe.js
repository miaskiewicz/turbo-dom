function probe(window) {
 const {document,Event,EventTarget}=window, out={};
 for(const name of ['stopPropagation','stopImmediatePropagation','cancelBubble']){
  const target=document.createElement('i'),event=new Event('x',{bubbles:true,cancelable:true});let calls=0;target.addEventListener('x',()=>calls++);
  if(name==='cancelBubble')event.cancelBubble=true;else event[name]();
  const before=event.cancelBubble;event.cancelBubble=false;const afterFalse=event.cancelBubble;
  target.dispatchEvent(event);const first=calls,after=event.cancelBubble;target.dispatchEvent(event);
  event.preventDefault();event.stopPropagation();event.initEvent('y',true,false);
  out[name]=[before,afterFalse,first,after,calls,event.type,event.defaultPrevented,event.cancelBubble,event.target===target];
 }
 const target=new EventTarget(),event=new Event('x',{cancelable:true});let nested,inside,coercions=0;
 target.addEventListener('x',e=>{try{target.dispatchEvent(e)}catch(error){nested=error.name}e.initEvent({toString(){coercions++;return 'changed'}},false,false);inside=[e.type,e.cancelable,e.currentTarget===target]});target.dispatchEvent(event);
 out.reentrant=[nested,inside,event.type,event.currentTarget,event.eventPhase,event.composedPath().length,coercions];
 const errors=[];for(const args of [[],[Symbol('x'),false,false]])try{new Event('x').initEvent(...args);errors.push('none')}catch(e){errors.push(e.name)}out.errors=errors;
 const desc=Object.getOwnPropertyDescriptor(Event.prototype,'cancelBubble');out.descriptor=[desc.enumerable,desc.configurable,typeof desc.get,typeof desc.set];
 const clean=new Event('clean'),bus=new EventTarget();let traps=0,hits=0;Object.defineProperty(clean,'_stopPropagation',{configurable:true,set(){traps++;throw Error('guest')}});bus.addEventListener('clean',e=>{hits++;e.stopPropagation()});bus.dispatchEvent(clean);bus.dispatchEvent(clean);out.poison=[traps,hits,clean.cancelBubble];
 out.standalone=[];for(const immediate of [false,true])for(const target of [new EventTarget(),window]){const e=new Event('standalone'), row={calls:0};target.addEventListener('standalone',()=>row.calls++);if(immediate)e.stopImmediatePropagation();else e.stopPropagation();target.dispatchEvent(e);out.standalone.push([row.calls,e.cancelBubble]);}
 const input=document.createElement('input');input.type='checkbox';document.body.append(input);const click=new window.MouseEvent('click',{bubbles:true,cancelable:true});let calls=0,result='none';input.addEventListener('input',()=>{if(calls++===0)try{input.dispatchEvent(click);result='ok'}catch(e){result=e.name}});input.dispatchEvent(click);out.activation=[result,calls,input.checked];input.remove();return out;
}
