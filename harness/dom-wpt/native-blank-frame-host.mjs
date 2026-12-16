// Native getter creates the engine's actual child V8 context and document.
export const NATIVE_BLANK_FRAME_HOST_SOURCE = `(() => {
  const known=new WeakMap();
  let pendingLoads=0;const loadOrder={scheduled:0,childLoads:0,discarded:0,parentLoads:0,parentAfterChildren:false};
  globalThis.__wptFrameLoadOrder=loadOrder;
  window.addEventListener('load',event=>{if(event.target!==window)return;loadOrder.parentLoads++;loadOrder.parentAfterChildren=pendingLoads===0&&loadOrder.scheduled===loadOrder.childLoads+loadOrder.discarded;});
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
      pendingLoads++;loadOrder.scheduled++;
      setTimeout(()=>{try{if(frame.isConnected&&Reflect.apply(rawWindow,frame,[])===child){child.dispatchEvent(new child.Event('load'));frame.dispatchEvent(new Event('load'));loadOrder.childLoads++;}else loadOrder.discarded++;}finally{pendingLoads--;}},0);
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

export function nativeResourceFrameHostSource(resources) {
  const table=JSON.stringify(resources);
  return NATIVE_BLANK_FRAME_HOST_SOURCE
    .replace('const known=new WeakMap();',`const resources=${table},requests=[];const modeControl=doc=>{try{return doc.createProcessingInstruction('\ufffd','').target==='\ufffd'}catch(e){if(e.name!=='InvalidCharacterError')throw e;return false}};const known=new WeakMap();`)
    .replace("if(frame.hasAttribute('srcdoc')||(src&&src!=='about:blank'))throw Error('Blank frame host cannot load resource navigation');",`if(frame.hasAttribute('srcdoc'))throw Error('srcdoc is outside the frozen response host');
    const requested=src&&src!=='about:blank'?new URL(src,document.URL).href:null;
    const path=requested?new URL(requested).pathname:null;
    const response=path?resources[path]:null;
    if(path&&!response)throw Error('Frame response absent from frozen resources');`)
    .replace('known.set(frame,child);',`known.set(frame,child);
      if(response){
        if(child.document.URL!==requested||child.document.contentType!==response.mimeType)throw Error('Native frame response document metadata mismatch');
        const conformanceAccepted=modeControl(child.document);if(conformanceAccepted!==modeControl(document))throw Error('Resource frame conformance mismatch');
        requests.push({url:requested,sha256:response.sha256,conformanceAccepted,mimeType:child.document.contentType,documentURL:child.document.URL,compatMode:child.document.compatMode,doctype:child.document.doctype?{name:child.document.doctype.name,publicId:child.document.doctype.publicId,systemId:child.document.doctype.systemId}:null});
      }`)
    .replace("globalThis.__wptBlankFrameHost={model:'native-same-origin-blank-frame-lifecycle'};", "globalThis.__wptBlankFrameHost={model:'native-same-origin-resource-frame',responses:requests};");
}
