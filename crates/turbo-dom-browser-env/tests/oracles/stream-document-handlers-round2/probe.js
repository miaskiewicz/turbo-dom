(() => {
  const d=document.implementation.createHTMLDocument('');
  let calls=0;
  d.onreadystatechange=()=>{calls+=100;};
  d.open();
  const cleared=d.onreadystatechange===null;
  d.onreadystatechange=()=>{calls++;};
  d.write('<p>ok</p>'); d.close();
  return [cleared,calls,d.readyState];
})();
