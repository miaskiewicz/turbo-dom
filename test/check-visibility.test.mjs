import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment,getObservableSupport} from '../src/runtime/index.mjs';

const fresh = html => createEnvironment(`<!doctype html><body>${html}`);
test('checkVisibility exists and checks boxes rather than offset parents or positive dimensions', () => {
  const {document,window} = fresh('<div id="shown">Shown</div><div id="hidden" style="display:none">Hidden</div><div id="zero" style="width:0;height:0"></div><div id="contents" style="display:contents"><span id="child">child</span></div>');
  assert.equal(typeof window.Element.prototype.checkVisibility, 'function');
  assert.equal(window.Element.prototype.checkVisibility.length, 0);
  for (const [id, expected] of [['shown',true],['hidden',false],['zero',true],['contents',false],['child',true]]) {
    assert.equal(document.getElementById(id).checkVisibility(),expected,id);
  }
  assert.equal(document.getElementById('shown').offsetParent,null);
  assert.equal(document.createElement('div').checkVisibility(),false);
  assert.throws(() => window.Element.prototype.checkVisibility.call({}),TypeError);
  assert.throws(() => window.Element.prototype.checkVisibility.call(document.createTextNode('x')),TypeError);
  let called=false;
  const options={get checkOpacity(){called=true;return false;}};
  assert.throws(() => window.Element.prototype.checkVisibility.call(Object.create(window.Element.prototype),options),TypeError);
  assert.equal(called,false);

});

test('checkVisibility converts every option in Web IDL order before box checks and propagates errors', () => {
  const {document,window} = fresh('<div style="display:none"></div>');
  const element = document.body.firstChild, order = [];
  const options = new Proxy({}, {get(_target,key){order.push(key);return false;}});
  assert.equal(element.checkVisibility(options),false);
  assert.deepEqual(order,['checkOpacity','checkVisibilityCSS','contentVisibilityAuto','opacityProperty','visibilityProperty']);
  for(const value of [0,false,'x',Symbol('x'),1n]) assert.throws(() => element.checkVisibility(value),TypeError);
  assert.equal(document.body.checkVisibility(null),true);
  assert.equal(document.body.checkVisibility(() => {}),true);
  const sentinel = new Error('sentinel');
  assert.throws(() => element.checkVisibility({get checkOpacity(){throw sentinel;}}),error => error === sentinel);
  order.length=0;
  assert.throws(() => window.Element.prototype.checkVisibility.call({},options),TypeError);
  assert.deepEqual(order,[]);
});

test('opacity and visibility options include aliases, inheritance, overrides and boolean conversion', () => {
  const {document} = fresh('<div style="opacity:0"><span id="opacity">child</span></div><div style="visibility:hidden"><span id="inherited">child</span><span style="visibility:visible" id="override">child</span></div><div style="visibility:collapse" id="collapse"></div>');
  const opacity = document.getElementById('opacity'), inherited = document.getElementById('inherited');
  assert.equal(opacity.checkVisibility(),true);
  for(const option of ['checkOpacity','opacityProperty']) assert.equal(opacity.checkVisibility({[option]:{}}),false);
  assert.equal(opacity.checkVisibility({checkOpacity:0,opacityProperty:false}),true);
  assert.equal(document.getElementById('override').checkVisibility({opacityProperty:true}),true);
  assert.equal(inherited.checkVisibility(),true);
  for(const option of ['checkVisibilityCSS','visibilityProperty']) {
    assert.equal(inherited.checkVisibility({[option]:true}),false);
    assert.equal(document.getElementById('override').checkVisibility({[option]:true}),true);
    assert.equal(document.getElementById('collapse').checkVisibility({[option]:true}),false);
  }
});

test('content-visibility hides descendants, keeps the own box, and refuses unknown automatic skipping', () => {
  const {document} = fresh('<div style="content-visibility:hidden" id="hidden"><span id="child">child</span></div><div style="content-visibility:auto" id="auto"><span id="automatic">child</span></div><div style="display:none"><div style="content-visibility:auto"><span id="noBox">child</span></div></div>');
  assert.equal(document.getElementById('hidden').checkVisibility(),true);
  assert.equal(document.getElementById('child').checkVisibility(),false);
  assert.equal(document.getElementById('auto').checkVisibility({contentVisibilityAuto:true}),true);
  const automatic = document.getElementById('automatic');
  assert.equal(automatic.checkVisibility(),true);
  assert.equal(document.getElementById('noBox').checkVisibility({contentVisibilityAuto:true}),false);
  assert.throws(() => automatic.checkVisibility({contentVisibilityAuto:true}),/skipped-content state is unavailable/);
});

