function probe(document) {
  const control = document.createElement('input'); control.value = 'abcd';
  const range = control.createValueRange(1, 3);
  const read = () => {
    try { return [range.getClientRects().length, range.getBoundingClientRect().width > 0]; }
    catch (error) { return [error.name]; }
  };
  const detached = read(); document.body.append(control);
  const connected = read(); range.disconnect();
  const disconnected = read(); control.remove();
  return {detached, connected, disconnected};
}
