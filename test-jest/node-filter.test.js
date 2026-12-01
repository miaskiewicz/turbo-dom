test('NodeFilter is installed by the shared environment surface', () => {
  expect(NodeFilter).toBe(window.NodeFilter);
  document.body.innerHTML = '<p>Hello <b>world</b></p>';
  const iterator = document.createNodeIterator(document.body, NodeFilter.SHOW_TEXT);
  expect(iterator.nextNode().data).toBe('Hello ');
  expect(iterator.nextNode().data).toBe('world');
  expect(iterator.nextNode()).toBe(null);
});
