(() => {
  const out=[], describe=fn=>{try {const value=fn();return {ok:true,value}} catch(error) {return {error:error.name}}};
  const descriptor=(el,key)=>{for(let p=el;p;p=Object.getPrototypeOf(p)){const row=Object.getOwnPropertyDescriptor(p,key);if(row)return row}};
  for(const tag of ['input','textarea']) {
    const el=document.createElement(tag), wrong=[document.createElement('div'),document.createElement(tag==='input'?'textarea':'input'),document.createElement('select'),Object.create(Object.getPrototypeOf(el))];
    for(const key of ['validity','willValidate','validationMessage']) {
      const get=descriptor(el,key).get;
      out.push({tag,key,good:describe(()=>key==='validity'?get.call(el).valid:get.call(el)),wrong:wrong.map(receiver=>describe(()=>get.call(receiver)))});
    }
    for(const key of ['checkValidity','reportValidity','setCustomValidity']) {
      const method=el[key];let conversions=0;
      out.push({tag,key,good:describe(()=>method.call(el,'')),wrong:wrong.map(receiver=>describe(()=>method.call(receiver,{toString(){conversions++;return ''}}))),conversions});
    }
    el.setCustomValidity('custom');out.push({tag,invalid:[el.checkValidity(),el.reportValidity(),el.validationMessage,el.validity.customError]});el.setCustomValidity('');
  }
  for(const type of ['number','range','time','datetime-local']) for(const step of ['any','ANY','Any','AnY','  any','any ']) {
    const el=document.createElement('input');el.type=type;el.step=step;el.value=type==='number'||type==='range'?'0.5':type==='time'?'12:00:00.001':'2026-01-01T12:00:00.001';
    out.push({type,step,value:el.value,mismatch:el.validity.stepMismatch});
  }
  const largeRanges=[['-1e308','1e308'],['1e308','1.5e308'],['-1.5e308','-1e308'],['1.7e308','1.79e308'],['5e-324','1e-323'],['0','1e308'],['1e308','-1e308'],['1e-10000','1e-323']];
  for(const [min,max] of largeRanges) for(const step of ['any','','1e308','1e-320']) {
    const el=document.createElement('input');el.type='range';el.min=min;el.max=max;if(step)el.step=step;el.value='';
    out.push({range:{min,max,step},value:el.value,valid:el.validity.valid,finite:Number.isFinite(Number(el.value))});
  }
  for(const value of ['0.5','12.5','-12.5','100','7.5e307']) {
    const el=document.createElement('input');el.type='range';el.min='-1e308';el.max='1e308';el.step=value==='7.5e307'?'1e308':'any';el.value=value;out.push({largeValue:value,value:el.value,valid:el.validity.valid});
  }
  const initial=document.createElement('input');initial.type='range';initial.setAttribute('value','0.5');initial.max='1e308';initial.step='1e-320';out.push({largeInitial:initial.value,valid:initial.validity.valid});
  for(const mode of ['fill','detach','disable']) {
    const form=document.createElement('form'), first=document.createElement('input'), second=document.createElement('input'), events=[];
    first.required=second.required=true;form.append(first,second);document.body.append(form);
    first.addEventListener('invalid',()=>{if(mode==='fill')second.value='ok';else if(mode==='detach')second.remove();else second.disabled=true;});
    form.addEventListener('invalid',event=>events.push(event.target===first?'first':'second'),true);
    out.push({mode,check:form.checkValidity(),events});form.remove();
  }
  return out;
})()
