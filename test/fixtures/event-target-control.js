(w) => {
  const doc=w.document,e=new w.Event('x',{bubbles:true}),el=doc.createElement('span'),parent=doc.createElement('div'),logs=[];
  parent.append(el);doc.body.append(parent);
  const desc=key=>{const d=Object.getOwnPropertyDescriptor(w.Event.prototype,key);return [d.enumerable,d.configurable,typeof d.get,typeof d.set]};
  const fail=fn=>{try{fn();return 'ok'}catch(error){return error.name}};
  logs.push(['initial',e.target,e.srcElement,Object.hasOwn(e,'target'),desc('target'),desc('srcElement')]);
  parent.addEventListener('x',value=>logs.push(['during',value.target===el,value.srcElement===el,value.currentTarget===parent]));
  el.dispatchEvent(e);logs.push(['after',e.target===el,e.srcElement===el]);
  e.initEvent('y',false,false);logs.push(['reinit',e.target===el,e.srcElement===el]);
  const shadow=new w.Event('t');Object.defineProperty(shadow,'target',{configurable:true,get(){logs.push(['spoof-get']);return 'fake'}});
  el.dispatchEvent(shadow);logs.push(['shadow',shadow.target,shadow.srcElement===el]);
  const targetGet=Object.getOwnPropertyDescriptor(w.Event.prototype,'target').get,srcGet=Object.getOwnPropertyDescriptor(w.Event.prototype,'srcElement').get;
  logs.push(['bad',fail(()=>targetGet.call({})),fail(()=>srcGet.call({})),fail(()=>{'use strict';e.target=doc})]);
  const host=doc.createElement('div'), root=host.attachShadow({mode:'open'}), inner=doc.createElement('i');
  root.append(inner);doc.body.append(host);const seen=[];
  inner.addEventListener('z',event=>seen.push(['inner',event.target===inner,event.srcElement===inner]));
  host.addEventListener('z',event=>seen.push(['host',event.target===host,event.srcElement===host]));
  inner.dispatchEvent(new w.Event('z',{bubbles:true,composed:true}));logs.push(['retarget',seen]);
  host.remove();parent.remove();return logs;
}
