import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment,DOMTokenList} from '../src/runtime/index.mjs';
import {createDefaultCssCapture} from '../src/runtime/css-default-capture.mjs';
import {loadNativeCss} from './opt-in-helpers/native.mjs';
const html='http://www.w3.org/1999/xhtml',svg='http://www.w3.org/2000/svg',math='http://www.w3.org/1998/Math/MathML';
const definitions=[['a','relList','rel'],['area','relList','rel'],['link','relList','rel'],['link','sizes','sizes'],['iframe','sandbox','sandbox'],['output','htmlFor','for'],['form','relList','rel']];
for(const mode of ['chrome-158','spec']){
 test(`token attributes have genuine scoped interfaces in ${mode}`,()=>{
  const {document,window}=createEnvironment(undefined,{domConformance:mode});
  for(const ns of [html,svg,math,'urn:test',null])for(const tag of ['a','area','link','iframe','output','td','th']){
   const e=document.createElementNS(ns,tag);assert.ok(e.classList instanceof DOMTokenList);
   for(const key of ['relList','sandbox','sizes','htmlFor']){
    const present=(ns===html&&((key==='relList'&&['a','area','link'].includes(tag))||(key==='sandbox'&&tag==='iframe')||(key==='sizes'&&tag==='link')||(key==='htmlFor'&&tag==='output')))||(ns===svg&&tag==='a'&&key==='relList');
    assert.equal(key in e,present,`${ns}:${tag}.${key}`);
    if(present){assert.ok(e[key] instanceof window.DOMTokenList);assert.equal(e[key],e[key]);}else assert.equal(e[key],undefined);
   }
  }
  assert.throws(()=>new window.DOMTokenList(),TypeError);
  for(const name of ['HTMLAreaElement','HTMLLinkElement','HTMLIFrameElement','HTMLOutputElement','HTMLLabelElement','HTMLScriptElement','HTMLTemplateElement','HTMLFormElement','SVGAElement'])assert.throws(()=>new window[name](),TypeError);
 });
 test(`token attributes use live private null-namespace storage in ${mode}`,()=>{
  const {document,window}=createEnvironment(undefined,{domConformance:mode});
  for(const [tag,property,attribute] of definitions){
   const e=document.createElement(tag),list=e[property],raw=window.Element.prototype.getAttributeNS;
   e.setAttributeNS('urn:foreign',attribute,'foreign');e.setAttributeNS(null,attribute,' a a b ');
   const mo=new window.MutationObserver(()=>{});mo.observe(e,{attributes:true,attributeOldValue:true});
   assert.deepEqual([...list],['a','b']);assert.equal(list.value,' a a b ');assert.equal(String(list),' a a b ');
   list.add('c');assert.equal(list.value,'a b c');assert.equal(e.getAttributeNS('urn:foreign',attribute),'foreign');
   const records=mo.takeRecords();assert.equal(records.length,1);assert.equal(records[0].attributeName,attribute);assert.equal(records[0].attributeNamespace,null);assert.equal(records[0].oldValue,' a a b ');
   e.setAttributeNS(null,attribute,'new');assert.deepEqual([...list],['new']);
   let hits=0;for(const key of ['getAttributeNS','setAttributeNS','localName','namespaceURI'])Object.defineProperty(e,key,{get(){hits++;throw Error(key);},configurable:true});
   assert.equal(e[property],list);list.add('private');assert.equal(list.value,'new private');assert.equal(Reflect.apply(raw,e,[null,attribute]),'new private');assert.equal(hits,0);
   mo.disconnect();
  }
  const link=document.createElement('link');assert.notEqual(link.relList,link.sizes);assert.notEqual(link.relList,link.classList);assert.notEqual(link.sizes,link.classList);
 });
 test(`empty token updates follow ${mode} while direct value writes remain reflected`,()=>{
  const {document}=createEnvironment(undefined,{domConformance:mode});
  for(const [tag,property,attribute] of definitions){const e=document.createElement(tag);e[property].add();assert.equal(e.getAttributeNS(null,attribute),mode==='spec'?null:'');e[property].value='';assert.equal(e.getAttributeNS(null,attribute),'');}
 });
}
test('token interface brands reject impostors before conversion or traps',()=>{
 const {document,window}=createEnvironment();let traps=0,converted=0;
 const fake=new Proxy({},{get(){traps++;throw Error('get');},getPrototypeOf(){traps++;throw Error('proto');}}),rhs={toString(){converted++;return 'x';}};
 for(const [tag,property]of definitions){const el=document.createElement(tag);let proto=Object.getPrototypeOf(el),d;while(!d){d=Object.getOwnPropertyDescriptor(proto,property);proto=Object.getPrototypeOf(proto);}
  assert.throws(()=>Reflect.apply(d.get,fake,[]),TypeError);assert.throws(()=>Reflect.apply(d.set,fake,[rhs]),TypeError);
  assert.throws(()=>Reflect.apply(d.get,document.createElement('div'),[]),TypeError);
  const list=el[property];for(const receiver of [fake,Object.create(window.DOMTokenList.prototype),new Proxy(list,{})])assert.throws(()=>Reflect.apply(window.DOMTokenList.prototype.add,receiver,[rhs]),TypeError);
 }
 assert.equal(traps,0);assert.equal(converted,0);
});
test('token supported sets use ASCII folding and required receiver checks',()=>{
 const {document}=createEnvironment();
 for(const tag of ['a','area','form']){const list=document.createElement(tag).relList;assert.equal(list.supports('NOOPENER'),true);assert.equal(list.supports('stylesheet'),false);}
 const link=document.createElement('link');assert.equal(link.relList.supports('stylesheet'),true);assert.equal(link.relList.supports('noreferrer'),false);
 const sandbox=document.createElement('iframe').sandbox;assert.equal(sandbox.supports('ALLOW-SCRIPTS'),true);assert.equal(sandbox.supports('allow-pointer-locK'),false);assert.equal(sandbox.supports(''),false);assert.equal(sandbox.supports('x y'),false);
 for(const list of [link.classList,link.sizes,document.createElement('output').htmlFor])assert.throws(()=>list.supports('a'),TypeError);
 assert.throws(()=>sandbox.supports(),TypeError);assert.throws(()=>sandbox.supports(Symbol()),TypeError);
});
test('forwarding and stringification follow the list value contract',()=>{
 const {document}=createEnvironment();
 for(const [tag,property,attribute]of definitions){const el=document.createElement(tag),list=el[property];list.value='raw';const forwarded=[],rhs={toString(){throw Error('must forward raw');}};
  Object.defineProperty(list,'value',{set(value){forwarded.push(value);},configurable:true});el[property]=rhs;assert.equal(forwarded[0],rhs);assert.equal(String(list),'raw');assert.equal(el.getAttributeNS(null,attribute),'raw');
 }
 for(const tag of ['label','script','template']){const el=document.createElement(tag);el.htmlFor=null;assert.equal(el.htmlFor,'null');assert.equal(el.getAttributeNS(null,'for'),'null');}
});
test('interface construction ignores a poisoned Array iterator',()=>{
 const {document}=createEnvironment();const old=Array.prototype[Symbol.iterator];let hits=0,link,list;
 try{Array.prototype[Symbol.iterator]=function(){hits++;throw Error('iterator');};link=document.createElement('link');list=link.relList;list.value='a';}finally{Array.prototype[Symbol.iterator]=old;}
 assert.equal(hits,0);assert.equal(list.value,'a');
});
test('parsed cloned and adopted token interfaces retain real brands and independent lists',()=>{
 const {document,window}=createEnvironment('<label for="x"></label><link rel="one"><output for="a b"></output><iframe sandbox="allow-scripts"></iframe><svg><a rel="next"/></svg>');
 for(const [tag,property]of [['link','relList'],['output','htmlFor'],['iframe','sandbox']]){const original=document.querySelector(tag),copy=original.cloneNode();assert.equal(copy.constructor,original.constructor);assert.notEqual(copy[property],original[property]);assert.equal(copy[property].value,original[property].value);const foreign=document.implementation.createHTMLDocument('');foreign.adoptNode(copy);assert.equal(copy[property],copy[property]);}
 const xml=new window.DOMParser().parseFromString(`<root xmlns="${html}"><link rel="xml"/><label for="x"/></root>`,'application/xml');assert.ok(xml.querySelector('link') instanceof window.HTMLLinkElement);assert.equal(xml.querySelector('link').relList.value,'xml');assert.equal(xml.querySelector('label').htmlFor,'x');
 assert.ok(document.querySelector('svg a') instanceof window.SVGAElement);
});
test('native CSS admits real new interfaces but rejects cross-kind relabeling',()=>{
 const {document,window}=createEnvironment('<body><a></a><area><link><iframe></iframe><output></output><label></label><script></script><template></template><form></form><svg><a></a></svg></body>');
 const policy=JSON.parse(loadNativeCss().cssRuntimePolicyV1()).snapshot;createDefaultCssCapture().capture(document,policy);
 const text=document.createTextNode('text');document.body.append(text);Object.setPrototypeOf(text,window.HTMLLinkElement.prototype);assert.throws(()=>createDefaultCssCapture().capture(document,policy),/node kind mismatch/);
});
test('customized built-in token interfaces keep construction and backing semantics',()=>{
 const {document,window}=createEnvironment();
 class CustomLink extends window.HTMLLinkElement {constructor(){super();this.ready=true;}}
 window.customElements.define('x-token-link',CustomLink,{extends:'link'});
 const link=document.createElement('link',{is:'x-token-link'});
 assert.ok(link instanceof CustomLink);assert.equal(link.ready,true);link.relList.add('stylesheet');assert.equal(link.getAttribute('rel'),'stylesheet');
 const svgAnchor=document.createElementNS(svg,'a'),descriptor=Object.getOwnPropertyDescriptor(window.SVGAElement.prototype,'relList');
 assert.throws(()=>Reflect.apply(descriptor.get,document.createElement('a'),[]),TypeError);assert.equal(descriptor.get.call(svgAnchor),svgAnchor.relList);
});
