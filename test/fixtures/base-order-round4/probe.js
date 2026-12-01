(() => {
  const rows = [];
  const reset = () => {
    history.replaceState(null, '', 'https://example.com/shop/list');
    document.head.innerHTML = '';
    document.body.innerHTML = '<a href="item"></a><section id="early"><div id="deep"></div></section><section id="late"></section>';
  };
  const base = (id, href) => { const b=document.createElement('base'); b.id=id; b.href=href; return b; };
  const state = label => rows.push({label, base:document.baseURI, anchor:document.querySelector('a').href, order:Array.from(document.querySelectorAll('base')).map(b=>b.id)});
  reset();
  const deep=base('deepbase','deep/'), shallow=base('shallowbase','shallow/');
  document.getElementById('late').append(shallow);
  history.replaceState(null,'','/phase/two');
  document.getElementById('deep').append(deep); state('deep preceding shallow');
  history.replaceState(null,'','/phase/three'); state('both frozen after navigation');
  document.getElementById('late').append(deep); state('move first after shallow');
  document.getElementById('early').prepend(shallow); state('move shallow before deep');
  document.getElementById('early').append(deep); state('move deep within earlier ancestor');
  shallow.remove(); state('remove first leaves moved deep');
  reset();
  const first=base('first','one/'), second=base('second','two/');
  document.getElementById('deep').append(first); document.getElementById('late').append(second);
  history.replaceState(null,'','/other/list');
  document.getElementById('late').before(document.getElementById('early')); state('reorder ancestor without base move');
  document.body.prepend(document.getElementById('late')); state('ancestor makes second first');
  const host=document.createElement('div'); document.body.prepend(host);
  host.attachShadow({mode:'open'}).append(base('shadow','shadow/')); state('shadow base ignored before light first');
  second.remove(); first.remove(); state('shadow only ignored');
  const wrapper=document.createElement('div'); wrapper.append(base('detachednested','nested/'));
  history.replaceState(null,'','/nested/list'); document.head.append(wrapper); state('detached nested base insertion');
  history.replaceState(null,'','/final/list'); state('nested base frozen');
  return rows;
})()
