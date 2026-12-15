Promise.resolve(JSON.stringify((() => {
  const target = new EventTarget(), order = [];
  target.addEventListener('probe', () => order.push('bubbling'));
  target.addEventListener('probe', () => order.push('capturing'), true);
  target.dispatchEvent(new Event('probe', { bubbles: true }));
  return { order };
})()))
