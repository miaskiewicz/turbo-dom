(() => {
  const out=[], capture=fn=>{try{return fn()}catch(error){return {error:error.name}}};
  const restore=(object,key,descriptor)=>{if(descriptor)Object.defineProperty(object,key,descriptor);else delete object[key]};
  for(const mode of ['owned','parsed']) {
    const host=document.createElement('div');document.body.append(host);
    let fieldset,input;
    if(mode==='parsed') {host.innerHTML='<fieldset disabled><input required></fieldset>';fieldset=host.firstChild;input=fieldset.firstChild;}
    else {fieldset=document.createElement('fieldset');fieldset.disabled=true;input=document.createElement('input');input.required=true;fieldset.append(input);host.append(fieldset);}
    const parent=Object.getOwnPropertyDescriptor(input,'parentNode');
    Object.defineProperty(input,'parentNode',{configurable:true,value:null});out.push({mode,case:'parent value',answer:capture(()=>[input.willValidate,input.checkValidity()])});
    let calls=0;Object.defineProperty(input,'parentNode',{configurable:true,get(){calls++;throw Error('parent getter')}});out.push({mode,case:'parent getter',answer:capture(()=>[input.willValidate,input.checkValidity()]),calls});restore(input,'parentNode',parent);
    fieldset.disabled=false;
    for(const key of ['__attrs','__kids']) {
      const descriptor=Object.getOwnPropertyDescriptor(input,key);Object.defineProperty(input,key,{configurable:true,value:[]});out.push({mode,case:key+' array',answer:capture(()=>input.validity.valueMissing)});restore(input,key,descriptor);
      calls=0;Object.defineProperty(input,key,{configurable:true,get(){calls++;throw Error(key+' getter')}});out.push({mode,case:key+' getter',answer:capture(()=>input.validity.valueMissing),calls});restore(input,key,descriptor);
    }
    input.pattern='[a-z]';input.value='1';const attr=input.getAttributeNode('pattern');let proto=attr;while(!Object.getOwnPropertyDescriptor(proto,'value'))proto=Object.getPrototypeOf(proto);const setter=Object.getOwnPropertyDescriptor(proto,'value').set;
    Object.defineProperty(attr,'value',{configurable:true,get(){throw Error('Attr getter')}});setter.call(attr,'[0-9]');out.push({mode,case:'live Attr with own value getter',answer:capture(()=>input.validity.patternMismatch)});delete attr.value;
    host.remove();
  }
  const form=document.createElement('form'), input=document.createElement('input');input.required=true;form.append(input);document.body.append(form);
  const children=Object.getOwnPropertyDescriptor(form,'__kids');Object.defineProperty(form,'__kids',{configurable:true,value:[]});out.push({case:'form child shadow',answer:form.checkValidity()});restore(form,'__kids',children);form.remove();
  const select=document.createElement('select');select.required=true;select.innerHTML='<option selected value="ok">OK</option>';const options=Object.getOwnPropertyDescriptor(select,'__kids');Object.defineProperty(select,'__kids',{configurable:true,value:[]});out.push({case:'select child shadow',answer:select.validity.valueMissing});restore(select,'__kids',options);
  return out;
})()
