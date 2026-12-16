import {test} from 'node:test';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import assert from 'node:assert/strict';
import {createEnvironment,getXPathSupport,Node,Element} from '../src/runtime/index.mjs';
import {CharacterData} from '../src/runtime/dom.mjs';
const HTML='<body><section id="scope"><p data-key="one">alpha</p><p data-key="two">beta<b>nested</b></p></section><p>outside</p>';
const rows=result=>Array.from({length:result.snapshotLength},(_,i)=>{const n=result.snapshotItem(i);return [n.nodeType,n.nodeName,n.textContent]});
for(const domConformance of ['chrome-158','spec']){
 test(`${domConformance}: XPath location paths axes scalars and genuine nodes`,()=>{
  const {document:d,window:w}=createEnvironment(HTML,{domConformance}),scope=d.getElementById('scope'),evaluate=(s,node=scope,type=7)=>d.evaluate(s,node,null,type,null);
  for(const [source,wanted]of [['/html/body/section/p',[[1,'P','alpha'],[1,'P','betanested']]],['p',[[1,'P','alpha'],[1,'P','betanested']]],['p[2]',[[1,'P','betanested']]],['p/@data-key',[[2,'data-key','one'],[2,'data-key','two']]],['p[1] | p[2]/b',[[1,'P','alpha'],[1,'B','nested']]],['p[2]/preceding-sibling::p',[[1,'P','alpha']]],['p[1]/following::p',[[1,'P','betanested'],[1,'P','outside']]],['p[2]/b/preceding::p',[[1,'P','alpha']]]])assert.deepEqual(rows(evaluate(source)),wanted,source);
  assert.equal(evaluate('count(p)',scope,1).numberValue,2);assert.equal(evaluate('string(p[2])',scope,2).stringValue,'betanested');assert.equal(evaluate("boolean(p[@data-key='two'])",scope,3).booleanValue,true);
  assert.equal(evaluate('p/@data-key').snapshotItem(0),scope.firstChild.getAttributeNode('data-key'));
  assert.equal(evaluate('p[1]/text()',scope,9).singleNodeValue,scope.firstChild.firstChild);
  assert.equal(evaluate('//non-span',scope,9).singleNodeValue,null);assert.equal(evaluate('//b',scope,9).singleNodeValue,scope.querySelector('b'));
  const expression=d.createExpression('p[1]',null);assert.ok(expression instanceof w.XPathExpression);assert.equal(expression.evaluate(scope,9,null).singleNodeValue,scope.firstChild);
 });
 test(`${domConformance}: result snapshots and mutation-invalidated iterators`,()=>{
  const {document:d,window:w}=createEnvironment(HTML,{domConformance}),scope=d.getElementById('scope'),p=scope.firstChild,iterator=d.evaluate('p',scope,null,5),snapshot=d.evaluate('p',scope,null,7);
  assert.equal(iterator.invalidIteratorState,false);assert.equal(iterator.iterateNext(),p);p.setAttribute('data-key','changed');assert.equal(iterator.invalidIteratorState,true);assert.throws(()=>iterator.iterateNext(),{name:'InvalidStateError'});
  p.remove();assert.equal(snapshot.snapshotLength,2);assert.equal(snapshot.snapshotItem(0),p);assert.equal(snapshot.snapshotItem(2),null);assert.equal(snapshot.snapshotItem(-1),null);assert.equal(snapshot.invalidIteratorState,false);
  const next=d.evaluate('p',scope,null,4);next.iterateNext().firstChild.data='changed';assert.equal(next.invalidIteratorState,true);
  const other=createEnvironment('<body>',{domConformance});const third=d.evaluate('p',scope,null,4);other.document.body.append(other.document.createElement('i'));assert.equal(third.invalidIteratorState,false);other.document.adoptNode(scope.firstChild);assert.equal(third.invalidIteratorState,true);
  for(const [source,type] of [['1',1],["'x'",2],['true()',3],['//missing',4]])assert.equal(d.evaluate(source,d).resultType,type);
  const evaluator=new w.XPathEvaluator();assert.equal(evaluator.evaluate('count(//p)',d,null,1).numberValue,1);assert.equal(evaluator.createNSResolver(d),d);assert.equal(evaluator.createExpression('true()').evaluate(d).booleanValue,true);
 });
 test(`${domConformance}: foreign namespaces compile-time callbacks and nested reentry`,()=>{
  const {document:d}=createEnvironment('<body>',{domConformance}),upper=d.createElementNS('urn:Case','x:Upper'),lower=d.createElementNS('urn:Case','x:upper');d.body.append(upper,lower);upper.setAttributeNS('urn:Attr','a:Key','value');let calls=0;
  const expression=d.createExpression('x:Upper/@a:Key',prefix=>{calls++;assert.equal(d.evaluate('count(//*)',d,null,1).numberValue,5);return prefix==='x'?'urn:Case':'urn:Attr'});
  assert.equal(calls,2);assert.equal(expression.evaluate(d.body,9).singleNodeValue,upper.getAttributeNodeNS('urn:Attr','Key'));assert.equal(calls,2);
  assert.equal(d.evaluate('x:upper',d.body,()=> 'urn:Case',7).snapshotItem(0),lower);assert.equal(d.evaluate('Upper',d.body,null,7).snapshotLength,0);
  const resolver={lookupNamespaceURI(prefix){assert.equal(this,resolver);return prefix==='x'?'urn:Case':null}};assert.equal(d.evaluate('x:Upper',d.body,resolver,9).singleNodeValue,upper);assert.throws(()=>d.createExpression('unknown:node'),{name:'NamespaceError'});
 });
}

