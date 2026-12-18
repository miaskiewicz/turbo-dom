import {createParserRequire} from './parser.mjs';
// Optional explicit backend. The default JS/WASM path never loads this binary.
const freeze=Object.freeze,own=Object.getOwnPropertyDescriptor;
let support;
function supportedPlatform(process) { return !(process.platform!=='darwin'||process.arch!=='arm64'||process.versions.modules!=='147'); }
function supportedTarget(process) { return !(!supportedPlatform(process)||process.versions.node!=='26.11.0'||process.versions.v8!=='14.6.202.34-node.37'||process.config.variables.v8_enable_pointer_compression!==0||process.config.variables.v8_enable_sandbox!==0); }
function validBinding(read,create,isNative) {
  return read('apiVersion')===2&&read('nodeModuleVersion')===147&&typeof create==='function'&&typeof isNative==='function';
}
function collectionFactory(require) {
  const module=require('./native-htmlcollection.cjs'),factory=own(module,'createHTMLCollection');
  if(!factory||!('value'in factory)||typeof factory.value!=='function'||factory.writable||factory.configurable)return null;
  return factory;
}
export function collectionHost() {
 if(support)return support;
 const require=createParserRequire();
 if(!require)return support=freeze({available:false,reason:'non-node-host'});
 try {
  const process=require('node:process');
  if(!supportedTarget(process))return support=freeze({available:false,reason:'prototype-target-unavailable'});
  const binding=require('../../native-collections/collection-host.node-v147.darwin-arm64.node');
  const read=name=>{const d=own(binding,name);return d&&'value'in d&&!d.writable&&!d.configurable?d.value:undefined;};
  const create=read('create'),isNative=read('isNative');
  if(!validBinding(read,create,isNative))return support=freeze({available:false,reason:'native-api-invalid'});
  const factory=collectionFactory(require);
  if(!factory)return support=freeze({available:false,reason:'native-api-invalid'});
  return support=freeze({available:true,backend:'public-v8-interceptors-v1',nodeAbi:'147',target:'darwin-arm64',nodeVersion:process.versions.node,v8Version:process.versions.v8,create,isNative,wrapHTMLCollection:factory.value});
 } catch {return support=freeze({available:false,reason:'native-payload-unavailable'});}
}

export function getCollectionHostSupport() {const host=collectionHost();return freeze(host.available?{available:true,backend:host.backend,nodeAbi:host.nodeAbi,target:host.target,nodeVersion:host.nodeVersion,v8Version:host.v8Version,interface:'HTMLCollection'}:{available:false,reason:host.reason});}
