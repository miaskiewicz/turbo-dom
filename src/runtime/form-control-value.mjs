// HTML input value parsing and sanitization.
import { formRegexMatch, formString, formAppend, formTrim } from './form-intrinsics.mjs';
import { rangeDisplayString } from './range-serialization.mjs';
const NumberValue=Number, finite=Number.isFinite, safeInteger=Number.isSafeInteger, BigIntValue=BigInt, StringValue=String, NativeDate=Date, apply=Reflect.apply;
const {abs,min:mathMin,max:mathMax,floor}=Math;
const bigintToString=BigInt.prototype.toString;
const dates={__proto__:null,year:Date.prototype.getUTCFullYear,month:Date.prototype.getUTCMonth,date:Date.prototype.getUTCDate,day:Date.prototype.getUTCDay,setYear:Date.prototype.setUTCFullYear,setHours:Date.prototype.setUTCHours,value:Date.prototype.getTime};
function dateCall(date,key,...args) {return apply(dates[key],date,args);}
function bigintString(value) {return apply(bigintToString,value,[]);}
const numericSyntax = /^-?(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+)(?:e[+-]?[0-9]+)?$/i;
export function parseNumber(value) { return formRegexMatch(numericSyntax,value ?? '') && finite(NumberValue(value)) ? NumberValue(value) : NaN; }
const day = 86400000;
function invalidDateParts(year,month,date) {return year<1||month<1||month>12||date<1||date>31;}
function dateParts(value) {
  const match = formRegexMatch(/^(\d{4,})-(\d{2})-(\d{2})$/,value);
  if (!match) return NaN;
  const year=NumberValue(match[1]), month=NumberValue(match[2]), date=NumberValue(match[3]);
  if (invalidDateParts(year,month,date)) return NaN;
  const result = new NativeDate(0); dateCall(result,'setYear',year,month-1,date); dateCall(result,'setHours',0,0,0,0);
  return dateCall(result,'year')===year && dateCall(result,'month')===month-1 && dateCall(result,'date')===date ? dateCall(result,'value') : NaN;
}
function timeParts(value) {
  const match = formRegexMatch(/^(\d{2}):(\d{2})(?::(\d{2})(?:\.(\d{1,3}))?)?$/,value);
  if (!match) return NaN;
  const h=match[1],m=match[2],s=match[3]??'0',f=match[4]??'0';
  return NumberValue(h)<24 && NumberValue(m)<60 && NumberValue(s)<60 ? NumberValue(h)*3600000 + NumberValue(m)*60000 + NumberValue(s)*1000 + NumberValue(formString('padEnd',f,3,'0')) : NaN;
}
function monthNumber(value) {
  const match = formRegexMatch(/^(\d{4,})-(\d{2})$/,value);
  if (!match || !finite(dateParts(value+'-01'))) return NaN;
  return (NumberValue(match[1])-1970)*12+NumberValue(match[2])-1;
}
function weekNumber(value) {
  const match = formRegexMatch(/^(\d{4,})-W(\d{2})$/,value);
  if (!match) return NaN;
  const year=NumberValue(match[1]), week=NumberValue(match[2]);
  const jan4=dateParts(match[1]+'-01-04');
  if (!finite(jan4) || week<1 || week>53) return NaN;
  const start=jan4-((dateCall(new NativeDate(jan4),'day')+6)%7)*day, result=start+(week-1)*7*day;
  // The Thursday determines the ISO week year.
  return dateCall(new NativeDate(result+3*day),'year')===year ? result : NaN;
}
export function controlNumber(type, value) {
  if (type==='number' || type==='range') return parseNumber(value);
  if (type==='date') return dateParts(value);
  if (type==='time') return timeParts(value);
  if (type==='month') return monthNumber(value);
  if (type==='week') return weekNumber(value);
  const match=formRegexMatch(/^(.+?)[T ](.+)$/,value);
  const timestamp=match?dateParts(match[1])+timeParts(match[2]):NaN;
  return abs(timestamp)<=8640000000000000?timestamp:NaN;
}
function stepScale(type) {return type==='date' ? day : type==='week' ? 7*day : type==='time' || type==='datetime-local' ? 1000 : 1;}
function stepBase(min,initial,type) {return finite(min) ? min : finite(initial) ? initial : type==='week' ? -259200000 : 0;}
export function stepInfo(el, type, attribute) {
  const scale = stepScale(type);
  const defaultStep = type==='time' || type==='datetime-local' ? 60 : 1;
  const stepText=attribute(el,'step');
  const parsed = parseNumber(stepText);
  const min=controlNumber(type,attribute(el, 'min')??''), initial=controlNumber(type,attribute(el, 'value')??'');
  return {step:stepText!==null&&formString('lower',stepText)==='any' ? null : (parsed>0 ? parsed : defaultStep)*scale, base:stepBase(min,initial,type)};
}
// Keep fractional grid arithmetic exact, including ties toward positive infinity.
function rangeDecimal(text) {
  const match=formRegexMatch(/^(-?)([0-9]*)(?:\.([0-9]+))?(?:e([+-]?[0-9]+))?$/i,text);
  const fraction=match[3]||'', digits=match[2]+fraction;
  let end=digits.length;
  while(end>0&&digits[end-1]==='0') end--;
  if(end===0) return {coefficient:0n,exponent:0};
  const coefficient=BigIntValue(match[1]+formString('slice',digits,0,end));
  const exponent=NumberValue(match[4]||0)-fraction.length+digits.length-end;
  return exponent+bigintString(coefficient<0n?-coefficient:coefficient).length-1 < -1023 ? {coefficient:0n,exponent:0} : {coefficient,exponent};
}
function fixedDecimal(digits,exponent) {
  const point=digits.length+exponent;
  return (point<=0?'0.'+formString('repeat','0',-point)+digits:point>=digits.length?digits+formString('repeat','0',point-digits.length):formString('slice',digits,0,point)+'.'+formString('slice',digits,point));
}
function rangeDecimalString(coefficient, exponent) {
  if(coefficient===0n) return '0';
  const sign=coefficient<0n?'-':'';
  let digits=bigintString(coefficient<0n?-coefficient:coefficient);
  while(digits[digits.length-1]==='0') {digits=formString('slice',digits,0,-1);exponent++;}
  const order=digits.length+exponent-1;
  if(order>=21||order < -6) return sign+digits[0]+(digits.length>1?'.'+formString('slice',digits,1):'')+'e'+(order>=0?'+':'')+order;
  return sign+fixedDecimal(digits,exponent);
}
function exactRangeInputs(el,value,attribute) {
  const minText=attribute(el,'min'), maxText=attribute(el,'max'), initialText=attribute(el,'value'), stepText=attribute(el,'step');
  const hasMin=finite(parseNumber(minText)), hasInitial=finite(parseNumber(initialText));
  const hasValue=finite(parseNumber(value)), any=stepText!==null&&formString('lower',stepText)==='any';
  const values=[rangeDecimal(hasMin?minText:'0'),rangeDecimal(finite(parseNumber(maxText))?maxText:'100'),rangeDecimal(hasMin?minText:hasInitial?initialText:'0'),rangeDecimal(parseNumber(stepText)>0?stepText:'1')];
  if(hasValue) formAppend(values,rangeDecimal(value));
  return {values,hasValue,any};
}
function roundExactRange(n,base,step,min,max) {
    const remainder=((n-base)%step+step)%step, lower=n-remainder, upper=lower+step;
    if(upper<=max&&(lower<min||upper-n<=n-lower)) n=upper;
    else if(lower>=min) n=lower;
  return n;
}
function rangeResult(value,standard) {return standard ? value : rangeDisplayString(value);}
function exactRangeResult(n,exponent,rawValue,value,standard) {
  return rangeResult(n===rawValue ? value : rangeDecimalString(n,exponent),standard);
}
function exactRangeValue(el, value, attribute, standard) {
  const {values,hasValue,any}=exactRangeInputs(el,value,attribute);
  let exponent=values[0].exponent;for(let i=1;i<values.length;i++)exponent=mathMin(exponent,values[i].exponent);exponent--;
  const scaled=[];for(let i=0;i<values.length;i++)formAppend(scaled,values[i].coefficient*10n**BigIntValue(values[i].exponent-exponent));
  const min=scaled[0],rawMax=scaled[1],base=scaled[2],step=scaled[3],rawValue=scaled[4];
  const max=rawMax<min?min:rawMax;
  let n=hasValue?rawValue:(min+max)/2n;
  n=n<min?min:n>max?max:n;
  if(!any) n=roundExactRange(n,base,step,min,max);
  return exactRangeResult(n,exponent,rawValue,value,standard);
}
function normalizedDateTime(value) {
  const separator=formString('indexOf',value,'T')<0?formString('indexOf',value,' '):formString('indexOf',value,'T');
  const date=formString('slice',value,0,separator), time=formString('slice',value,separator+1), n=timeParts(time);
  let normalized=formString('slice',time,0,5);
  if (n%60000) normalized += ':'+formString('padStart',StringValue(floor(n/1000)%60),2,'0');
  if (n%1000) {let fraction=formString('padStart',StringValue(n%1000),3,'0');while(fraction[fraction.length-1]==='0')fraction=formString('slice',fraction,0,-1);normalized += '.'+fraction;}
  return date+'T'+normalized;
}
function needsExactRange(min,max,step,base,n) {
  const tiny=value=>value!==0&&abs(value)<2.2250738585072014e-308;
  return !finite(max-min)||!finite(max+min)||tiny(min)||tiny(max)||step!==null&&(!safeInteger(step)||!safeInteger(base)||!safeInteger(n));
}
function fitsRange(value,min,max) {return finite(value)&&value>=min&&value<=max;}
function roundedRange(n,base,step,min,max) {
  const lower=floor((n-base)/step),upper=lower+1;
  const a=base+lower*step,b=base+upper*step;
  if(!finite(a)||!finite(b)) return null;
  const lowerFits=fitsRange(a,min,max),upperFits=fitsRange(b,min,max);
  if(upperFits&&(!lowerFits||b-n<=n-a))return b;
  if(lowerFits)return a;
  return n;
}
function fastRangeResult(n,value,step,standard) {
  if(step===null&&finite(parseNumber(value))&&n===parseNumber(value)) return rangeResult(value,standard);
  return StringValue(n);
}
function sanitizedRange(el,value,attribute,standard) {
  const type='range';
  let min=parseNumber(attribute(el, 'min')), max=parseNumber(attribute(el, 'max'));
  if (!finite(min)) min=0;
  if (!finite(max)) max=100;
  max=mathMax(min,max);
  let n=parseNumber(value);
  if (!finite(n)) {const sum=min+max;n=finite(sum)?sum/2:min/2+max/2;}
  n=mathMin(max,mathMax(min,n));
  const {step,base}=stepInfo(el,type,attribute);
  if(needsExactRange(min,max,step,base,n)) return exactRangeValue(el,value,attribute,standard);
  if (step!==null) {
    const rounded=roundedRange(n,base,step,min,max);
    if(rounded===null)return exactRangeValue(el,value,attribute,standard);
    n=rounded;
  }
  return fastRangeResult(n,value,step,standard);
}
function withoutLineBreaks(value) {let clean='';for(let i=0;i<value.length;i++)if(value[i]!=='\r'&&value[i]!=='\n')clean+=value[i];return clean;}
function sanitizedText(type,value) {
  if (formRegexMatch(/^(text|search|tel|url|email|password)$/,type) || !formRegexMatch(/^(hidden|checkbox|radio|file|submit|image|reset|button)$/,type)) value=withoutLineBreaks(value);
  if (type==='url' || type==='email') value=formTrim(value);
  return value;
}
export function sanitizeControlValue(el, value, attribute, standardRange=false) {
  const type=formString('lower',attribute(el, 'type')||'text');
  if (formRegexMatch(/^(date|month|week|time|datetime-local|number)$/,type)) {
    if (!finite(controlNumber(type,value))) return '';
    if(type==='datetime-local') return normalizedDateTime(value);
    return value;
  }
  if(type==='range') return sanitizedRange(el,value,attribute,standardRange);
  if (type==='color') return formRegexMatch(/^#[0-9a-f]{6}$/i,value) ? formString('lower',value) : '';
  return sanitizedText(type,value);
}
