import { formPattern, formRegexMatch, formString, formSetHas, formAppend, formSome, formFilter, formFind, formAsciiSpace, formCommas } from './form-intrinsics.mjs';
// Constraint validation for npm form controls.
import { controlNumber, stepInfo } from './form-control-value.mjs';
import { Event } from './events.mjs';
let read;
const abs=Math.abs, round=Math.round, StringValue=String, NumberValue=Number, numberToString=Number.prototype.toString;
const numberString=(value,radix)=>ReflectApply(numberToString,value,[radix]);
const ReflectApply=Reflect.apply;
const apply=Reflect.apply, mapGet=WeakMap.prototype.get, mapSet=WeakMap.prototype.set;
const get=(map,key)=>apply(mapGet,map,[key]), put=(map,key,value)=>apply(mapSet,map,[key,value]);
export function installFormValidationInternals(internals) {
  if (read) throw new TypeError('Form validation intrinsics already installed');
  read=internals;
}
function requireElement(el) { if (!read.isElement(el)) throw new TypeError('Illegal invocation'); }
const name=el=>read.name(el), attribute=(el,key)=>read.attribute(el,key), has=(el,key)=>attribute(el,key)!==null;
function descendants(root) {
  const result=[], stack=[], initial=read.children(root);
  for(let i=initial.length-1;i>=0;i--) formAppend(stack,initial[i]);
  while (stack.length) {
    const node=stack[stack.length-1];stack.length--;
    if (!read.isElement(node)) continue;
    formAppend(result,node);const children=read.children(node);
    for(let i=children.length-1;i>=0;i--) formAppend(stack,children[i]);
  }
  return result;
}
function withRoot(root) {const result=descendants(root),all=[root];for(let i=0;i<result.length;i++)formAppend(all,result[i]);return all;}
function rootOf(el) { let root=el;while(read.parent(root)) root=read.parent(root);return root; }
function formOwner(el) {
  const id=attribute(el,'form');
  if (id!==null) {
    if (!id) return null;
    const root=rootOf(el), first=formFind(withRoot(root),node=>read.isElement(node)&&attribute(node,'id')===id);
    return first&&name(first)==='form'?first:null;
  }
  for(let parent=read.parent(el);parent;parent=read.parent(parent)) if(name(parent)==='form') return parent;
  return null;
}
function formControls(form) { return formFilter(descendants(rootOf(form)),el=>control(el)&&formOwner(el)===form); }
function radioGroup(el) {
  const groupName=attribute(el,'name');if (!groupName) return [el];
  const root=rootOf(el), owner=formOwner(el);
  return formFilter(withRoot(root),node=>name(node)==='input'&&type(node)==='radio'&&attribute(node,'name')===groupName&&formOwner(node)===owner);
}
function disabled(el) {
  if (has(el,'disabled')) return true;
  let child=el;
  for(let parent=read.parent(el);parent;child=parent,parent=read.parent(parent)) {
    if(name(parent)!=='fieldset'||!has(parent,'disabled')) continue;
    const legend=formFind(read.children(parent),node=>name(node)==='legend');
    if(child!==legend) return true;
  }
  return false;
}
function optionDisabled(option) {
  return has(option,'disabled')||name(read.parent(option))==='optgroup'&&has(read.parent(option),'disabled');
}
function options(el) { return formFilter(descendants(el),node=>name(node)==='option'); }
function selectSize(el) {
  const digits=formRegexMatch(/^[\t\n\f\r ]*\+?([0-9]+)/,attribute(el,'size')??'');
  const value=digits?NumberValue(digits[1]):0;
  return value>0&&value<=0xffffffff?value:1;
}
function selectedOptions(el, choices) {
  const explicit=formFilter(choices,option=>read.selected(option)??has(option,'selected'));
  if(explicit.length||has(el,'multiple')||selectSize(el)>1) return explicit;
  const first=formFind(choices,option=>!optionDisabled(option));return first?[first]:[];
}
function optionValue(option) {
  const attr=attribute(option,'value');if(attr!==null)return attr;
  const text=read.text(option);let result='',space=false;
  for(let i=0;i<text.length;i++) {if(formAsciiSpace(text[i]))space=result!=='';else {result+=(space?' ':'')+text[i];space=false;}}
  return result;
}
const messages = new WeakMap(), states = new WeakMap(), owners = new WeakMap();
const validityToken = {};
export class ValidityState {
  constructor(token, element) {
    if (token !== validityToken) throw new TypeError('Illegal constructor');
    put(owners,this,element);
  }
}
Object.defineProperty(ValidityState.prototype, Symbol.toStringTag, {value:'ValidityState',configurable:true});
function owner(state) {
  const element=get(owners,state);
  if (!element) throw new TypeError('Illegal invocation');
  return element;
}
const flags = ['valueMissing', 'typeMismatch', 'patternMismatch', 'tooLong', 'tooShort', 'rangeUnderflow', 'rangeOverflow', 'stepMismatch', 'badInput', 'customError'];
const textTypes = new Set(['text', 'search', 'tel', 'url', 'email', 'password']);
const readonlyTypes = new Set([...textTypes, 'number', 'date', 'month', 'week', 'time', 'datetime-local']);
// A legacy engine can evaluate the common u/v subset after checking v classes.
function unsupportedClassPattern(char,next) {return char==='['||char==='&'&&next==='&'||char==='-'&&next==='-';}
function classPatternKind(char,next,first,previous) {
  if(unsupportedClassPattern(char,next))return 'unsupported';
  if(formString('includes','(){}/|',char)||char==='-'&&(first||next===']'))return 'invalid';
  if(char===previous&&formString('includes','!#$%*+,.:;<=>?@^`~',char))return 'invalid';
  return null;
}
function legacyPattern(pattern) {
  let inClass=false, first=false, previous='', source='', copyFrom=0;
  function escapedPattern(i) {
      const start=i, escaped=pattern[++i];
      if(escaped==='p'||escaped==='P'||escaped==='q') return {index:i,kind:'unsupported'};
      if(inClass&&formString('includes','&-!#%,:;<=>@`~',escaped)) {
        source+=formString('slice',pattern,copyFrom,start)+'\\x'+formString('padStart',numberString(formString('charCodeAt',escaped,0),16),2,'0');copyFrom=i+1;
      }
      if(escaped==='u'&&pattern[i+1]==='{') { const end=formString('indexOf',pattern,'}',i+2);if(end<0)return {index:i,kind:'invalid'};i=end; }
      first=false;previous='escape';return {index:i,kind:null};
  }
  function classCharacter(char,next) {
    if(!inClass) { if(char==='[') {inClass=true;first=true;previous='';}return null; }
    if(char===']') {inClass=false;return null;}
    if(first&&char==='^'&&previous!=='negation') {previous='negation';return null;}
    const kind=classPatternKind(char,next,first,previous);
    if(kind)return kind;
    first=false;previous=char;
    return null;
  }
  for(let i=0;i<pattern.length;i++) {
    const char=pattern[i];
    if(char==='\\') {const result=escapedPattern(i);if(result.kind)return {kind:result.kind};i=result.index;continue;}
    const kind=classCharacter(char,pattern[i+1]);if(kind)return {kind};
  }
  return {kind:'common',source:source+formString('slice',pattern,copyFrom)};
}
function compilePattern(pattern) {
  let unicodeSets,source=pattern;
  try { formPattern('', 'v'); unicodeSets=true; } catch { unicodeSets=false; }
  if(!unicodeSets) {
    const legacy=legacyPattern(pattern),kind=legacy.kind;
    if(kind==='invalid') return null;
    if(kind==='unsupported') { const error=new Error('This pattern requires a JavaScript engine with Unicode sets support.');error.name='NotSupportedError';throw error; }
    source=legacy.source;
  }
  try { return formPattern(`^(?:${source})$`, unicodeSets ? 'v' : 'u'); } catch { return null; }
}
const URLParser=globalThis.URL;
const emailSyntax = /^[a-zA-Z0-9.!#$%&'*+/=?^_`{|}~-]+@[a-zA-Z0-9](?:[a-zA-Z0-9-]*[a-zA-Z0-9])?(?:\.[a-zA-Z0-9](?:[a-zA-Z0-9-]*[a-zA-Z0-9])?)*$/;
function type(el) { const t = formString('lower',attribute(el,'type')||'text'); return formSetHas(textTypes,t) || formSetHas(readonlyTypes,t) || formRegexMatch(/^(hidden|checkbox|radio|file|submit|image|reset|button|range|color)$/,t) ? t : 'text'; }
function control(el) { return formRegexMatch(/^(input|select|textarea|button|fieldset|output|object)$/,name(el)); }
function readonlyControl(el,t) {
  return has(el,'readonly') && (name(el)==='textarea'||name(el)==='input'&&formSetHas(readonlyTypes,t===undefined?type(el):t));
}
function barredControl(el) {
  if (!control(el) || formRegexMatch(/^(fieldset|output|object)$/,name(el)) || disabled(el)) return true;
  if (name(el) === 'button' && formRegexMatch(/^(reset|button)$/,formString('lower',attribute(el,'type')||'submit'))) return true;
  return name(el) === 'input' && !!formRegexMatch(/^(hidden|reset|button|image)$/,type(el));
}
export function willValidate(el) {
  requireElement(el);
  if(barredControl(el))return false;
  if (readonlyControl(el)) return false;
  for (let p = read.parent(el); p; p = read.parent(p)) if (name(p) === 'datalist') return false;
  return true;
}
function missingSelect(el) {
  const choices = options(el), selected = selectedOptions(el,choices);
  const size = selectSize(el);
  return !selected.length || !has(el,'multiple') && size === 1 && selected.length === 1 && selected[0] === choices[0] && read.parent(choices[0]) === el && optionValue(choices[0]) === '';
}
function missingInputValue(el,t,value) {
  if (name(el) === 'textarea') return value === '';
  if (name(el) !== 'input') return false;
  if (t === 'checkbox') return !read.checked(el);
  if (t === 'file') return true;
  return (formSetHas(textTypes,t) || formSetHas(readonlyTypes,t)) && value === '';
}
function missing(el, t, value) {
  if (disabled(el) || readonlyControl(el,t)) return false;
  if (name(el) === 'input' && t === 'radio') {
    const group = radioGroup(el);
    return formSome(group,r => has(r,'required')) && !formSome(group,r => read.checked(r));
  }
  if (!has(el,'required')) return false;
  if (name(el) === 'select') {
    return missingSelect(el);
  }
  return missingInputValue(el,t,value);
}
function invalidFlags(result) { for(let i=0;i<flags.length;i++)if(result[flags[i]])return true;return false; }
function typeMismatch(el,t,value,out) {
  if (value !== '' && t === 'email') out.typeMismatch = formSome(has(el,'multiple') ? formCommas(value) : [value],s => !formRegexMatch(emailSyntax,s));
  if (value !== '' && t === 'url') {
    if (!URLParser) {const error=new Error('URL constraint validation needs a host URL parser.');error.name='NotSupportedError';throw error;}
    try { new URLParser(value); } catch { out.typeMismatch = true; }
  }
}
function patternMismatch(el,t,value,out) {
  if (value !== '' && formSetHas(textTypes,t) && has(el,'pattern')) {
    const re = compilePattern(attribute(el,'pattern'));
    if (re) out.patternMismatch = formSome(t==='email' && has(el,'multiple') ? formCommas(value) : [value],part=>!formRegexMatch(re,part));
  }
}
function reversedTimeRange(t,min,max) {return t==='time'&&min>max;}
function numericMismatch(el,t,value,out) {
  if (value !== '' && formRegexMatch(/^(number|range|date|month|week|time|datetime-local)$/,t)) {
    const n=controlNumber(t,value), min=controlNumber(t,attribute(el,'min')??''), max=controlNumber(t,attribute(el,'max')??'');
    if (t==='range') {
      // Range values are clamped to their effective minimum and maximum.
    } else if (reversedTimeRange(t,min,max)) {
      out.rangeUnderflow = out.rangeOverflow = n>max && n<min;
    } else {
      out.rangeUnderflow=n<min; out.rangeOverflow=n>max;
    }
    const {step,base}=stepInfo(el,t,attribute);
    if (step!==null) {
      const q=(n-base)/step;
      out.stepMismatch=abs(q-round(q))>1e-8;
    }
  }
}
function snapshot(el) {
  const out = {valueMissing:false,typeMismatch:false,patternMismatch:false,tooLong:false,tooShort:false,rangeUnderflow:false,rangeOverflow:false,stepMismatch:false,badInput:false,customError:false};
  out.customError = !!get(messages,el);
  if (!control(el)) return out;
  const t = name(el) === 'input' ? type(el) : '', raw = name(el)==='input'||name(el)==='textarea'?read.value(el):'';
  const value = raw;
  out.valueMissing = missing(el, t, value);
  typeMismatch(el,t,value,out);
  patternMismatch(el,t,value,out);
  numericMismatch(el,t,value,out);
  // Programmatic values do not set the user-edit flag needed by length limits.
  return out;
}
export function validity(el) {
  requireElement(el);
  if (!control(el)) return undefined;
  let state = get(states,el);
  if (!state) {
    state = new ValidityState(validityToken, el);
    put(states,el,state);
  }
  return state;
}
export function setCustomValidity(el, message) {
  requireElement(el);
  if (!control(el)) throw new TypeError('Illegal invocation');
  if (typeof message==='symbol') throw new TypeError('Cannot convert a Symbol value to a string');
  put(messages,el,StringValue(message));
}
export function validationMessage(el) {
  if (!willValidate(el)) return '';
  const result = snapshot(el);
  if (result.customError) return get(messages,el);
  if (result.valueMissing) return name(el) === 'select' ? 'Please select an item in the list.' : type(el) === 'checkbox' ? 'Please check this box if you want to proceed.' : type(el) === 'radio' ? 'Please select one of these options.' : 'Please fill out this field.';
  if (result.patternMismatch) return 'Please match the requested format.';
  return invalidFlags(result) ? 'Please enter a valid value.' : '';
}
export function checkValidity(el) {
  requireElement(el);
  if (!control(el) && name(el)!=='form') throw new TypeError('Illegal invocation');
  if (name(el) === 'form') {
    let valid = true;
    const controls=formControls(el);
    for (let i=0;i<controls.length;i++) if (!checkValidity(controls[i])) valid = false;
    return valid;
  }
  if (!willValidate(el) || !invalidFlags(snapshot(el))) return true;
  read.dispatch(el,new Event('invalid', { cancelable: true }));
  return false;
}

for (const flag of flags) Object.defineProperty(ValidityState.prototype, flag, { configurable:true, enumerable:true, get() { return snapshot(owner(this))[flag]; } });
Object.defineProperty(ValidityState.prototype, 'valid', { configurable:true, enumerable:true, get() { return !invalidFlags(snapshot(owner(this))); } });

export function constraintState(el) {
  const tag=name(el);
  if(tag==='form'||tag==='fieldset') {
    const controls=tag==='form'?formControls(el):formFilter(descendants(el),control);
    return !formSome(controls,candidate=>willValidate(candidate)&&invalidFlags(snapshot(candidate)));
  }
  return control(el)&&willValidate(el)?!invalidFlags(snapshot(el)):null;
}
