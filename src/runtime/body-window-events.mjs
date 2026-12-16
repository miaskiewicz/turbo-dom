// Body and frameset window handlers use the document's current Window.
export function installBodyWindowEvents(Element, EventTarget, bodyWindow) {
  const handlers=new WeakMap();
  const types=['afterprint','beforeprint','beforeunload','blur','error','focus',
    'hashchange','load','message','offline','online','pagehide','pageshow',
    'popstate','resize','scroll','storage','unload'];
  const get=Object.getOwnPropertyDescriptor,define=Object.defineProperty,apply=Reflect.apply;
  function local(target,type,value,set) {
    let slots=handlers.get(target);
    if(!set)return slots?.get(type)??null;
    if(!slots){slots=new Map();handlers.set(target,slots);}
    const previous=slots.get(type);
    if(previous)target.removeEventListener(type,previous);
    const callback=typeof value==='function'?value:null;
    slots.set(type,callback);
    if(callback)target.addEventListener(type,callback);
  }
  for(const type of types) {
    const name='on'+type,previous=get(EventTarget.prototype,name);
    define(Element.prototype,name,{configurable:true,enumerable:true,
      get(){
        const window=bodyWindow(this);
        if(window!==undefined)return window===null?null:window[name]??null;
        return previous?.get?apply(previous.get,this,[]):local(this,type);
      },
      set(value){
        const window=bodyWindow(this);
        if(window!==undefined){if(window!==null)window[name]=typeof value==='function'?value:null;return;}
        if(previous?.set)apply(previous.set,this,[value]);else local(this,type,value,true);
      },
    });
  }
}
