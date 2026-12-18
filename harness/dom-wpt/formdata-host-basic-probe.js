async function probe(document) {
 const out={}; const err = fn => {try{return ['ok',fn()]}catch(e){return [e.name]}};
 const f = new File([new Uint8Array([0,255,42])], 'a\ud800.txt', {type:'TEXT/PLAIN',lastModified:123});
 const data=new FormData(); data.append('x','a');data.append('x','b');data.set('x','c');data.append('file',f);
 out.basic=[f.name,f.type,f.lastModified,f.size,Array.from(await f.bytes()),data.getAll('x'),[...data.keys()],data.get('file')===f];
 const b = new Blob(['\ufeffhi']);out.slice=[await b.text(),await b.slice(-2).text(),await b.slice(1,Infinity,'TEXT/PLAIN').text(),b.slice(1,2,'TEXT/PLAIN').type];
 out.invalid=[err(()=>new File([],Symbol())),err(()=>new Blob(null)),err(()=>data.append('x','y','z')),err(()=>FormData.prototype.get.call({},'x')),err(()=>Object.getOwnPropertyDescriptor(File.prototype,'name').get.call({}))];
 const form=document.createElement('form'),input=document.createElement('input');input.name='field';input.value='v';form.append(input);let eventData;form.addEventListener('formdata',e=>{eventData=e.formData;e.formData.append('z','q')});const fd=new FormData(form);out.form=[fd.get('field'),fd.get('z'),eventData!==fd,[...fd.keys()]];
 return out;
}
