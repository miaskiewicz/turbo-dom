// Body and frameset window handlers use the document's current Window.
import {Event} from './events.mjs';
const define=Object.defineProperty,descriptor=Object.getOwnPropertyDescriptor,apply=Reflect.apply;
const preventDefault=Event.prototype.preventDefault;
const types=['afterprint','beforeprint','beforeunload','blur','error','focus',
  'hashchange','load','message','offline','online','pagehide','pageshow',
  'popstate','resize','scroll','storage','unload'];

export function installBodyWindowEvents(Type,bodyWindow) {
  for(const type of types) {
    const name='on'+type;
    define(Type.prototype,name,{configurable:true,enumerable:true,
      get(){return bodyWindow(this)?.[name]??null;},
      set(value){const window=bodyWindow(this);if(window!==null)window[name]=value;},
    });
  }
}

export function installBodyWindowEventHandlers(window,base,add,remove) {
  for(const type of types) {
    const name='on'+type;
    if(descriptor(base,name))continue;
    let handler=null,listener=null;
    define(base,name,{configurable:true,enumerable:true,
      get(){return handler;},
      set(value){
        handler=typeof value==='function'?value:null;
        if(handler!==null && listener===null){
          listener=function(event){const callback=handler;if(callback!==null && apply(callback,this,[event])===false)apply(preventDefault,event,[]);};
          add(window,[type,listener]);
        }else if(handler===null && listener!==null){
          remove(window,[type,listener]);listener=null;
        }
      },
    });
  }
}
