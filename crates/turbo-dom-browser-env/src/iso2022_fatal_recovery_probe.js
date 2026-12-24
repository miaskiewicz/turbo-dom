(() => {
  const decoder = new TextDecoder('iso-2022-jp', {fatal:true});
  const values=[];
  for(const bytes of [[27],[40],[66],[27],[40],[66],[65]]) {
    try { values.push(decoder.decode(Uint8Array.from(bytes),{stream:true})); }
    catch(error) { values.push(error.name); }
  }
  try { values.push(decoder.decode()); } catch(error) { values.push(error.name); }
  return JSON.stringify(values);
})()
