function probe(document) {
 const input=document.createElement('input'), option=document.createElement('option');
 input.type='checkbox'; input.checked=true; option.selected=true;
 input.__checked=false; option.__selected=false;
 const fakeData=[input.checked,option.selected];
 let reads=0;
 Object.defineProperty(input,'__checked',{configurable:true,get(){reads++;throw Error('guest')}});
 Object.defineProperty(option,'__selected',{configurable:true,get(){reads++;throw Error('guest')}});
 const fakeGetters=[input.checked,option.selected,reads];
 input.checked=false;option.selected=false;
 return {fakeData,fakeGetters,afterWrite:[input.checked,option.selected,reads]};
}
