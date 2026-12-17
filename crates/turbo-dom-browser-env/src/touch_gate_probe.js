function observeTouchGate(scenario) {
  const [attr, phase] = scenario.split('-');
  const rows = (window.gate = []);
  const stacked = ['switch', 'remove'].includes(attr);
  function setup() {
    const inner = phase === 'inside' ? '<span id=s>text</span>' : '';
    const markup = stacked
      ? '<div id=f><button type=button id=b style="position:absolute;z-index:1">sibling</button><button type=button id=a style="position:relative;z-index:2">target</button></div>'
      : {
          legend: '<fieldset disabled><legend><button id=a type=button>hello</button></legend></fieldset>',
          second:
            '<fieldset disabled>prefix<legend>x</legend><legend><button id=a type=button>hello</button></legend></fieldset>',
          fieldset: '<fieldset id=a>hello</fieldset>',
          span: '<span id=a>hello</span>',
          foreign: '<svg width=100 height=100><rect id=a width=100 height=100 /></svg>',
          ancestor: '<fieldset id=f><button type=button id=a>hello</button></fieldset>',
        }[phase] || '<div id=f><button type=button id=a>' + inner + '</button></div>';
    document.body.innerHTML = '<main id=m>' + markup + '</main>';
    const a = document.getElementById('a'),
      f = document.getElementById('f'),
      s = document.getElementById('s');
    if (['before', 'inside', 'enable', 'fieldset', 'span', 'foreign'].includes(phase))
      a.setAttribute(attr, '');
    if (phase === 'ancestor') f.setAttribute(attr, '');
    const b = document.getElementById('b');
    return { a, b, s, f };
  }
  const { a, b, s, f } = setup();
  const seen = new WeakSet();
  const update = (target) => {
    if (attr === 'remove') target.remove();
    else target.setAttribute(stacked ? 'inert' : attr, '');
  };
  function installBoundaryMutations() {
    if (phase === 'mouseenter') a.addEventListener('mouseenter', () => update(a));
    if (phase === 'removeup') b.addEventListener('mouseup', () => b.remove());
    if (phase === 'release' || phase === 'common' || phase === 'removeup') {
      a.addEventListener('mousedown', () => a.setAttribute('inert', ''));
      if (phase === 'release') b.addEventListener('mouseover', () => update(b));
      if (phase === 'common')
        f.addEventListener('mouseover', (e) => {
          if (e.target === f) update(f);
        });
    }
  }
  installBoundaryMutations();
  for (const name of 'pointerdown touchstart pointerup touchend mouseover mousemove mousedown focus mouseup click'.split(
    ' ',
  )) {
    document.addEventListener(
      name,
      (e) => {
        seen.add(e);
        rows.push([e.type, e.target.id, e.isTrusted]);
        if (e.type === phase && e.target === a) update(a);
        if (phase === 'enable' && name === 'touchend') a.removeAttribute(attr);
      },
      { capture: true, passive: false },
    );
    if (stacked)
      for (const el of [a, b, f])
        el.addEventListener(name, (e) => {
          if (!seen.has(e) && e.target === el) rows.push([e.type, 'detached:' + el.id, e.isTrusted]);
        });
    if (s)
      s.addEventListener(name, (e) =>
        rows.push([
          e.type,
          e
            .composedPath()
            .map((n) => n.id || n.nodeName || 'window')
            .join('/'),
          e.isTrusted,
        ]),
      );
  }
}
