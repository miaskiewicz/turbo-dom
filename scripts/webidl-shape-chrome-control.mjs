import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
const args=Object.fromEntries(process.argv.slice(2).map(value=>{const [key,...rest]=value.split('=');return [key.slice(2),rest.join('=')];}));
if(!args.chrome||!args.out||!process.env.PLAYWRIGHT_CORE_PATH)throw Error('Use --chrome=PATH --out=NEW_FILE and PLAYWRIGHT_CORE_PATH');
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const executableSha=sha(readFileSync(args.chrome));
if(executableSha!=='61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97')throw Error('Chrome executable pin mismatch');
const require=createRequire(resolve(process.env.PLAYWRIGHT_CORE_PATH,'package.json'));
const {chromium}=require('playwright-core');
const launch={executablePath:args.chrome,headless:true,args:['--use-mock-keychain','--password-store=basic']};
const browser=await chromium.launch(launch);
try {
 if(browser.version()!=='158.0.8127.88')throw Error('Chrome version pin mismatch');
 const page=await browser.newPage();
 const observed=await page.evaluate(()=>{
  let pi;
  try{const value=new ProcessingInstruction('probe','a="b"');pi={length:ProcessingInstruction.length,error:null,target:value.target,data:value.data};}
  catch(error){pi={length:ProcessingInstruction.length,error:error.name};}
  const field=Object.getOwnPropertyDescriptor(Document.prototype,Symbol.unscopables);
  return {pi,unscopables:field?{present:true,keys:Object.keys(field.value).sort(),writable:field.writable,enumerable:field.enumerable,configurable:field.configurable}:{present:false}};
 });
 const report={schema:1,chromeVersion:browser.version(),chromeExecutableSha256:executableSha,documentUnscopablesObservation:observed.unscopables,collector:{path:'scripts/webidl-shape-chrome-control.mjs',sha256:sha(readFileSync(new URL(import.meta.url)))},launch:{headless:launch.headless,args:launch.args},controls:[
  {id:'pi-constructor',test:{kind:'direct',id:'pi-constructor'},standardExpected:{length:1,error:null,target:'probe',data:'a="b"'},chromeObserved:observed.pi},

 ]};
 writeFileSync(args.out,JSON.stringify(report,null,2)+'\n',{flag:'wx'});
}finally{await browser.close();}
