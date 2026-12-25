import {test} from 'node:test';
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {createEnvironment,getParser,setParser,DOMParser} from '../src/runtime/index.mjs';
const units=s=>Array.from({length:s.length},(_,i)=>s.charCodeAt(i));
function wire(rows){const out=[0x50493136,rows.length];for(const row of rows){const name=units(row.name??''),value=units(row.value??''),attrs=row.attrs??[];out.push(row.parent+1,row.type,row.ns??0,name.length,value.length,attrs.length,...name,...value);for(const attr of attrs){const n=units(attr.name??''),v=units(attr.value??'');out.push(attr.ns??0,n.length,v.length,...n,...v);}}return new Uint32Array(out);}
const documentWire=()=>wire([{parent:-1,type:9,value:'CSS1Compat'}, {parent:0,type:10,name:'html',attrs:[{value:''},{value:''}]}, {parent:0,type:7,name:'p',value:'\ud800'}, {parent:0,type:1,name:'html',ns:1}, {parent:3,type:1,name:'head',ns:1}, {parent:3,type:1,name:'body',ns:1}, {parent:5,type:3,value:'\udc00'}]);

test('UTF-16 document hydration preserves PI, doctype and reset', () => {
  const original=getParser(),source='<!doctype html><?p \ud800?><html><body>\udc00</body></html>';let calls=0;
  try {setParser({...original,parseHtmlPiDocumentUnits(input){calls++;assert.deepEqual(Array.from(input),units(source));return documentWire();}});
    const env=createEnvironment(source),doc=env.document;
    function check(){assert.equal(doc.compatMode,'CSS1Compat');assert.equal(doc.doctype.name,'html');assert.equal(doc.childNodes[1].data,'\ud800');assert.equal(doc.body.textContent,'\udc00');}
    check();env.reset();check();assert.equal(calls,1);
    const parsed=new DOMParser().parseFromString(source,'text/html');assert.equal(parsed.childNodes[1].data,'\ud800');assert.equal(parsed.body.textContent,'\udc00');
  } finally {setParser(original);}
});

test('invalid document wire cannot reset the existing document', () => {
  const original=getParser();try {setParser({...original,parseHtmlPiDocumentUnits(){return wire([{parent:-1,type:9,value:'CSS1Compat'},{parent:0,type:7,name:'p',value:'\ud800'}]);}});
    const env=createEnvironment('<!doctype html><body>old</body>'),window=env.window,body=env.document.body;window.testSentinel=37;assert.throws(()=>env.reset('<?p \ud800?>'));assert.equal(env.window,window);assert.equal(window.testSentinel,37);assert.equal(env.document.body,body);assert.equal(body.textContent,'old');env.reset();assert.equal(env.document.body.textContent,'old');
  } finally {setParser(original);}
});