test('private provider callables and records cannot escape through constructor properties',()=>{
 const {document:d,window:w}=createEnvironment(HTML),result=d.evaluate('//p',d,null,9),expression=d.createExpression('//p'),evaluator=new w.XPathEvaluator();
 for(const fn of [d.evaluate,d.createExpression,w.XPathResult,w.XPathExpression,w.XPathEvaluator,Object.getOwnPropertyDescriptor(w.XPathResult.prototype,'singleNodeValue').get,w.XPathResult.prototype.iterateNext,w.XPathExpression.prototype.evaluate,w.XPathEvaluator.prototype.evaluate])assert.equal(fn.constructor,Function);
 for(const value of [result,expression,evaluator])assert.deepEqual(Reflect.ownKeys(value),[]);
 assert.equal(result.constructor.constructor('return globalThis')(),globalThis);
});
test('private provider and npm snapshots bypass late page intrinsic and node hooks',()=>{
 const {document:d}=createEnvironment(HTML),scope=d.getElementById('scope');void d.evaluate; // backend stays lazy until the first evaluation.
 const map=Array.prototype.map,get=WeakMap.prototype.get,reflectGet=Reflect.get,slice=String.prototype.slice;let count=0,result;
 try {Array.prototype.map=WeakMap.prototype.get=Reflect.get=String.prototype.slice=()=>{count++;throw Error('guest')};result=d.evaluate('count(p)',scope,null,1).numberValue;}
 finally {Array.prototype.map=map;WeakMap.prototype.get=get;Reflect.get=reflectGet;String.prototype.slice=slice;}
 assert.equal(result,2);assert.equal(count,0);
 for(const node of [d,scope,scope.firstChild,scope.firstChild.firstChild])for(const key of ['nodeType','nodeName','localName','namespaceURI','parentNode','childNodes','attributes','nodeValue'])Object.defineProperty(node,key,{get(){throw Error('public node hook')},configurable:true});
 assert.equal(d.evaluate('count(p)',scope,null,1).numberValue,2);assert.equal(d.evaluate('string(p[1])',scope,null,2).stringValue,'alpha');
});
test('XPath support and unsupported/malformed API inputs stay explicit',()=>{
 const support=getXPathSupport();assert.equal(support.available,true);assert.equal(support.backend,'node-private-context');assert.equal(Object.isFrozen(support),true);
 const {document:d,window:w}=createEnvironment(HTML),scope=d.getElementById('scope'),snapshot=d.evaluate('p',scope,null,7),expression=d.createExpression('p'),evaluator=new w.XPathEvaluator();
 for(const [run,name]of [[()=>d.evaluate('p[',scope,null,7),'SyntaxError'],[()=>d.evaluate('p',scope,null,42),'TypeError'],[()=>d.evaluate('count(p)',scope,null,7),'TypeError'],[()=>d.evaluate.call({},'p',scope),'TypeError'],[()=>d.evaluate('p',{nodeType:1}),'TypeError'],[()=>w.XPathExpression.prototype.evaluate.call({},scope),'TypeError'],[()=>w.XPathResult.prototype.snapshotItem.call({},0),'TypeError'],[()=>snapshot.numberValue,'TypeError'],[()=>snapshot.iterateNext(),'TypeError'],[()=>snapshot.snapshotItem(),'TypeError'],[()=>new w.XPathResult(),'TypeError'],[()=>new w.XPathExpression(),'TypeError'],[()=>expression.evaluate(d.createDocumentFragment()),'NotSupportedError'],[()=>d.createExpression('$variable'),'SyntaxError'],[()=>d.createExpression('unknown()'),'SyntaxError'],[()=>d.createExpression('p',{}),'TypeError'],[()=>d.evaluate(),'TypeError'],[()=>d.createExpression(),'TypeError'],[()=>expression.evaluate(),'TypeError'],[()=>evaluator.evaluate(),'TypeError'],[()=>evaluator.createExpression(),'TypeError'],[()=>evaluator.createNSResolver(),'TypeError'],[()=>w.XPathEvaluator.prototype.evaluate.call({},'p',scope),'TypeError'],[()=>d.createNSResolver(),'TypeError'],[()=>d.evaluate('p',new Node(d)),'NotSupportedError'],[()=>d.evaluate('p',new CharacterData(d,'')),'NotSupportedError']])assert.throws(run,{name},String(run));
 assert.equal(d.createNSResolver(scope),scope);
 const marker={};assert.throws(()=>d.createExpression('x:p',()=>{throw marker}),error=>error===marker);
 let touched=0;const bad=new Element(d,{get length(){touched++;return 1}},'');assert.throws(()=>d.evaluate('.',bad),{name:'TypeError'});assert.equal(touched,0);
});