test('checkVisibility follows closed shadow slots and suppressed fallback through mutations', () => {
  const {document} = fresh('<div id="host"><span id="child">light</span></div>');
  const host=document.getElementById('host'), child=document.getElementById('child');
  const root=host.attachShadow({mode:'closed'});
  assert.equal(child.checkVisibility(),false);
  root.innerHTML='<div style="display:none"><slot></slot></div>';
  assert.equal(child.checkVisibility(),false);
  root.innerHTML='<slot><span id="fallback">fallback</span></slot>';
  assert.equal(child.checkVisibility(),true);
  const fallback=root.querySelector('#fallback');
  assert.equal(fallback.checkVisibility(),false);
  child.remove();
  assert.equal(fallback.checkVisibility(),true);
  host.remove();
  assert.equal(fallback.checkVisibility(),false);
});

test('UA-hidden elements can be overridden by CSS without changing the default CSS backend', () => {
  const {document} = fresh('<div hidden id="hidden"></div><div hidden id="override" style="display:block"></div><input type="hidden" id="input"><template id="template"></template><script id="script"></script>');
  for(const id of ['hidden','input','template','script']) assert.equal(document.getElementById(id).checkVisibility(),false,id);
  assert.equal(document.getElementById('override').checkVisibility(),true);
});


test('checkVisibility keeps its internal CSS reader and refreshes after stylesheet and DOM edits', () => {
  const env=fresh('<style>.hidden{display:none}</style><div id="target"></div>');
  const element=env.document.getElementById('target');
  env.window.getComputedStyle=()=>{throw new Error('author override');};
  assert.equal(element.checkVisibility(),true);
  element.className='hidden';
  assert.equal(element.checkVisibility(),false);
  element.className='';
  assert.equal(element.checkVisibility(),true);
  env.reset('<div style="display:none" id="target"></div>');
  assert.equal(env.document.getElementById('target').checkVisibility(),false);
});


test('a document without an installed browsing context has no associated rendered boxes', () => {
  const {document} = fresh('');
  const inert=document.implementation.createHTMLDocument('');
  assert.equal(inert.body.checkVisibility(),false);
});


test('Chrome hidden-until-found and closed details retain their own box but suppress contents', () => {
  const {document} = fresh('<div hidden="until-found" id="until"><span id="child"></span></div><details><span id="noSummary"></span></details><details id="details"><span id="before"></span><summary id="summary"><b id="label">label</b></summary><summary id="second">second</summary></details>');
  for(const id of ['until','details','summary','label']) assert.equal(document.getElementById(id).checkVisibility(),true,id);
  for(const id of ['child','before','second','noSummary']) assert.equal(document.getElementById(id).checkVisibility(),false,id);
  document.getElementById('details').setAttribute('open','');
  assert.equal(document.getElementById('before').checkVisibility(),true);
});


test('the exact source-hashed current Stable Chrome checkVisibility control matches npm', () => {
  const probe=readFileSync(new URL('./fixtures/check-visibility/check_visibility_probe.js',import.meta.url),'utf8');
  const control=JSON.parse(readFileSync(new URL('./fixtures/check-visibility/check_visibility_chrome158.json',import.meta.url),'utf8'));
  assert.equal(createHash('sha256').update(probe).digest('hex'),control.probeSha256);
  const {document,window}=fresh('');
  const actual=Function('document','Element','return '+probe)(document,window.Element);
  assert.deepEqual(actual,control.result);
});


test('checkVisibility honors opt-in Rust CSS and propagates strict unknown-sheet refusal', () => {
  const env=createEnvironment('<!doctype html><body><div id="visible"></div><div id="hidden" style="display:none"></div>',{cssBackend:'rust'});
  const target=env.document.getElementById('visible');
  assert.equal(target.checkVisibility(),true);
  assert.equal(env.document.getElementById('hidden').checkVisibility(),false);
  let calls=0;
  env.document.adoptedStyleSheets=[new Proxy({}, {get(){calls++;throw Error('guest trap');},getOwnPropertyDescriptor(){calls++;throw Error('guest trap');},getPrototypeOf(){calls++;throw Error('guest trap');}})];
  assert.throws(()=>target.checkVisibility(),/native CSS sheet unknown/);
  assert.equal(calls,0);
});