test('real UTF-16 document parser matches pinned Chrome', async () => {
  const {readFile}=await import('node:fs/promises');
  const {rows}=JSON.parse(await readFile(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-html-pi-utf16-document/chrome-control.json',import.meta.url),'utf8'));
  function snap(n){return {type:n.nodeType,name:n.nodeName,value:n.nodeValue,ns:n.namespaceURI??null,attrs:n.nodeType===1?Array.from(n.attributes,a=>[a.name,a.value]):[],children:Array.from((n.localName==='template'?n.content:n).childNodes,snap)};}
  for(const expected of rows){const env=createEnvironment(expected.source,{url:'about:blank'}),doc=env.document;
    const result=d=>({source:expected.source,mode:d.compatMode,base:d.baseURI,doctype:d.doctype?[d.doctype.name,d.doctype.publicId,d.doctype.systemId]:null,nodes:Array.from(d.childNodes,snap)});
    assert.deepEqual(result(doc),expected);env.reset();assert.deepEqual(result(doc),expected);
    assert.deepEqual(result(new DOMParser().parseFromString(expected.source,'text/html')),expected);
  }
});

test('UTF-16 reset bypasses page storage hooks and preserves units', () => {
  const original=getParser(),source='<!doctype html><?p \ud800?><html><body>\udc00</body></html>';
  try {setParser({...original,parseHtmlPiDocumentUnits(){return documentWire();}});
    const env=createEnvironment('<!doctype html><body>old</body>'),doc=env.document,seen=[],backing={};
    for(const key of ['__kids','__cache','__version']){
      backing[key]=doc[key];Object.defineProperty(doc,key,{configurable:true,get(){return backing[key]},set(value){backing[key]=value;seen.push(key);if(key==='__kids')assert.equal(value[1].data,'\ud800');}});
    }
    env.reset(source);assert.deepEqual(seen,[]);assert.equal(doc.childNodes[1].data,'\ud800');assert.equal(doc.body.textContent,'\udc00');
  } finally {setParser(original);}
});

test('UTF-16 document reset does not run old custom elements or mutation observers', async () => {
  const source='<!doctype html><?p \ud800?><body><x-unit></x-unit><p>\udc00</p></body>';
  const env=createEnvironment('<!doctype html><body><span>old</span></body>'),{document,window}=env;
  const old=document.querySelector('span');let constructions=0,mutations=0;
  class XUnit extends window.HTMLElement {constructor(){super();constructions++;}}
  window.customElements.define('x-unit',XUnit);
  new window.MutationObserver(()=>{mutations++;}).observe(document,{childList:true,subtree:true});
  env.reset(source);await Promise.resolve();
  assert.equal(constructions,0);assert.equal(mutations,0);assert.notEqual(document.querySelector('p'),old);
  window.customElements.define('x-unit',XUnit);assert.equal(constructions,1);assert.equal(document.querySelector('p').textContent,'\udc00');
});


test('UTF-16 document keeps native CSS, base and declarative shadow on reset', () => {
  const code = `
    const assert = (await import('node:assert/strict')).default;
    const {createEnvironment} = await import('./src/runtime/index.mjs');
    const source = '<!doctype html><?p \\ud800?><html><head><base href="https://example.test/a/"><style>p:empty{color:rgb(1,2,3)}</style></head><body><p id="p"><?x?></p><div id="host"><template shadowrootmode="open"><span>\\udc00</span></template></div></body></html>';
    const env=createEnvironment(source,{cssBackend:'rust'}),d=env.document;
    const expected=JSON.parse((await import('node:fs')).readFileSync('./docs/evidence/dom-conformance-v0.8.11/npm-html-pi-utf16-document/integration-control.json','utf8')).result;
    function check(){assert.deepEqual({base:d.baseURI,color:env.window.getComputedStyle(d.querySelector('p')).color,shadow:d.querySelector('#host').shadowRoot.textContent,pi:d.childNodes[1].data},expected);}
    check();env.reset();check();env.reset(source);check();
  `;
  execFileSync(process.execPath,['--input-type=module','-e',code],{cwd:new URL('..',import.meta.url),timeout:30000,env:{...process.env,TURBO_DOM_PARSER:'native'}});
});

test('UTF-16 document providers fail closed without invoking getters or oversized calls', () => {
  const original=getParser();let calls=0;
  try {
    const provider={...original};Object.defineProperty(provider,'parseHtmlPiDocumentUnits',{get(){calls++;throw new Error('getter called');}});setParser(provider);
    assert.throws(()=>createEnvironment('<body>\ud800</body>'),/Exact UTF-16 parser unavailable/);assert.equal(calls,0);
    assert.doesNotThrow(()=>createEnvironment('<body>valid</body>'));assert.equal(calls,0);
    Object.defineProperty(provider,'parseHtmlPiDocumentUnits',{value(){calls++;throw new Error('oversized provider called');},configurable:true});
    assert.throws(()=>createEnvironment('<body>\ud800'+('x'.repeat(8*1024*1024))+'</body>'),RangeError);assert.equal(calls,0);
  } finally {setParser(original);}
});

test('UTF-16 document construction avoids poisoned prototype setters', () => {
  const env=createEnvironment('<!doctype html><body>old</body>');
  const NodeProto=env.window.Node.prototype,ElementProto=env.window.Element.prototype,DocumentProto=env.window.Document.prototype;
  const fields=[[NodeProto,'ownerDocument'],[NodeProto,'parentNode'],[NodeProto,'__kids'],[ElementProto,'localName'],[ElementProto,'__attrs'],[DocumentProto,'__version']];
  const saved=fields.map(([obj,key])=>Object.getOwnPropertyDescriptor(obj,key));let calls=0;
  try {
    for(const [obj,key] of fields)Object.defineProperty(obj,key,{configurable:true,set(){calls++;throw new Error('prototype setter');}});
    env.reset('<!doctype html><?p \ud800?><body><template><span>\udc00</span></template></body>');
    assert.equal(calls,0);assert.equal(env.document.querySelector('template').content.textContent,'\udc00');
  } finally {fields.forEach(([obj,key],i)=>{if(saved[i])Object.defineProperty(obj,key,saved[i]);else delete obj[key];});}
});

test('UTF-16 reset keeps old wrappers and uses a separate template document', () => {
  const base=createEnvironment('<!doctype html><body><p>old</p></body>'),oldBase=base.document.querySelector('p'),childrenBase=base.document.body.children;
  base.reset('<!doctype html><body><template><span>new</span></template></body>');
  const env=createEnvironment('<!doctype html><body><p>old</p></body>'),doc=env.document,old=doc.querySelector('p'),children=doc.body.children;
  env.reset('<!doctype html><?p \ud800?><body><template><span>\udc00</span></template></body>');
  const template=doc.querySelector('template'),span=template.content.firstChild;
  assert.equal(old.textContent,oldBase.textContent);assert.equal(children.item(0)===old,childrenBase.item(0)===oldBase);assert.equal(span.textContent,'\udc00');
  assert.equal(span.ownerDocument,template.content.ownerDocument);assert.notEqual(span.ownerDocument,doc);
});

test('invalid document trees cannot replace the existing document', () => {
  const original=getParser(), doc={parent:-1,type:9,value:'CSS1Compat'}, html={parent:0,type:1,name:'html',ns:1};
  const bad=[
    wire([{...doc,value:'invalid'},html]),
    wire([doc,{...html,name:'svg'}]),
    wire([doc,{...html,ns:2}]),
    wire([doc,html,html]),
    wire([doc,{parent:0,type:3,value:'bad'},html]),
    wire([doc,html,{parent:0,type:10,name:'html',attrs:[{value:''},{value:''}]}]),
    wire([doc,{parent:0,type:10,name:'html',attrs:[{name:'bad',value:''},{value:''}]},html]),
    wire([doc,{parent:0,type:9,value:'CSS1Compat'},html]),
  ];
  const env=createEnvironment('<!doctype html><body>old</body>'),body=env.document.body;
  try {
    for (const value of bad) {
      setParser({...original,parseHtmlPiDocumentUnits(){return value;}});
      assert.throws(()=>env.reset('<?p \ud800?>'),TypeError);
      assert.equal(env.document.body,body); assert.equal(body.textContent,'old');
    }
  } finally {setParser(original);}
});
