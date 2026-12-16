import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
const require=createRequire(process.env.PLAYWRIGHT_CORE_PATH?process.env.PLAYWRIGHT_CORE_PATH+'/package.json':import.meta.url);
const option=Object.fromEntries(process.argv.slice(2).map(arg=>{const [key,...rest]=arg.split('=');return [key.slice(2),rest.join('=')]}));
if(!option.chrome||!option.out)throw Error('Use --chrome=PATH --out=NEW_FILE');
const sha=bytes=>createHash('sha256').update(bytes).digest('hex'),binarySha=sha(readFileSync(option.chrome));
if(binarySha!=='61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97')throw Error('Chrome pin mismatch');
const {chromium}=require('playwright-core');const b=await chromium.launch({executablePath:option.chrome,headless:true,args:['--use-mock-keychain','--password-store=basic']});
try{const p=await b.newPage();if(b.version()!=='158.0.8127.88')throw Error('Chrome version mismatch');writeFileSync(option.out,JSON.stringify({schema:1,version:b.version(),chromeExecutableSha256:binarySha,collector:{path:'scripts/storage-event-capture-chrome-control.mjs',sha256:sha(readFileSync(new URL(import.meta.url)))},observed:await p.evaluate(()=>{
 const BaseEvent=Event,CapturedStorage=StorageEvent,target=document.createElement('button');document.body.append(target);
 globalThis.StorageEvent=function FakeStorageEvent(){};
 const first=document.createEvent('StorageEvent');
 first.initStorageEvent('captured',true,true,'key','old','new','https://example.test/');
 let received=false;target.addEventListener('captured',event=>{received=event===first},{once:true});
 const firstValid=first.constructor===CapturedStorage&&first instanceof BaseEvent&&!(first instanceof StorageEvent)&&first.key==='key'&&first.oldValue==='old'&&first.newValue==='new'&&target.dispatchEvent(first)&&received;
 globalThis.StorageEvent=class StorageEvent extends BaseEvent{};
 const second=document.createEvent('StorageEvent');
 return {fakeReplacementKeepsCaptured:firstValid,subclassReplacementKeepsCaptured:second.constructor===CapturedStorage&&second instanceof CapturedStorage&&!(second instanceof StorageEvent)};
})},null,2)+'\n',{flag:'wx'});}finally{await b.close()}
