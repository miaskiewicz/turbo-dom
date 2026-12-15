function probe(document) {
  const input = document.createElement('input');
  const values = [null, '', 'text', 'TEXT', 'search', 'SEARCH', 'url', 'tel', 'password', 'email', 'number', 'range', 'date', 'datetime-local', 'datetime', 'month', 'week', 'time', 'color', 'checkbox', 'radio', 'file', 'hidden', 'submit', 'image', 'reset', 'button', 'bogus', ' text ', 'K', 'İ', 'ſearch'];
  return values.map(value => {
    if (value === null) input.removeAttribute('type'); else input.setAttribute('type', value);
    let result;
    try { input.createValueRange(0,0); result = 'ok'; } catch (e) { result = e.name; }
    return [value, input.type, result];
  });
}