test('derived documents and borrowed XPath methods retain source interface ownership',()=>{
 const a=createEnvironment('<body><i/>'),b=createEnvironment('<body><b/>',{domConformance:'spec'}),A=a.window,B=b.window;
 for(const doc of [new A.Document(),a.document.implementation.createHTMLDocument(),a.document.implementation.createDocument(null,'root')]){
  const result=doc.evaluate('true()',doc);assert.ok(result instanceof A.XPathResult);assert.equal(result instanceof B.XPathResult,false);
 }
 const borrowed=A.Document.prototype.evaluate.call(b.document,'//b',b.document,null,9);
 assert.ok(borrowed instanceof B.XPathResult);assert.equal(borrowed.singleNodeValue,b.document.querySelector('b'));
 const expression=a.document.createExpression('//b');assert.ok(expression.evaluate(b.document,9) instanceof A.XPathResult);
 const evaluator=new A.XPathEvaluator();assert.ok(B.XPathEvaluator.prototype.evaluate.call(evaluator,'true()',b.document) instanceof A.XPathResult);
 const template=a.document.createElement('template');template.innerHTML='<i/>';assert.ok(template.content.ownerDocument.evaluate('true()',template.content.ownerDocument) instanceof A.XPathResult);
 const iterator=a.document.evaluate('//i',a.document);a.reset('<body><strong/>');assert.equal(iterator.invalidIteratorState,true);assert.throws(()=>iterator.iterateNext(),{name:'InvalidStateError'});
});
test('fragment shadow detached and attribute contexts follow real parent trees',()=>{
 const {document:d}=createEnvironment('<body><span id="outside">doc</span><div id="host"/>');
 const host=d.getElementById('host'),root=host.attachShadow({mode:'closed'});root.innerHTML='<span id="inside">shadow</span>';const inside=root.firstChild;
 assert.equal(d.evaluate('/*',inside,null,9).singleNodeValue,inside);assert.equal(d.evaluate("id('inside')",inside,null,9).singleNodeValue,inside);assert.equal(d.evaluate("id('outside')",inside,null,9).singleNodeValue,null);
 const fragment=d.createDocumentFragment(),child=d.createElement('span');fragment.append(child);assert.equal(d.evaluate('/*',child,null,9).singleNodeValue,child);assert.equal(d.evaluate("id('outside')",child,null,9).singleNodeValue,d.getElementById('outside'));
 const detached=d.createElement('section');detached.innerHTML='<i>child</i>';assert.equal(d.evaluate('/*',detached.firstChild,null,9).singleNodeValue,detached.firstChild);assert.equal(d.evaluate('ancestor::*',detached.firstChild,null,9).singleNodeValue,detached);
 detached.setAttribute('x','value');const attr=detached.getAttributeNode('x');assert.equal(d.evaluate('string(.)',attr,null,2).stringValue,'value');assert.equal(d.evaluate('parent::*',attr,null,9).singleNodeValue,detached);assert.equal(d.evaluate('self::*',attr,null,9).singleNodeValue,null);assert.equal(d.evaluate('self::node()',attr,null,9).singleNodeValue,attr);assert.equal(d.evaluate('namespace::*',detached,null,7).snapshotLength,0);
 const xml=new (createEnvironment('<body>').window.DOMParser)().parseFromString('<r><![CDATA[cdata]]><!--comment--><?target data?></r>','application/xml');
 assert.equal(xml.evaluate('string(r/text())',xml,null,2).stringValue,'cdata');assert.equal(xml.evaluate('string(r/comment())',xml,null,2).stringValue,'comment');assert.equal(xml.evaluate('string(r/processing-instruction())',xml,null,2).stringValue,'data');
});
test('topology expression and lazy value budgets reject excess without mutation',()=>{
 const {document:d}=createEnvironment('<body><p/>'),p=d.querySelector('p');p.textContent='x'.repeat(1048576);
 assert.equal(d.evaluate('count(p)',d.body,null,1).numberValue,1);assert.throws(()=>d.evaluate('string(p)',d.body,null,2),{name:'NotSupportedError'});assert.equal(p.firstChild.length,1048576);
 for(const source of ['x'.repeat(4097),'1+'.repeat(130)+'1','('.repeat(33)+'1'+')'.repeat(33)])assert.throws(()=>d.createExpression(source),{name:'NotSupportedError'});
 const many=d.createElement('section');for(let i=0;i<4097;i++)many.appendChild(d.createElement('i'));assert.throws(()=>d.evaluate('*',many,null,7),{name:'NotSupportedError'});
 const deep=d.createElement('section');let leaf=deep;for(let i=0;i<130;i++){const next=d.createElement('i');leaf.appendChild(next);leaf=next;}assert.throws(()=>d.evaluate('.',leaf,null,9),{name:'NotSupportedError'});
 const attrs=d.createElement('section');for(let i=0;i<4097;i++)attrs.setAttribute('x'+i,'v');assert.throws(()=>d.evaluate('@*',attrs,null,7),{name:'NotSupportedError'});
 const metadata=d.createElementNS('u'.repeat(1048577),'n');assert.throws(()=>d.evaluate('.',metadata,null,9),{name:'NotSupportedError'});
 assert.equal(d.evaluate('1+1',d,null,1).numberValue,2);
});

