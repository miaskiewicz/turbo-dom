// Engine helpers stay fixed after module load.
const apply=Reflect.apply, define=Object.defineProperty;
const NativeRegExp=globalThis.RegExp, exec=NativeRegExp.prototype.exec;
const setHas=Set.prototype.has;
const strings={__proto__:null,lower:String.prototype.toLowerCase,slice:String.prototype.slice,indexOf:String.prototype.indexOf,includes:String.prototype.includes,trim:String.prototype.trim,padStart:String.prototype.padStart,padEnd:String.prototype.padEnd,repeat:String.prototype.repeat,charCodeAt:String.prototype.charCodeAt};
export function formPattern(source,flags) { return new NativeRegExp(source,flags); }
export function formRegexMatch(regex,value) { return apply(exec,regex,[value]); }
export function formString(method,value,...args) { return apply(strings[method],value,args); }
export function formSetHas(set,value) { return apply(setHas,set,[value]); }
export function formAppend(array,value) { define(array,array.length,{value,writable:true,enumerable:true,configurable:true}); }
export function formSome(array,predicate) { for(let i=0;i<array.length;i++) if(predicate(array[i]))return true;return false; }
export function formFilter(array,predicate) { const result=[];for(let i=0;i<array.length;i++)if(predicate(array[i]))formAppend(result,array[i]);return result; }
export function formFind(array,predicate) { for(let i=0;i<array.length;i++)if(predicate(array[i]))return array[i];return undefined; }
export function formAsciiSpace(char) { return char===' '||char==='\t'||char==='\n'||char==='\f'||char==='\r'; }
export function formTrim(value) { let start=0,end=value.length;while(start<end&&formAsciiSpace(value[start]))start++;while(end>start&&formAsciiSpace(value[end-1]))end--;return formString('slice',value,start,end); }
export function formCommas(value) { const result=[];let start=0;for(let i=0;i<=value.length;i++)if(i===value.length||value[i]===','){formAppend(result,formTrim(formString('slice',value,start,i)));start=i+1;}return result; }

export const formValueString=String;
export function formTextareaValue(value) {let text='';for(let i=0;i<value.length;i++){if(value[i]==='\r'){text+='\n';if(value[i+1]==='\n')i++;}else text+=value[i];}return text;}
