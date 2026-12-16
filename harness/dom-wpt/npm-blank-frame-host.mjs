import vm from 'node:vm';
import {createEnvironment} from './npm-conformance-runtime.mjs';
import {DOMParser,bindDocumentRealmTypeError} from '../../src/runtime/dom.mjs';
import {createWindow} from '../../src/runtime/window.mjs';
import {setDocumentConformance} from '../../src/runtime/conformance.mjs';
import {initializeDocumentBase} from '../../src/runtime/url-reflection.mjs';
import {registerDocumentFrameHost} from '../../src/runtime/frame-host.mjs';

// Blank same-origin browsing contexts only. Resource navigation fails closed.
export function installBlankFrameHost(env, parent, options = {}, loadResource = null) {
  const records = new Map(), retired = new Set(), pending = new Set();
  let indexedCount = 0;
  let disposed = false;
  const frameList = () => Array.from(env.document.querySelectorAll('iframe'));
  function read(frame, property) {
    if (!frame || !frame.isConnected || disposed) return null;
    const source = frame.getAttribute('src');
    if (frame.hasAttribute('srcdoc') || source && source !== 'about:blank' && !loadResource) {
      throw new Error('Blank frame host cannot load resource navigation');
    }
    let record = records.get(frame);
    if (!record) {
      const response=source&&source!=='about:blank'?loadResource(frame):null;
      let child;
      if(response&&response.mimeType!=='text/html'){
        const document=new DOMParser().parseFromString(response.source,response.mimeType);
        setDocumentConformance(document,env.conformance.id);
        const realm=createWindow(document,{...options,observable:true,url:response.url});
        initializeDocumentBase(document);
        child={document,window:realm.window,globalKeys:realm.globalKeys,reset:()=>realm.resetGlobals()};
      }else child = createEnvironment(response?.source??'<html><head></head><body></body></html>', {...options,observable:true,...(response?{url:response.url}:{})});
      const sandbox = {};
      for (const key of child.globalKeys) if (typeof key === 'string') sandbox[key] = child.window[key];
      const context = vm.createContext(sandbox);
      const window = vm.runInContext('globalThis', context);
      bindDocumentRealmTypeError(child.document,vm.runInContext('TypeError',context));
      context.window = context.self = context.frames = window;
      context.parent = parent;
      context.top = parent.top ?? parent;
      context.frameElement = frame;
      context.eval = source => vm.runInContext(String(source), context);
      child.document.defaultView = window;
      context.length = 0;
      record = {child, context, window,response};
      const inline=frame.getAttribute('onload');
      if(inline!==null&&frame.onload===null)frame.onload=vm.compileFunction('with(this.ownerDocument){with(this){'+inline+'\n}}',['event'],{filename:response?.url??'frame-onload.js'});
      records.set(frame, record);
      const index=frameList().indexOf(frame);
      if(index>=0){Object.defineProperty(parent,String(index),{get:()=>read(frameList()[index],'contentWindow'),configurable:true,enumerable:true});indexedCount=Math.max(indexedCount,index+1);}
      const timer = setTimeout(() => {
        pending.delete(timer);
        if (!disposed && frame.isConnected && records.get(frame) === record) {
          child.window.dispatchEvent(new child.window.Event('load'));
          frame.dispatchEvent(new env.window.Event('load'));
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
    responses:()=>[...records.values(),...retired].filter(record=>record.response).map(record=>({url:record.response.url,mimeType:record.child.document.contentType,sha256:record.response.sha256,documentURL:record.child.document.URL,compatMode:record.child.document.compatMode,doctype:record.child.document.doctype?.name??null})),
    scan,
    dispose() {
      disposed = true;
      observer.disconnect();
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
