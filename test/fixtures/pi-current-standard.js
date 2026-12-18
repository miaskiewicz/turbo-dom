(global, spec) => {
  const {document, DOMParser, MutationObserver} = global;
  let checks = 0;
  const eq = (actual, expected) => {
    if (JSON.stringify(actual) !== JSON.stringify(expected)) throw new Error(JSON.stringify({actual, expected}));
    checks++;
  };
  const xml = new DOMParser().parseFromString('<root/>', 'application/xml');
  for (const [doc, isXml] of [[document, false], [xml, true]]) {
    const pi = doc.createProcessingInstruction('x', 'a="x\ty\nz\r"');
    eq(pi.getAttribute('a'), spec ? 'x\ty\nz\r' : 'x y z ');
    pi.data = 'a="&#9;&#10;&#13;"';
    eq(pi.getAttribute('a'), '\t\n\r');
    const observer = new MutationObserver(() => {});
    observer.observe(pi, {characterData:true, characterDataOldValue:true});
    const range = doc.createRange(); range.setStart(pi, 2); range.setEnd(pi, 5);
    pi.setAttribute('a', '\t\n\r &<>"');
    eq(pi.data, spec ? 'a="\t\n\r &amp;&lt;&gt;&quot;"' : isXml ? 'a="&#9;&#10;&#13; &amp;&lt;&gt;&quot;"' : 'a="\t\n\r&nbsp;&amp;&lt;&gt;&quot;"');
    eq(pi.getAttribute('a'), '\t\n\r &<>"');
    const records = observer.takeRecords();
    eq(records.length, 1); eq(records[0].oldValue, 'a="&#9;&#10;&#13;"');
    eq([range.startOffset, range.endOffset], spec ? [0,0] : [2,5]);
    if (spec) {
      eq(pi.cloneNode().getAttribute('a'), '\t\n\r &<>"');
      pi.data = pi.data; eq(pi.getAttribute('a'), '\t\n\r &<>"');
    }
    // Current DOM uses valid attribute local names and does not check XML Char.
    pi.setAttribute('$draft-name', '\0');
    eq(pi.getAttribute('$draft-name'), '\0');
    pi.toggleAttribute('0draft-name', true); eq(pi.hasAttribute('0draft-name'), true);
  }
  const el = document.createElement('div'); el.innerHTML = '<?x a=">"?>';
  eq(el.firstChild.data, 'a="');
  eq(el.firstChild.hasAttributes(), false);
  return checks;
}
