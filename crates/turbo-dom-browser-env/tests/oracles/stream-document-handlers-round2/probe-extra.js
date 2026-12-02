(() => {
  const d=document.implementation.createHTMLDocument('');
  let calls=0, poison=0;
  d.onreadystatechange=()=>{calls+=100;};
  Object.defineProperty(Object.prototype,'handlers',{
    configurable:true,
    get(){poison++;throw Error('inherited handlers read');},
    set(){poison++;throw Error('inherited handlers write');}
  });
  let error=null, cleared=false;
  try {
    d.open();
    cleared=d.onreadystatechange===null;
    d.onreadystatechange=()=>{calls++;};
    d.write('<p>ok</p>'); d.close();
  } catch(e) {error=e.message;}
  finally {delete Object.prototype.handlers;}
  return [cleared,calls,d.readyState,poison,error];
})();
