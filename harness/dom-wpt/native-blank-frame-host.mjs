// Native getter creates the engine's actual child V8 context and document.
export const NATIVE_BLANK_FRAME_HOST_SOURCE = `(() => {
  const known=new WeakMap();
  const rawWindow=Object.getOwnPropertyDescriptor(HTMLIFrameElement.prototype,'contentWindow').get;
  const rawDocument=Object.getOwnPropertyDescriptor(HTMLIFrameElement.prototype,'contentDocument').get;
  const list=()=>Array.from(document.querySelectorAll('iframe'));
  const read=frame=>{
    const src=frame.getAttribute('src');
    if(frame.hasAttribute('srcdoc')||(src&&src!=='about:blank'))throw Error('Blank frame host cannot load resource navigation');
    const child=Reflect.apply(rawWindow,frame,[]);
    if(!child||child===window||child.document===document||child.Node===Node||child.Object===Object||child.eval('Object')!==child.Object||child.document.defaultView!==child||child.frameElement!==frame)throw Error('Real native blank frame realm unavailable');
    if(known.get(frame)!==child){
      known.set(frame,child);
      const index=list().indexOf(frame);if(index>=0)Object.defineProperty(window,String(index),{get:()=>{const current=list()[index];return current?read(current):undefined;},configurable:true,enumerable:true});
      setTimeout(()=>{if(frame.isConnected&&frame.contentWindow===child){child.dispatchEvent(new child.Event('load'));frame.dispatchEvent(new Event('load'));}},0);
    }
    return child;
  };
  let indexedCount=0;
  const scan=()=>{
    const nodes=list();for(const frame of nodes)read(frame);
    for(let i=0;i<Math.max(indexedCount,nodes.length);i++){
      if(i<nodes.length)Object.defineProperty(window,String(i),{get:()=>{const frame=list()[i];return frame?read(frame):undefined;},configurable:true,enumerable:true});
      else delete window[i];
    }
    indexedCount=nodes.length;
  };
  const observer=new MutationObserver(scan);
  observer.observe(document,{subtree:true,childList:true,attributes:true,attributeFilter:['src','srcdoc']});
  Object.defineProperty(window,'length',{get:()=>list().length,configurable:true});
  Object.defineProperty(window,'frames',{value:window,configurable:true,writable:true});
  Object.defineProperty(HTMLIFrameElement.prototype,'contentWindow',{get(){return this.isConnected?read(this):Reflect.apply(rawWindow,this,[])},configurable:true,enumerable:true});
  Object.defineProperty(HTMLIFrameElement.prototype,'contentDocument',{get(){if(this.isConnected)read(this);return Reflect.apply(rawDocument,this,[])},configurable:true,enumerable:true});
  scan();
  globalThis.__wptBlankFrameHost={model:'native-same-origin-blank-frame-lifecycle'};
})();`;