test('private Element kind survives prototype edits and rejects authentic non-Elements before options', () => {
  const {document,window}=fresh('');
  const method=window.Element.prototype.checkVisibility;
  const text=document.createTextNode('x');document.body.appendChild(text);
  Object.setPrototypeOf(text,window.Element.prototype);
  let reads=0;
  const options={get checkOpacity(){reads++;return false;}};
  assert.throws(()=>method.call(text,options),error=>error instanceof TypeError && error.message==='Illegal invocation');
  assert.equal(reads,0);
  const element=document.createElement('div');document.body.appendChild(element);
  Object.setPrototypeOf(element,null);
  const order=[];
  const dictionary=new Proxy({},{get(_target,key){order.push(key);return false;}});
  assert.throws(()=>method.call(element,dictionary),/CSS capability unavailable for altered Element prototype/);
  assert.deepEqual(order,['checkOpacity','checkVisibilityCSS','contentVisibilityAuto','opacityProperty','visibilityProperty']);
  const sentinel=Error('option error');
  assert.throws(()=>method.call(element,{get checkOpacity(){throw sentinel;}}),error=>error===sentinel);
  const custom=Object.create(window.Element.prototype);Object.setPrototypeOf(element,custom);
  assert.equal(method.call(element),true);
  assert.throws(()=>method.call(new window.Node(document,{})),TypeError);
});


test('current Stable receiver-brand control records the supported result and explicit legacy capability boundary', () => {
  const probe=readFileSync(new URL('./fixtures/check-visibility/check_visibility_brand_probe.js',import.meta.url),'utf8');
  const control=JSON.parse(readFileSync(new URL('./fixtures/check-visibility/check_visibility_brand_chrome158.json',import.meta.url),'utf8'));
  assert.equal(createHash('sha256').update(probe).digest('hex'),control.probeSha256);
  const {document,window}=fresh('');
  const actual=Function('document','Element','return '+probe)(document,window.Element);
  assert.deepEqual(actual.textAsElement,control.result.textAsElement);
  assert.equal(control.result.elementWithoutPrototype.value,true);
  assert.deepEqual(actual.elementWithoutPrototype.reads,control.result.elementWithoutPrototype.reads);
  assert.equal(actual.elementWithoutPrototype.error,'Error');
  assert.match(actual.elementWithoutPrototype.message,/CSS capability unavailable for altered Element prototype/);
});

for (const mode of ['chrome-158','spec']) test('checkVisibility admits intact scoped Element prototypes in '+mode, {skip:!getObservableSupport().available}, () => {
  const {document,window}=createEnvironment('<body><div id="visible"></div><div style="display:none"></div>',{observable:true,domConformance:mode});
  const method=window.Element.prototype.checkVisibility,element=document.getElementById('visible');
  assert.equal(method.call(element),true);
  assert.equal(document.querySelector('[style]').checkVisibility(),false);
  assert.equal(document.createElement('i').checkVisibility(),false);
  let reads=0;
  const options={get checkOpacity(){reads++;return false;}};
  for(const fake of [{},Object.create(window.Element.prototype),new Proxy(element,{get(){throw Error('guest')}}),document.createTextNode('x')])assert.throws(()=>method.call(fake,options),TypeError);
  assert.equal(reads,0);
  Object.setPrototypeOf(element,Object.create(window.Element.prototype));
  assert.equal(method.call(element),true);
  Object.setPrototypeOf(element,null);
  assert.throws(()=>method.call(element,options),/altered Element prototype/);
  assert.equal(reads,1);
});

test('scoped visibility refuses altered templates without guest descriptor hooks', {skip:!getObservableSupport().available}, () => {
  const {document,window}=createEnvironment('<body><div></div>',{observable:true}),element=document.querySelector('div'),prototype=window.Element.prototype;
  const method=prototype.checkVisibility,define=Object.defineProperty,own=Object.getOwnPropertyDescriptor;
  const original=own(prototype,'checkVisibility');let hooks=0;
  try {
    define(prototype,'checkVisibility',{...original,value:function changed(){}});
    for(const key of ['get','set'])define(Object.prototype,key,{__proto__:null,configurable:true,get(){hooks++;throw Error('guest descriptor')}});
    assert.throws(()=>method.call(element),/altered Element prototype/);
    assert.equal(hooks,0);
  } finally {
    delete Object.prototype.get;delete Object.prototype.set;
    define(prototype,'checkVisibility',original);
  }
  assert.equal(method.call(element),true);
  delete prototype.checkVisibility;
  assert.throws(()=>method.call(element),/altered Element prototype/);
  define(prototype,'replacement',{value:1,configurable:true});
  assert.throws(()=>method.call(element),/altered Element prototype/);
  delete prototype.replacement;
  define(prototype,'checkVisibility',original);
  assert.equal(method.call(element),true);
});
