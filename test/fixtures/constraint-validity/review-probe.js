(() => {
  const result={}, form=document.createElement('form');form.id='validation-review';document.body.append(form);
  const make=(type='text')=>{const el=document.createElement('input');el.type=type;form.append(el);return el;};
  const error=fn=>{try{return fn()}catch(e){return e.name}};
  const range=make('range');range.value='80';range.max='20';result.rangeClamp=range.value;range.max='100';result.rangeUnclamp=range.value;
  range.value='80';range.max='10';range.max='100';result.rangeWithoutRead=range.value;
  range.setAttributeNS('urn:review','max','0');result.namespacedMax=range.value;
  const number=make();number.value='bad';number.type='number';result.numberType=number.value;number.type='text';result.backToText=number.value;
  const clean=make();clean.setAttribute('value','bad');clean.type='number';result.cleanNumber=clean.value;clean.type='text';result.cleanText=clean.value;
  const defaultRange=make('range');defaultRange.setAttribute('value','80');defaultRange.max='20';defaultRange.max='100';result.cleanRange=defaultRange.value;defaultRange.defaultValue='70';result.newRangeDefault=defaultRange.value;
  const attr=document.createAttribute('max');attr.value='10';range.setAttributeNode(attr);attr.value='100';result.attributeNodeRange=range.value;
  const removal=make('range');removal.value='80';removal.setAttribute('max','20');removal.removeAttribute('max');result.removedMax=removal.value;
  const removedNS=make('range');removedNS.value='80';removedNS.setAttributeNS(null,'max','20');removedNS.removeAttributeNS(null,'max');result.removedNSMax=removedNS.value;
  const text=make();text.value='x';text.setRangeText('y');text.defaultValue='new';result.replacedDirty=text.value;
  const check=number.checkValidity,set=number.setCustomValidity,validityGet=(()=>{let p=number;while(p&&!Object.getOwnPropertyDescriptor(p,'validity'))p=Object.getPrototypeOf(p);return Object.getOwnPropertyDescriptor(p,'validity').get})();
  result.fakeForm=error(()=>check.call({localName:'form',elements:[]}));result.fakeSet=error(()=>set.call({ownerDocument:null},'x'));
  result.fakeGetter=error(()=>validityGet.call(Object.create(Object.getPrototypeOf(number))));
  const shadows=[];
  for(const key of ['value','type','required','disabled','readOnly','localName','namespaceURI','getAttribute','hasAttribute','willValidate','form','__radioGroup']) {
    const el=make();el.required=true;el.value='x';let calls=0;
    Object.defineProperty(el,key,{configurable:true,get(){calls++;throw Error('shadow '+key)}});
    shadows.push({key,missing:validityGet.call(el).valueMissing,valid:check.call(el),calls});
  }
  const checkbox=make('checkbox');checkbox.required=true;checkbox.checked=true;Object.defineProperty(checkbox,'checked',{get(){throw Error('shadow checked')}});result.shadowChecked=check.call(checkbox);
  const select=document.createElement('select');select.required=true;select.innerHTML='<option value="">Pick</option><option selected value="ok">OK</option>';form.append(select);
  Object.defineProperty(select,'options',{get(){throw Error('shadow options')}});Object.defineProperty(select.lastChild,'selected',{get(){throw Error('shadow selected')}});result.shadowSelected=select.checkValidity();
  const required=make();required.required=true;const formCheck=form.checkValidity;Object.defineProperty(form,'elements',{get(){throw Error('shadow elements')}});result.shadowFormElements=formCheck.call(form);
  result.shadows=shadows;
  const patterns=['[a|b]','[(a)]','[{a}]','[/a]','[-a]','[a-]','[a!!b]','[a^^b]','[a-z]','[a\\|b]','[\\u{61}]','[^a-z]','a|b','[','[\\u{61]','\\u{61}'];
  result.patterns=patterns.map(pattern=>{const el=make();el.pattern=pattern;el.value='x';return {pattern,mismatch:el.validity.patternMismatch}});
  const external=document.createElement('input');external.type='radio';external.name='owner-group';external.setAttribute('form',form.id);external.checked=true;document.body.append(external);
  const requiredRadio=make('radio');requiredRadio.name='owner-group';requiredRadio.required=true;requiredRadio.setAttribute('form',form.id);result.externalOwner=requiredRadio.validity.valueMissing;
  requiredRadio.setAttribute('form','');result.emptyOwner=requiredRadio.validity.valueMissing;requiredRadio.setAttribute('form','absent');result.absentOwner=requiredRadio.validity.valueMissing;
  const detached=document.createElement('input');detached.type='radio';detached.name='isolated';detached.required=true;result.detachedRadio=detached.validity.valueMissing;
  const placeholder=document.createElement('select');placeholder.required=true;placeholder.innerHTML='<option> \t \n</option>';form.append(placeholder);result.whitespacePlaceholder=placeholder.validity.valueMissing;
  const multi=document.createElement('select');multi.required=true;multi.multiple=true;multi.innerHTML='<option>a</option>';form.append(multi);result.emptyMultiple=multi.validity.valueMissing;
  const list=document.createElement('select');list.required=true;list.setAttribute('size','2');list.innerHTML='<option>a</option>';form.append(list);result.emptyListbox=list.validity.valueMissing;
  const grouped=document.createElement('select');grouped.required=true;grouped.innerHTML='<optgroup><option value="">empty</option></optgroup>';form.append(grouped);result.groupedEmpty=grouped.validity.valueMissing;
  const disabledChoices=document.createElement('select');disabledChoices.required=true;disabledChoices.innerHTML='<option disabled>a</option><optgroup disabled><option>b</option></optgroup>';form.append(disabledChoices);result.disabledOptions=disabledChoices.validity.valueMissing;
  const file=make('file');file.required=true;Object.defineProperty(file,'files',{value:[{}]});result.shadowFiles=file.validity.valueMissing;
  const datalist=document.createElement('datalist'), listed=document.createElement('input');listed.required=true;datalist.append(listed);form.append(datalist);result.datalist=[listed.willValidate,listed.validity.valueMissing];
  result.selectSizes=['-1','-0','1.5','+1','01','0x2','1e2','2','2147483648','4294967295','4294967296','Infinity'].map(size=>{const el=document.createElement('select');el.required=true;el.setAttribute('size',size);el.innerHTML='<option selected value="">empty</option>';form.append(el);return {size,missing:el.validity.valueMissing}});
  result.datetimeBoundary=['275760-09-12T23:59:59.999','275760-09-13T00:00','275760-09-13T00:00:00.001','275760-09-13T23:59'].map(value=>{const el=make('datetime-local');el.value=value;return {input:value,value:el.value,valid:el.validity.valid}});
  const reserved=['!','#','&','-', '%',',',':',';','<','=','>','@','`','~'];
  result.legacyEscapes=reserved.flatMap(char=>['x',char].map(value=>{const pattern='[\\'+char+']',el=make();el.pattern=pattern;el.value=value;return {pattern,value,mismatch:el.validity.patternMismatch}}));
  result.leadingCaret=['[^^]','[^^^]','[^-a]','[^]'].flatMap(pattern=>['^','x'].map(value=>{const el=make();el.pattern=pattern;el.value=value;return {pattern,value,mismatch:el.validity.patternMismatch}}));
  result.combinedEscapes=["[\\!\\#]", "[^\\!\\#]", "[!-\\~]", "[\\^^]", "\\!", "\\#"].flatMap(pattern=>['^','!','#','x'].map(value=>{const el=make();el.pattern=pattern;el.value=value;return {pattern,value,mismatch:el.validity.patternMismatch}}));
  external.remove();form.remove();return result;
})()
