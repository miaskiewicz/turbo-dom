import vm from 'node:vm';
import {setCanvasDocumentActivity} from '../../src/runtime/canvas.mjs';
import {createEnvironment} from './npm-conformance-runtime.mjs';
import {bindDocumentRealmTypeError} from '../../src/runtime/dom.mjs';
import {createFrameDocumentEnvironment} from './npm-frame-document.mjs';
import {registerDocumentFrameHost} from '../../src/runtime/frame-host.mjs';

function frameModeControl(document){
  try{return document.createProcessingInstruction('\ufffd','').target==='\ufffd';}
  catch(error){if(error.name!=='InvalidCharacterError')throw error;return false;}
}
// Resource navigation requires an exact frozen response supplied by the host.
export function installBlankFrameHost(env, parent, options = {}, loadResource = null, active = ()=>true) {
  const records = new Map(), retired = new Set(), pending = new Set(), waiters=new Set();
  const loadOrder={scheduled:0,childLoads:0,discarded:0,parentLoads:0,parentAfterChildren:false};
  const rootLoad=event=>{if(event.target!==parent)return;loadOrder.parentLoads++;loadOrder.parentAfterChildren=pending.size===0&&loadOrder.scheduled===loadOrder.childLoads+loadOrder.discarded;};
  parent.addEventListener('load',rootLoad);
  const childHosts=new Set();
  let indexedCount = 0;
  let disposed = false;
  setCanvasDocumentActivity(env.document,()=>!disposed&&active());
  const frameList = () => Array.from(env.document.querySelectorAll('iframe'));
  function read(frame, property) {
    if (!frame || !frame.isConnected || disposed || !active()) return null;
    const source = frame.getAttribute('src');
    if (frame.hasAttribute('srcdoc') || source && source !== 'about:blank' && !loadResource) {
      throw new Error('Blank frame host cannot load resource navigation');
    }
    let record = records.get(frame);
    if (!record) {
      const response=source&&source!=='about:blank'?loadResource(frame):null;
      const child=response?createFrameDocumentEnvironment(response.source,response.mimeType,{...options,observable:options.observable!==false,url:response.url}):createEnvironment('<html><head></head><body></body></html>',{...options,observable:options.observable!==false});
      const conformanceAccepted=frameModeControl(child.document);
      if(response&&conformanceAccepted!==frameModeControl(env.document))throw Error('Resource frame conformance mismatch');
      const sandbox = {};
      for (const key of child.globalKeys) if (typeof key === 'string') sandbox[key] = child.window[key];
      const context = vm.createContext(sandbox);
      const window = vm.runInContext('globalThis', context);
      bindDocumentRealmTypeError(child.document,vm.runInContext('TypeError',context));
      context.window = context.self = context.frames = window;
      context.parent = parent;
      context.top = parent.top ?? parent;
      Object.defineProperty(context,'frameElement',{get:()=>active()&&frame.isConnected?frame:null,configurable:true});
      context.eval = source => vm.runInContext(String(source), context);
      child.document.defaultView = window;
      context.length = 0;

      const responseEvidence=response?{url:response.url,mimeType:child.document.contentType,sha256:response.sha256,documentURL:child.document.URL,conformanceAccepted,compatMode:child.document.compatMode,doctype:child.document.doctype?{name:child.document.doctype.name,publicId:child.document.doctype.publicId,systemId:child.document.doctype.systemId}:null}:null;
      record = {child, context, window,response,responseEvidence};
      const inline=frame.getAttribute('onload');
      if(inline!==null&&frame.onload===null)frame.onload=vm.compileFunction('with(this.ownerDocument){with(this){'+inline+'\n}}',['event'],{filename:response?.url??'frame-onload.js'});
      records.set(frame, record);
      childHosts.add(installBlankFrameHost(child,window,options,loadResource,()=>active()&&frame.isConnected&&records.get(frame)===record));
      const index=frameList().indexOf(frame);
      if(index>=0){Object.defineProperty(parent,String(index),{get:()=>read(frameList()[index],'contentWindow'),configurable:true,enumerable:true});indexedCount=Math.max(indexedCount,index+1);}
      loadOrder.scheduled++;
      const timer = setTimeout(() => {
        try{
          if (!disposed && active() && frame.isConnected && records.get(frame) === record) {
            child.window.dispatchEvent(new child.window.Event('load'));
            frame.dispatchEvent(new env.window.Event('load'));
            loadOrder.childLoads++;
          }else loadOrder.discarded++;
        }finally{
          pending.delete(timer);
          if(!pending.size){for(const resolve of waiters)resolve();waiters.clear();}
        }
      }, 0);
      pending.add(timer);
    }
    return property === 'contentDocument' ? record.child.document : record.window;
  }
  const unregister = registerDocumentFrameHost(env.document, read);
  function scan() {
    for (const [frame, record] of records) if (!frame.isConnected) {
      retired.add(record);
      records.delete(frame);
    }
    const list = frameList();
    for (const frame of list) read(frame, 'contentWindow');
    for (let i=0;i<Math.max(indexedCount,list.length);i++) {
      if(i<list.length) Object.defineProperty(parent,String(i),{get:()=>read(frameList()[i],'contentWindow'),configurable:true,enumerable:true});
      else delete parent[i];
    }
    indexedCount=list.length;
  }
  const observer = new env.window.MutationObserver(scan);
  observer.observe(env.document, {subtree:true, childList:true, attributes:true, attributeFilter:['src','srcdoc']});
  const originalFrames = Object.getOwnPropertyDescriptor(parent, 'frames');
  const originalLength = Object.getOwnPropertyDescriptor(parent, 'length');
  Object.defineProperty(parent, 'frames', {value:parent, configurable:true, writable:true});
  Object.defineProperty(parent, 'length', {get:() => frameList().length, configurable:true});
  scan();
  return {
    model:loadResource?'vm-same-origin-resource-frame':'vm-same-origin-blank-frame',
    responses:()=>[...records.values(),...retired].filter(record=>record.response).map(record=>record.responseEvidence),
    scan,
    loadOrder,
    async waitForLoads(){
      do{scan();for(const host of childHosts)await host.waitForLoads();if(pending.size)await new Promise(resolve=>waiters.add(resolve));await Promise.resolve();}while(pending.size);
    },
    dispose() {
      disposed = true;
      setCanvasDocumentActivity(env.document,()=>false);
      observer.disconnect();
      for(const host of childHosts)host.dispose();
      parent.removeEventListener('load',rootLoad);
      unregister();
      for (const timer of pending) clearTimeout(timer);
      for (const record of [...records.values(),...retired]) record.child.reset();
      for(let i=0;i<indexedCount;i++)delete parent[i];
      records.clear();
      for (const [key, descriptor] of [['frames',originalFrames],['length',originalLength]]) {
        if (descriptor) Object.defineProperty(parent,key,descriptor); else delete parent[key];
      }
    },
  };
}
