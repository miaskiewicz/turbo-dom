(() => {
 const rows=[];
 document.head.innerHTML='<base href="assets/">';
 document.body.innerHTML='<a href="edit"></a><x-unrelated-base-test></x-unrelated-base-test>';
 history.replaceState(null,'','/new/list');
 const state=label=>rows.push({label,base:document.baseURI,anchor:document.querySelector('a').href});
 state('before upgrade');
 customElements.define('x-unrelated-base-test', class extends HTMLElement {});
 state('after upgrade');
 document.querySelector('base').href='assets/';
 state('actual href mutation refreshes');
 return rows;
})()
