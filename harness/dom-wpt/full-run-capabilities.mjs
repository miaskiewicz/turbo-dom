// Qualified default host check. No WPT fixture or opt-in option is used.
import assert from 'node:assert/strict';
import {createEnvironment,getObservableSupport,getCollectionHostSupport} from './npm-conformance-runtime.mjs';
import {parserAllowsOptionalNativeHost,getParserSelection} from '../../src/runtime/parser.mjs';
import {isNativeHTMLCollection} from '../../src/runtime/collections.mjs';
import {CONFORMANCE_ENV,CHROME_VERSION_ENV} from './conformance-mode.mjs';

const html='<!doctype html><body><span id="item"></span></body>';
for(const name of [CONFORMANCE_ENV,CHROME_VERSION_ENV,'TURBO_DOM_WPT_COLLECTION_BACKEND'])assert.equal(process.env[name],undefined,'qualified defaults reject '+name+' override');
function environment(mode,options) {
 const previous=process.env[CONFORMANCE_ENV];
 try {process.env[CONFORMANCE_ENV]=mode;return createEnvironment(html,options);}
 finally {if(previous===undefined)delete process.env[CONFORMANCE_ENV];else process.env[CONFORMANCE_ENV]=previous;}
}
const defaults=['chrome-158','spec'].map(mode=>({mode,env:environment(mode)}));
assert.equal(parserAllowsOptionalNativeHost(),true,'default parser must be the genuine built-in native parser');
assert.equal(getParserSelection().mode,'auto','no parser override may select the default run');
const support={promise:getObservableSupport(),collections:getCollectionHostSupport()};
assert.equal(support.promise.available,true,'qualified Promise payload is required for this run');
assert.equal(support.collections.available,true,'qualified collection payload is required for this run');
function pi(document){try{return document.createProcessingInstruction('\ufffd','').target==='\ufffd';}catch(error){assert.equal(error.name,'InvalidCharacterError');return false;}}
const rows=[];
for(const {mode,env}of defaults){
 const {window,document}=env,collection=document.children;
 assert.equal(env.conformance.id,mode);
 assert.equal(pi(document),mode==='spec');
 assert.equal(isNativeHTMLCollection(collection),true,'auto must select the genuine collection wrapper');
 assert.equal(isNativeHTMLCollection(Object.create(Object.getPrototypeOf(collection))),false,'a prototype copy must not gain the native brand');
 assert.equal(typeof window.Observable,'function','ordinary native-parser Window must expose its default Observable');
 let constructorReads=0;
 const promise=Promise.resolve('genuine-native-reaction');
 Object.defineProperty(promise,'constructor',{get(){constructorReads++;throw new Error('Promise constructor must not be read');}});
 const values=await window.Observable.from(promise).toArray();
 assert.deepEqual(values,['genuine-native-reaction']);
 assert.equal(constructorReads,0);
 const disabled=environment(mode,{observable:false,collectionBackend:'js'});
 assert.equal(typeof disabled.window.Observable,'undefined');
 assert.equal(isNativeHTMLCollection(disabled.document.children),false);
 assert.equal(isNativeHTMLCollection(document.children),true,'another environment must not change this backend');
 assert.equal(pi(document),mode==='spec','another environment must not change this policy');
 rows.push({mode,profile:env.conformance.id,piAccepted:pi(document),parser:'builtin-native',collectionBackend:'auto',genuineNativeCollection:true,prototypeCopyRejected:true,defaultObservable:true,promiseConstructorReads:constructorReads,reactionValues:values,explicitDisable:{observableAbsent:true,jsCollection:true},windowScope:'adapted Window; not a browser realm certification'});
}
for(const {mode,env}of defaults)assert.equal(pi(env.document),mode==='spec');
console.log(JSON.stringify({kind:'qualified default production capability controls; not WPT results',node:process.version,v8:process.versions.v8,nodeAbi:process.versions.modules,pointerCompression:process.config.variables.v8_enable_pointer_compression,sandbox:process.config.variables.v8_enable_sandbox,support,rows,limits:'Native-parser ordinary Windows on this exact host only. No WASM/injected/owned-global or foreign-platform execution claim.'},null,2));
