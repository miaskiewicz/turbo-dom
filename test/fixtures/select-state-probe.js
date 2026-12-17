(function probe(document) {
  const out = {};
  const root = document.createElement('main'); document.body.append(root);
  function select(attrs = '', choices = '<option value="a">A</option><option value="b">B</option>') {
    root.innerHTML = '<form><select required '+attrs+'>'+choices+'</select></form>'; return root.firstChild.firstChild;
  }
  function snap(s) { return [s.selectedIndex,s.value,s.selectedOptions.length,s.validity.valueMissing,s.querySelectorAll('option:checked').length]; }
  let s=select(); out.initial=snap(s);
  s.selectedIndex=-1; out.clear=snap(s); s.className='x'; out.class=snap(s);
  s.append(document.createElement('option')); out.append=snap(s);
  s=select(); s.value='missing'; out.missing=snap(s);
  s=select(); s.selectedIndex=99; out.outOfRange=snap(s);
  for(const size of ['2','0','1','+2',' 2garbage','4294967296','invalid']) out['size:'+size]=snap(select('size="'+size+'"'));
  let count=0; s=select(); s.selectedIndex={valueOf(){count++;return 1.8}}; out.indexCoercion=[count,snap(s)];
  count=0; s=select(); s.value={toString(){count++;return 'b'}}; out.valueCoercion=[count,snap(s)];
  for(const value of [-1,99,1.8,NaN,Infinity,4294967297,-4294967295]) {s=select();s.selectedIndex=value;out['index:'+value]=snap(s);}
  for(const multiple of ['', 'multiple']) { s=select(multiple,'<option value="x">A</option><option value="x">B</option>'); s.value='x'; out['duplicate:'+multiple]=snap(s); }
  s=select();s.options[1].selected=true;s.options[1].selected=false;out.optionClear=snap(s);
  s=select();s.selectedIndex=-1;s.options[1].selected=false;out.emptyThenOption=snap(s);
  const changes={
    text:s=>s.options[0].text='z', value:s=>s.options[0].value='z',
    disabled:s=>s.options[0].disabled=true, size:s=>s.setAttribute('size','1'),
    multiple:s=>s.multiple=false, selected:s=>s.options[1].setAttribute('selected',''),
    appenddiv:s=>s.append(document.createElement('div')), appendtext:s=>s.append('hi'),
    optionclass:s=>s.options[0].className='x', remove:s=>s.options[0].remove(),
    optgroup:s=>{const group=document.createElement('optgroup');group.innerHTML='<option value="c">C</option>';s.append(group)},
  };
  for(const [name,change] of Object.entries(changes)) {s=select();s.selectedIndex=-1;change(s);out['mutation:'+name]=snap(s);}
  s=select();s.value='missing';s.form.reset();out.reset=snap(s);
  s=select('','<option selected value="a">A</option><option selected value="b">B</option>');out.lastDefault=snap(s);
  s=select();s.options[1].selected=false;s.options[1].defaultSelected=true;out.dirtyDefault=snap(s);
  s=select();s.options[1].selected=true;s.options[1].selected=false;s.options[1].defaultSelected=true;out.dirtyChanged=snap(s);
  s=select();s.options[1].defaultSelected=true;out.defaultSelected=snap(s);s.form.reset();out.resetDefault=snap(s);
  s=select();s.selectedIndex=1;s.options[0].defaultSelected=true;out.defaultEarlier=snap(s);
  s=select();s.options[1].defaultSelected=true;s.options[1].defaultSelected=false;out.removeDefault=snap(s);
  s=select('multiple');s.selectedIndex=-1;out.multiClear=snap(s);
  s=select('','<optgroup disabled><option value="a">A</option></optgroup><option value="b">B</option>');out.disabledGroup=snap(s);
  s=select('','<option disabled>A</option>');out.allDisabled=snap(s);
  s=select('multiple');s.options[0].selected=true;s.options[1].selected=true;out.multiSelected=snap(s);
  s=select();s.selectedIndex=-1;document.body.append(document.createElement('div'));out.unrelatedTree=snap(s);
  for(const property of ['value','selectedIndex']) for(const value of [Symbol('x'),1n]) {
    s=select();let error=null;try{s[property]=value}catch(e){error=e.name}out[property+':'+typeof value]=[error,snap(s)];
  }
  for(const observed of [false,true]) for(const kind of ['innerHTML','replaceChildren','textContent']) {
    s=select();let observer;if(observed){observer=new document.defaultView.MutationObserver(()=>{});observer.observe(s,{childList:true,subtree:true});}
    s.selectedIndex=-1;
    if(kind==='innerHTML')s.innerHTML='<option value="c">C</option>';
    else if(kind==='replaceChildren'){const option=document.createElement('option');option.value='c';s.replaceChildren(option)}
    else {s.textContent='text';const option=document.createElement('option');option.value='c';s.append(option)}
    out[kind+':'+observed]=snap(s);if(observer)observer.disconnect();
  }
  s=select();let reads=0;Object.defineProperty(s.options[0],'value',{get(){reads++;throw Error('guest value')}});s.value='b';out.hostileValue=[reads,s.selectedIndex];
  s=select('', '<option>  A \n B  </option><option>C</option>');s.value='A B';out.textValue=[s.selectedIndex,s.validity.valueMissing];
  s=select();s.options[0].firstChild.data='changed';out.characterData=snap(s);
  s=select();const div=document.createElement('div');s.append(div);s.selectedIndex=-1;div.remove();out.removeDiv=snap(s);
  s=select();const group=document.createElement('optgroup');s.append(group);s.selectedIndex=-1;group.remove();out.removeGroup=snap(s);
  s=select();s.selectedIndex=1;s.moveBefore(s.options[1],s.options[0]);out.moveSelected=snap(s);
  const orphan=document.createElement('option');orphan.selected=true;out.orphanTrue=orphan.selected;orphan.selected=false;out.orphanFalse=orphan.selected;
  s=select();const form=s.form;form.insertAdjacentHTML('beforeend','<input value="x"><textarea>z</textarea><button>go</button>');form.reset();out.mixedReset=snap(s);
  const plain=document.createElement('div');plain.selected=true;out.plainSelected=plain.selected;
  s=select();let hooks=0;Object.defineProperty(s,'__autoSelected',{set(){hooks++;throw Error('guest memo')}});s.selectedIndex=-1;s.value='b';s.options[0].selected=true;out.hostileMemo=[hooks,s.selectedIndex];
  s=select();let coercions=0;s.value={toString(){coercions++;s.innerHTML='<option value="c">C</option>';return 'c'}};out.reentrantValue=[coercions,snap(s)];
  s=select();s.selectedIndex={valueOf(){s.innerHTML='<option value="c">C</option>';return 0}};out.reentrantIndex=snap(s);
  s=select();s.selectedIndex=-1;root.className='unrelated';out.parentAttribute=snap(s);
  s=select('', '<optgroup><option value="a">A</option></optgroup><option value="b">B</option>');s.selectedIndex=-1;s.firstChild.disabled=true;out.groupDisabledMutation=snap(s);
  s=select();s.selectedIndex=-1;s.options[1].setAttributeNS('urn:test','x:selected','');out.namespacedSelected=snap(s);
  root.remove();return out;
})
