(() => {
  document.body.innerHTML = '<form id="a"><select id="select"><optgroup><option id="option">one</option></optgroup></select><label id="implicit"><input></label><label id="empty"></label><option id="orphan">two</option></form><form id="b"><input id="external"></form><label id="explicit" for="external"></label><section></section>';
  const get = id => document.getElementById(id);
  const owner = id => get(id).form?.id ?? null;
  const take = phase => ({phase, owners:['option','implicit','empty','orphan','explicit'].map(owner)});
  const result = [take('initial')];
  get('select').setAttribute('form', 'b');
  get('option').setAttribute('form', 'a');
  get('explicit').setAttribute('form', 'a');
  result.push(take('explicit select owner'));
  get('a').moveBefore(get('external'), null);
  result.push(take('external control moved'));
  get('b').moveBefore(get('implicit'), null);
  const option = get('option'); option.remove();
  result.push({phase:'option detached', owner:option.form?.id ?? null});
  const detached = document.createElement('option');
  result.push({phase:'new option', owner:detached.form?.id ?? null});
  result.push({phase:'label moved', owner:owner('implicit')});
  get('external').remove();
  result.push({phase:'explicit target removed', owner:owner('explicit')});
  return result;
})()
