(() => {
  const rows = [];
  function record(name, html, shadow = false) {
    const host = document.createElement('div'); document.body.append(host);
    const root = shadow ? host.attachShadow({mode:'open'}) : host;
    root.innerHTML = html;
    const label = root.querySelector('label');
    const clicks = [];
    for (const node of root.querySelectorAll('[id]')) node.addEventListener('click', () => clicks.push(node.id));
    label.dispatchEvent(new MouseEvent('click', {bubbles:true,cancelable:true}));
    rows.push({name, control:label.control?.id ?? null, clicks});
    host.remove();
  }
  record('explicit nonlabelable', '<label for=x></label><div id=x></div>');
  record('explicit hidden', '<label for=x></label><input id=x type=hidden>');
  record('implicit hidden skipped', '<label><input id=h type=hidden><input id=x type=checkbox></label>');
  record('implicit uppercase hidden skipped', '<label><input id=h type=HIDDEN><input id=x type=checkbox></label>');
  record('empty for blocks implicit', '<label for=""><input id=x type=checkbox></label>');
  record('duplicate nonlabelable first', '<label for=x></label><div id=x></div><input id=x type=checkbox>');
  record('explicit shadow', '<label for=x></label><input id=x type=checkbox>', true);
  record('implicit shadow', '<label><input id=x type=checkbox></label>', true);
  record('valid explicit', '<label for=x></label><input id=x type=checkbox>');
  record('valid implicit', '<label><input id=x type=checkbox></label>');
  return rows;
})()
