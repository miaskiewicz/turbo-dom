import { processTarget } from './promise-host-target.mjs';

import { createParserRequire } from './parser.mjs';

function discoverHost() {
  const require=createParserRequire();
  if(!require)return;
  try {
    const process=require('node:process');
    const {fileURLToPath,URL:URLValue}=require('node:url');
    const {isPromise}=require('node:util/types');
    return {createRequire:()=>require,process,fileURLToPath,URLValue,isPromise};
  } catch { /* No genuine Node reaction host. */ }
}

const unavailable = (reason, details = {}) => Object.freeze({available:false,reason,...details});
function isNodeHost(platform) {
  return platform && platform.process && typeof platform.createRequire === 'function' &&
    typeof platform.fileURLToPath === 'function' && typeof platform.URLValue === 'function';
}
function supportedNativeBuild(process) {
  try {
    const variables=process.config.variables;
    return variables.v8_enable_pointer_compression===0 && variables.v8_enable_sandbox===0;
  } catch { return false; }
}
function nativeLocation(process) {
  let target;
  try { target = processTarget(process); }
  catch { return unavailable('native-target-unavailable'); }
  if (!target) return unavailable('unsupported-native-target');
  const nodeAbi = process.versions?.modules;
  if (typeof nodeAbi !== 'string' || !/^[0-9]+$/.test(nodeAbi)) return unavailable('unknown-node-abi');
  if(nodeAbi==='147' && !supportedNativeBuild(process)) return unavailable('unsupported-native-build',{nodeAbi,target});
  return {__proto__:null,nodeAbi,target};
}
function errorCode(error) {
  try { const code=error?.code; return typeof code==='string'?code:undefined; } catch { return undefined; }
}
function nativeExport(binding,name) {
  const descriptor=Object.getOwnPropertyDescriptor(binding,name);
  if(!descriptor || !Object.hasOwn(descriptor,'value') || descriptor.writable || descriptor.configurable)return undefined;
  return descriptor.value;
}
function validateBinding(binding, isPromise, location) {
  let apiVersion, nodeModuleVersion, speciesFree, attach;
  try {
    apiVersion=nativeExport(binding,'apiVersion');nodeModuleVersion=nativeExport(binding,'nodeModuleVersion');
    speciesFree=nativeExport(binding,'speciesFree');attach=nativeExport(binding,'attach');
  }
  catch { return unavailable('native-api-invalid',location); }
  if (apiVersion !== 1 || nodeModuleVersion !== +location.nodeAbi ||
      speciesFree !== true || typeof attach !== 'function' || typeof isPromise !== 'function') {
    return unavailable('species-free-api-unavailable',location);
  }
  return Object.freeze({available:true,backend:'public-v8-promise-then',react:attach,isPromise,...location});
}
function loadNative(platform, location) {
  let binding;
  try {
    const path = new platform.URLValue(`../../native-promise/promise-host.node-v${location.nodeAbi}.${location.target}.node`, import.meta.url);
    binding = platform.createRequire(import.meta.url)(platform.fileURLToPath(path));
  } catch (error) {
    return unavailable('native-payload-unavailable',{code:errorCode(error),...location});
  }
  return validateBinding(binding,platform.isPromise,location);
}
export function loadPromiseHost(platform = discoverHost()) {
  if (!isNodeHost(platform)) return unavailable('non-node-host');
  const location=nativeLocation(platform.process);
  return location.available===false?location:loadNative(platform,location);
}

let capability;
export function promiseHost() { return capability ??= loadPromiseHost(); }
