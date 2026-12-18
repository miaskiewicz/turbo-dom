function probe(document,other){
 const out=[];for(const tag of ['input','textarea']){const form=document.createElement('form'),el=document.createElement(tag);el.defaultValue='base';form.append(el);document.body.append(form);let calls=0;
  for(const name of ['__value','__selStart','__selEnd','__selDir'])Object.defineProperty(el,name,{configurable:true,get(){calls++;throw Error('guest')},set(){calls++;throw Error('guest')}});
  try{el.value='abcdef';el.setSelectionRange(1,4);out.push([tag,'set',el.value,el.selectionStart,el.selectionEnd,el.selectionDirection]);el.setRangeText('XY',1,4,'select');out.push([tag,'replace',el.value,el.selectionStart,el.selectionEnd]);
   other.adoptNode(el);out.push([tag,'adopt',el.value,el.selectionStart,el.selectionEnd]);form.append(el);form.reset();out.push([tag,'reset',el.value]);
  }catch(e){out.push([tag,'error',e.name,e.message]);}out.push([tag,'calls',calls]);form.remove();}
 const reentrant=document.createElement('input');reentrant.value='old';let conversions=0;
 reentrant.value={toString(){conversions++;reentrant.value='x';return 'outer';}};out.push(['reentry',reentrant.value,reentrant.selectionStart,reentrant.selectionEnd,conversions]);
 try{reentrant.value={toString(){throw Error('conversion');}};}catch(e){out.push(['throw',e.message,reentrant.value,reentrant.selectionStart,reentrant.selectionEnd]);}
 reentrant.value='old';reentrant.value={toString(){reentrant.value='x';return 'old';}};out.push(['reentrySame',reentrant.value,reentrant.selectionStart,reentrant.selectionEnd]);
 const input=document.createElement('input');input.type='file';let fileError;try{input.setSelectionRange(0,1);}catch(e){fileError=e.name;}out.push(['file',input.selectionStart,input.selectionEnd,fileError]);input.type='text';out.push(['typeBack',input.selectionStart,input.selectionEnd]);
 const select=document.createElement('select');select.innerHTML='<option value="a">a</option><option value="b">b</option>';select.value='b';out.push(['select',select.value,select.selectedIndex]);
 const frozen=document.createElement('input');Object.freeze(frozen);try{frozen.value='frozen';frozen.setSelectionRange(1,3);out.push(['frozen',frozen.value,frozen.selectionStart,frozen.selectionEnd]);}catch(e){out.push(['frozen',e.name]);}
 return out;
}