test('XPath language function reads native namespaced attributes without page hooks',()=>{
 const {document:d}=createEnvironment('<body><section><p/></section>'),section=d.querySelector('section'),p=d.querySelector('p');
 assert.equal(d.evaluate("lang('en')",p,null,3).booleanValue,false);section.setAttributeNS('http://www.w3.org/XML/1998/namespace','xml:lang','en-US');
 assert.equal(d.evaluate("lang('en')",p,null,3).booleanValue,true);assert.equal(d.evaluate("lang('fr')",p,null,3).booleanValue,false);
});
test('private VM deadline rejects runaway resolvers with public errors and recovers',()=>{
 const {document:d}=createEnvironment('<body>');let error;
 try{d.createExpression('x:i',()=>{while(true){}})}catch(value){error=value}
 assert.equal(error.name,'NotSupportedError');assert.ok(error instanceof DOMException);assert.equal(error.constructor.constructor,Function);assert.match(error.message,/1000ms deadline/);assert.equal(d.evaluate('1+1',d,null,1).numberValue,2);
 const marker=new Proxy({},{getPrototypeOf(){assert.fail('error prototype hook')},getOwnPropertyDescriptor(){assert.fail('error descriptor hook')}});
 assert.throws(()=>d.createExpression('x:i',()=>{throw marker}),value=>value===marker);
});

