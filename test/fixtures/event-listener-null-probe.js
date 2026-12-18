(() => {
  const target = new EventTarget();
  const keys = [];
  const options = new Proxy({}, {get(_target, key) { keys.push(key); }});
  target.addEventListener('x', null, options);
  const add = keys.splice(0);
  target.removeEventListener('x', null, options);
  return [add, keys];
})()
