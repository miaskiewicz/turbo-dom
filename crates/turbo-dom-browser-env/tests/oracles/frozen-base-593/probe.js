(() => {
  const rows = [];
  function state(label, doc = document) {
    rows.push({label, url:doc.URL, base:doc.baseURI,
      bases:Array.from(doc.querySelectorAll('base')).map(b => [b.getAttribute('href'), b.href]),
      anchor:doc.querySelector('a')?.href ?? null,
      image:doc.querySelector('img')?.src ?? null,
      action:doc.querySelector('form')?.action ?? null});
  }
  function reset(html) {
    history.replaceState(null, '', 'https://example.com/shop/list');
    document.head.innerHTML = html;
    document.body.innerHTML = '<a href="edit"></a><img src="image.png"><form action="save"></form>';
  }
  function navigate(path = '/new/list') { history.replaceState(null, '', 'https://example.com' + path); }
  reset('<base id="b" href="assets/">');
  navigate(); state('initial base frozen before first read');
  document.body.appendChild(document.createElement('span')); state('unrelated insertion');
  document.getElementById('b').setAttribute('target', '_blank'); state('unrelated base attribute');
  document.getElementById('b').setAttribute('href', 'assets/'); state('same href write refreshes');
  navigate('/last/list'); state('second navigation stays frozen');
  document.getElementById('b').href = 'next/'; state('href property refreshes');
  document.getElementById('b').removeAttribute('href'); state('href removal fallback');
  document.getElementById('b').href = ''; state('empty href freezes current URL');
  navigate('/end/list'); state('empty href remains frozen');
  reset(''); navigate(); state('no base follows history');
  const detached = document.createElement('base'); detached.href = 'detached/';
  navigate('/insert/list'); document.head.appendChild(detached); state('detached href freezes at insertion');
  navigate('/reinsert/list'); detached.remove(); state('removed base fallback');
  document.head.appendChild(detached); state('reinsert refreshes');
  navigate('/move/list'); document.head.appendChild(detached); state('same-parent move refreshes');
  reset('<base id="first" href="one/"><base id="second" href="two/">');
  navigate(); document.getElementById('second').href = 'later/'; state('inactive href mutation leaves first frozen');
  document.getElementById('first').remove(); state('second becomes first');
  navigate('/third/list');
  const first = document.createElement('base'); first.href = 'front/';
  document.head.insertBefore(first, document.head.firstChild); state('new first inserted');
  navigate('/fourth/list'); first.removeAttribute('href'); state('first href removed activates next');
  first.href = 'again/'; state('first href restored');
  navigate('/fifth/list'); document.head.appendChild(first); state('first reordered after second');
  reset('<base target="_self"><base href="real/">'); navigate(); state('href-less base ignored');
  reset('<base href="data:text/plain,x">'); navigate(); state('data base freezes fallback');
  reset('<base href="javascript:1">'); navigate(); state('javascript base freezes fallback');
  reset('<base href="http://[">'); navigate(); state('invalid base frozen result');
  reset('<base href="assets/">'); navigate();
  const foreign = document.implementation.createHTMLDocument('foreign');
  foreign.body.innerHTML = '<a href="edit"></a><img src="image.png"><form action="save"></form>';
  const adopted = document.querySelector('base');
  foreign.adoptNode(adopted); state('source after adoption'); state('foreign before insertion', foreign);
  foreign.head.appendChild(adopted); state('foreign after insertion', foreign);
  document.head.appendChild(document.adoptNode(adopted)); state('adopted back to source');
  reset('<base href="before/">'); navigate();
  document.head.innerHTML = '<base href="after/">'; state('innerHTML replacement refreshes');
  navigate('/replace/list');
  const replacement = document.createElement('base'); replacement.href = 'replacement/';
  document.head.replaceChild(replacement, document.head.firstChild); state('replaceChild refreshes');
  navigate('/empty/list'); document.head.textContent = ''; state('textContent removes base');
  return rows;
})()