test('namespace conversion exceptions and mutations happen before the snapshot',()=>{
 const {document:d,window:w}=createEnvironment('<body>'),node=d.createElementNS('urn:test','x:item');
 const result=d.evaluate('x:item',d.body,{lookupNamespaceURI(prefix){assert.equal(prefix,'x');d.body.append(node);return 'urn:test'}},9);assert.equal(result.singleNodeValue,node);
 const marker={};assert.throws(()=>d.createExpression({toString(){throw marker}}),value=>value===marker);assert.throws(()=>d.createExpression('x:item',{get lookupNamespaceURI(){throw marker}}),value=>value===marker);assert.throws(()=>d.createExpression(Symbol()),TypeError);
 assert.throws(()=>d.evaluate('.',d,null,Symbol()),TypeError);assert.throws(()=>d.evaluate('.',d,null,{valueOf(){throw marker}}),value=>value===marker);
 assert.throws(()=>w.XPathEvaluator.prototype.createNSResolver.call({},d),TypeError);assert.throws(()=>w.XPathEvaluator.prototype.createExpression.call({},'.'),TypeError);
 for(const [name,length]of [['evaluate',2],['createExpression',1],['createNSResolver',1]]){assert.equal(d[name].length,length);assert.equal(Object.getOwnPropertyDescriptor(Object.getPrototypeOf(Object.getPrototypeOf(d)),name)?.enumerable??Object.getOwnPropertyDescriptor(Object.getPrototypeOf(d),name)?.enumerable,true);}
});
test('snapshot metadata never calls page JSON hooks',()=>{
 const {document:d}=createEnvironment('<body><span>x</span>');for(const n of [d,d.documentElement,d.head,d.body,d.querySelector('span')]){void n.childNodes;void n.attributes;}let calls=0,value;
 Object.defineProperty(Object.prototype,'toJSON',{configurable:true,value(){calls++;throw Error('toJSON')}});
 try{value=d.evaluate('count(//span)',d,null,1).numberValue;}finally{delete Object.prototype.toJSON;}
 assert.equal(value,1);assert.equal(calls,0);
});

