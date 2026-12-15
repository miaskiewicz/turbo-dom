// A narrow check for the opt-in standalone host, not File API certification.
export const FORM_DATA_HOST_SOURCE = 'dom/nodes/getElementById-namespaced-id.html';
export const FORM_DATA_HOST_MODEL = 'experimental-byte-file-formdata-v3';
export const FORM_DATA_HOST_MARKER = 'turbo-dom-wpt-experimental-file-host-v1';
export const FORM_DATA_HOST_RESOURCES = Object.freeze({
  [FORM_DATA_HOST_SOURCE]:'fff60d61f29088f5e7444fd0c159c5d112bc5ac4db9afa7fd43e8e912843bb47',
  'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa',
  'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae',
});
export function validFormDataHostResources(file, resources) {
  return file !== FORM_DATA_HOST_SOURCE || (Object.keys(resources).length === Object.keys(FORM_DATA_HOST_RESOURCES).length && Object.entries(FORM_DATA_HOST_RESOURCES).every(([path, hash]) => resources[path] === hash));
}
export function validFormDataHostEvidence(host) {
  return host?.model === FORM_DATA_HOST_MODEL && host?.proof === 'brand-bytes-form-event' && host?.scope === 'provisional';
}
export const FORM_DATA_HOST_PROOF = `(async()=>{
  try {
    const bytes=new Uint8Array([0,255,42]), file=new File([bytes],'a.bin',{type:'TEXT/PLAIN',lastModified:123});
    bytes[0]=77;
    const array=await file.bytes();
    if (!(file instanceof File) || !(file instanceof Blob) || file.name!=='a.bin' || file.type!=='text/plain' || file.lastModified!==123 || file.size!==3 || array.length!==3 || array[0]!==0 || array[1]!==255 || array[2]!==42) return false;
    let badFile=false,badForm=false;
    try { Object.getOwnPropertyDescriptor(File.prototype,'name').get.call({}); } catch(e) { badFile=e instanceof TypeError; }
    try { FormData.prototype.get.call({},'a'); } catch(e) { badForm=e instanceof TypeError; }
    if (!badFile || !badForm) return false;
    const form=document.createElement('form'), input=document.createElement('input');
    input.name='a'; input.value='one'; form.append(input); let eventData;
    form.addEventListener('formdata',e=>{eventData=e.formData;e.formData.append('z','two')});
    const data=new FormData(form); data.append('file',file);
    return eventData!==data && eventData.get('a')==='one' && data.get('z')==='two' && data.get('file')===file && [...data].length===3;
  } catch { return false; }
})()`;

export const FORM_DATA_HOST_SENTINEL = `test(()=>assert_true(false,'file host sentinel'),'file host sentinel')`;
export const FORM_DATA_HOST_NAMES = Object.freeze(['append','change','remove','replace'].map(op=>`${op} a namespaced ID preserves ID lookup and form association`));
