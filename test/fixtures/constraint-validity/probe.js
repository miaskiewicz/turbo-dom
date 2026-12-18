(() => {
  const out = [], form = document.createElement('form'); document.body.append(form);
  function record(label, el) {
    out.push({label, message:!(el.type==='time'&&el.min>el.max)&&(el.validity.valueMissing||el.validity.patternMismatch||el.validity.customError||el.validity.valid)?el.validationMessage:undefined, validSelector:el.matches(':valid'), invalidSelector:el.matches(':invalid'), willValidate:el.willValidate, flags:['valueMissing','typeMismatch','patternMismatch','tooLong','tooShort','rangeUnderflow','rangeOverflow','stepMismatch','badInput','customError','valid'].map(k=>el.validity[k]), check:el.checkValidity()});
  }
  function input(type, attrs = {}, value = '') {
    const el = document.createElement('input'); el.type = type;
    for (const [k,v] of Object.entries(attrs)) el.setAttribute(k,v);
    el.value = value; form.append(el); return el;
  }
  const required = input('text', {required:''}); record('required empty',required);
  const live = required.validity; required.value='ok'; record('required filled',required); out.push({live:live===required.validity, valid:live.valid});
  required.setCustomValidity('fail'); record('custom error',required); out.push({message:required.validationMessage}); required.setCustomValidity('');
  required.disabled=true; required.value=''; record('disabled required',required); required.disabled=false; required.readOnly=true; record('readonly required',required);
  for(const t of ['hidden','button','reset','submit','image','color']) record(t,input(t,{required:''}));
  const cb = input('checkbox',{required:''}); record('checkbox empty',cb);cb.checked=true;record('checkbox checked',cb);
  record('email bad',input('email',{},'bad'));record('email good',input('email',{},'a@b'));record('email multiple',input('email',{multiple:''},'a@b,c@d'));
  record('email multiple pattern',input('email',{multiple:'',pattern:'[a-z]@[a-z]'},'a@b,c@d'));
  record('email multiple pattern mismatch',input('email',{multiple:'',pattern:'[a-z]@[a-z]'},'a@b,cc@d'));
  record('url bad',input('url',{},'relative'));record('url good',input('url',{},'https://a.test'));
  record('pattern mismatch',input('text',{pattern:'[a-z]+'},'123'));record('pattern empty',input('text',{pattern:'[a-z]+'},''));record('pattern invalid',input('text',{pattern:'['},'123'));
  record('length script value',input('text',{minlength:'5',maxlength:'1'},'abc'));
  for(const [label,attrs,value] of [['number step',{},'1.5'],['number min',{min:'2'},'1'],['number max',{max:'2'},'3'],['number step any',{step:'any'},'1.5'],['number base',{value:'.5'},'1.5']]) record(label,input('number',attrs,value));
  const select=document.createElement('select');select.required=true;select.innerHTML='<option value="">Pick</option><option value="a">A</option>';form.append(select);record('select placeholder',select); select.value='a';record('select chosen',select);
  const ta=document.createElement('textarea');ta.required=true;form.append(ta);record('textarea empty',ta);
  const fieldset=document.createElement('fieldset');fieldset.disabled=true;fieldset.innerHTML='<legend><input required></legend><input required>';form.append(fieldset);record('legend exemption',fieldset.firstChild.firstChild);record('fieldset disabled',fieldset.lastChild);
  const temporalCases = {
    date:['2024-02-29','2023-02-29','0000-01-01','10000-01-01','999999-01-01','275760-09-13','275760-09-14'],
    month:['2026-01','2026-13','999999-01','275760-09','275760-10'],
    week:['2020-W53','2021-W53','0001-W01','275760-W37','275760-W38'],
    time:['12:30','23:59:59.999','12:00:00.1234','24:00','12:00:00.000'],
    'datetime-local':['2026-01-01 12:30','2026-01-01T12:30:00.000','2023-02-29T12:30','2026-01-01T12:30:01.100'],
    range:['','0','0.5','101','garbage'],number:['1.','+1','1e2','1e999',' 1 ']
  };
  for(const [t,values] of Object.entries(temporalCases)) for(const v of values) {
    const el=input(t,{},v);record(t+' '+v,el);out.push({value:el.value});
  }
  for(const [t,min,max,value,step] of [
    ['date','2026-01-02','2026-01-10','2026-01-01','2'],['date','','','2026-01-02','2'],
    ['month','2026-02','2026-05','2026-01','2'],['week','2026-W02','2026-W10','2026-W03','2'],
    ['time','23:00','01:00','12:00','any'],['time','23:00','01:00','23:30','any'],['time','23:00','01:00','00:30','any'],
    ['time','','','12:30:00.001','0.001'],['datetime-local','2026-01-01T12:00','','2026-01-01T12:00:01','2'],
    ['range','10','1','50','1'],['range','0','10','4','3'],['range','0','1','1','2'],['range','0','10','4.5','any'],
    ['number','0.1','','0.3','0.1']
  ]) {const el=input(t,{min,max,step},value);record([t,min,max,value,step].join(' '),el);out.push({value:el.value});}
  const radio1=input('radio',{name:'required-radio',required:''}),radio2=input('radio',{name:'required-radio'});
  record('radio missing required peer',radio2);radio1.checked=true;record('radio group checked',radio2);
  for(const t of ['email','text','number','select','textarea','fieldset','output']) {
    const el=t==='select'||t==='textarea'||t==='fieldset'||t==='output'?document.createElement(t):input(t,{},'bad');
    if(!el.parentNode)form.append(el);el.setCustomValidity('custom');el.disabled=true;record('custom disabled '+t,el);
  }
  const events=[]; form.addEventListener('invalid',e=>{events.push([e.target.localName,e.bubbles,e.cancelable]);e.preventDefault()},true);out.push({form:form.checkValidity(),events,validSelector:form.matches(':valid'),invalidSelector:form.matches(':invalid')});
  form.remove(); return out;
})()