test('real bounded XPath behavior matches fresh Chrome while two unsupported admissions stay visible',()=>{
 const source=readFileSync(new URL('./fixtures/npm-xpath-probe.js',import.meta.url),'utf8'),probe=(0,eval)(source),oracle=JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-xpath-engine/chrome-158-runtime-v1.json',import.meta.url),'utf8'));
 assert.equal(createHash('sha256').update(source).digest('hex'),oracle.probeSha256);assert.equal(oracle.browser,'158.0.8127.88');assert.equal(oracle.chromeExecutableSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
 assert.deepEqual(oracle.result.errors,['SyntaxError',null,'TypeError','NamespaceError',null,'SyntaxError','NotSupportedError','TypeError','TypeError']);
 for(const domConformance of ['chrome-158','spec']){
  const actual=probe(createEnvironment('<body>',{domConformance}).window);
  for(const key of ['pathRows','scalars','nullable','attributes','inferred','compiled','evaluated','mutation','namespaces','shadow'])assert.deepEqual(actual[key],oracle.result[key],key);
  // Existing native policy rejects result types beyond 0..9 and variable compilation.
  assert.deepEqual(actual.errors,['SyntaxError','TypeError','TypeError','NamespaceError','SyntaxError','SyntaxError','NotSupportedError','TypeError','TypeError']);
  assert.notEqual(actual.errors[1],oracle.result.errors[1]);assert.notEqual(actual.errors[4],oracle.result.errors[4]);
 }
});

test('cold attribute materialization does not read inherited descriptor accessors',()=>{
 const {document:d}=createEnvironment('<body><p x="v">text</p>');let calls=0,value;
 Object.defineProperty(Object.prototype,'get',{__proto__:null,configurable:true,get(){calls++;throw Error('descriptor hook')}});
 try{value=d.evaluate('string(//p/@x)',d,null,2).stringValue;}finally{delete Object.prototype.get;}
 assert.equal(value,'v');assert.equal(calls,0);
});

test('provider failures never reach public exception hasInstance or guest proxy hooks',()=>{
 const {document:d}=createEnvironment('<body>');let calls=0,error;
 Object.defineProperty(DOMException,Symbol.hasInstance,{configurable:true,value(){calls++;return false}});
 try{d.evaluate("sum('not-a-node-set')",d,null,1);}catch(value){error=value;}finally{delete DOMException[Symbol.hasInstance];}
 assert.equal(calls,0);assert.equal(error.name,'NotSupportedError');assert.ok(error instanceof DOMException);assert.equal(error.constructor.constructor,Function);
 const proxy=new Proxy({},{get(){assert.fail('error getter')},getPrototypeOf(){assert.fail('error prototype')},getOwnPropertyDescriptor(){assert.fail('error descriptor')}});
 assert.throws(()=>d.evaluate('.',d,null,{valueOf(){throw proxy}}),value=>value===proxy);
 assert.throws(()=>d.evaluate('.',d,null,Symbol()),TypeError);
});

test('provider initialization is lazy and reused across reset and derived documents',()=>{
 const runtime=new URL('../src/runtime/index.mjs',import.meta.url).href;
 const program=`import {createRequire} from 'node:module';const require=createRequire(import.meta.url),vm=require('node:vm'),fs=require('node:fs'),create=vm.createContext,read=fs.readFileSync;let contexts=0,providers=0;vm.createContext=(...args)=>{contexts++;return Reflect.apply(create,vm,args)};fs.readFileSync=(...args)=>{if(String(args[0]).endsWith('/src/vendor/xpath.cjs'))providers++;return Reflect.apply(read,fs,args)};const {createEnvironment,getXPathSupport}=await import(${JSON.stringify(runtime)});const a=createEnvironment('<body>'),b=createEnvironment('<body>');getXPathSupport();const cold=[contexts,providers];a.document.evaluate('1',a.document);const first=[contexts,providers];a.document.evaluate('2',a.document);const derived=a.document.implementation.createHTMLDocument();derived.evaluate('3',derived);a.reset('<body><i/>');a.document.evaluate('4',a.document);const reused=[contexts,providers];b.document.evaluate('5',b.document);console.log(JSON.stringify({cold,first,reused,other:[contexts,providers]}));`;
 const run=spawnSync(process.execPath,['--input-type=module','-e',program],{encoding:'utf8',timeout:10000});assert.equal(run.status,0,run.stderr);assert.deepEqual(JSON.parse(run.stdout),{cold:[0,0],first:[1,1],reused:[1,1],other:[2,2]});
});

test('error data reads ignore inherited value and accessor message fields',()=>{
 const {document:d}=createEnvironment('<body>'),marker=new Error();let calls=0,provider,converted,original;
 Object.defineProperty(marker,'message',{__proto__:null,configurable:true,get(){calls++;throw Error('message hook')}});
 Object.defineProperty(Object.prototype,'value',{__proto__:null,configurable:true,get(){calls++;throw Error('inherited descriptor value')}});
 try{
  try{d.evaluate("sum('x')",d,null,1)}catch(error){provider=error}
  try{d.evaluate('.',d,null,Symbol())}catch(error){converted=error}
  try{d.evaluate('.',d,null,{valueOf(){throw marker}})}catch(error){original=error}
 }finally{delete Object.prototype.value;}
 assert.equal(calls,0);assert.equal(provider.name,'NotSupportedError');assert.ok(converted instanceof TypeError);assert.equal(original,marker);
});
