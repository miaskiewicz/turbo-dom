test('installed Jest globals preserve frozen-base and label boundaries',()=>{
 expect(document.defaultView).toBe(globalThis);
 document.head.innerHTML='<base href="assets/">';
 document.body.innerHTML='<label for=x id=l></label><input id=x><div id=h></div>';
 const label=document.getElementById('l'),input=document.getElementById('x');
 expect(label.control).toBe(input);
 expect(document.baseURI).toBe('https://jest.test/start/assets/');
 history.pushState(null,'','/changed/');
 expect(document.baseURI).toBe('https://jest.test/start/assets/');
 const shadow=document.getElementById('h').attachShadow({mode:'closed'});
 shadow.innerHTML='<base href=ignored/><label for=x></label><input id=x>';
 expect(shadow.querySelector('label').control).toBe(shadow.querySelector('input'));
 expect(input.labels.length).toBe(1);
 expect(document.baseURI).toBe('https://jest.test/changed/assets/');
});
