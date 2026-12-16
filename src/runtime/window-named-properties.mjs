import {liveHTMLCollection} from './collections.mjs';
import {Document,HTMLIFrameElement,customElementTreeLocalName,customElementTreeNamespace,readPrivateElementPlainAttribute} from './dom.mjs';

const apply=Reflect.apply;
const getElements=Document.prototype.getElementsByTagName;
const namedTags=new Set(['embed','form','img','object']);
const setHas=Set.prototype.has;
const frameWindow=Object.getOwnPropertyDescriptor(HTMLIFrameElement.prototype,'contentWindow')?.get;
const mapGet=Map.prototype.get,mapSet=Map.prototype.set,define=Object.defineProperty;

// Document collections exclude shadow trees and detached subtrees.
export function createWindowNamedAccess(document) {
  const collections=new Map();
  let liveElements;
  const elements=()=>liveElements??(liveElements=apply(getElements,document,['*']));
  const matches=(element,key)=>readPrivateElementPlainAttribute(element,'id')===key ||
    (customElementTreeNamespace(element)==='' && apply(setHas,namedTags,[customElementTreeLocalName(element)]) &&
      readPrivateElementPlainAttribute(element,'name')===key);
  const collect=key=>{
    const result=[],all=elements();
    for(let i=0;i<all.length;i++) if(matches(all[i],key))
      define(result,result.length,{__proto__:null,value:all[i],writable:true,enumerable:true,configurable:true});
    return result;
  };
  const childFrame = (element, key) => {
    if (!frameWindow || customElementTreeNamespace(element) !== '' || customElementTreeLocalName(element) !== 'iframe') return undefined;
    if (readPrivateElementPlainAttribute(element, 'name') !== key) return undefined;
    return apply(frameWindow, element, []);
  };
  return key=>{
    if(typeof key!=='string'||key==='')return undefined;
    const all=elements();
    // A real child browsing context takes priority over named elements.
    for(let i=0;i<all.length;i++) {
      const element=all[i];
      const child=childFrame(element,key);
      if(child)return child;
    }
    const found=collect(key);
    if(found.length<2)return found[0];
    let collection=apply(mapGet,collections,[key]);
    if(!collection){collection=liveHTMLCollection(()=>collect(key),document);apply(mapSet,collections,[key,collection]);}
    return collection;
  };
}
