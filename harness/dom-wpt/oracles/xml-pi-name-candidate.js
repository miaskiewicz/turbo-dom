Promise.resolve(JSON.stringify((() => {
  try {
    const node = document.createProcessingInstruction('\ufffd', 'x');
    return { result: 'accepted', nodeName: node.nodeName };
  } catch (error) {
    return { result: 'exception', name: error.name };
  }
})()))
