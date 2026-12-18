function observeTouch(scenario) {
  const a = document.getElementById('a'),
    b = document.getElementById('b');
  if (scenario === 'poison')
    Object.getPrototypeOf(Object.getPrototypeOf((function* () {})())).next = () => {
      throw Error('guest iterator');
    };
  if (scenario.startsWith('shadow-')) {
    const shadow = b.attachShadow({ mode: scenario.slice(7) });
    const capture = shadow.appendChild(document.createElement('span'));
    a.addEventListener('pointerdown', (e) => {
      capture.setPointerCapture(e.pointerId);
      if (!capture.hasPointerCapture(e.pointerId)) throw Error('capture failed');
    });
    capture.addEventListener('pointermove', (e) =>
      window.touchLog.push({ inner: e.target === capture, trusted: e.isTrusted }),
    );
  }
  const log = (window.touchLog = []);
  const touch = (t) => [
    t.identifier,
    t.target.id,
    t.clientX,
    t.clientY,
    t.pageX,
    t.pageY,
    t.radiusX,
    t.radiusY,
    t.force,
  ];
  const row = (e) => ({
    type: e.type,
    target: e.target.id || '#document',
    kind: e.constructor.name,
    related: e.relatedTarget?.id,
    trusted: e.isTrusted,
    flags: [e.bubbles, e.cancelable, e.composed],
    point: e.clientX === undefined ? undefined : [e.clientX, e.clientY, e.button, e.buttons, e.detail],
    pointer:
      e.pointerId === undefined
        ? undefined
        : [
            e.pointerId,
            e.pointerType,
            e.isPrimary,
            e.pressure,
            e.width,
            e.height,
            a.hasPointerCapture(e.pointerId),
            b.hasPointerCapture(e.pointerId),
          ],
    lists: e.touches
      ? [e.touches, e.targetTouches, e.changedTouches].map((list) => Array.from(list, touch))
      : undefined,
    active: navigator.userActivation.isActive,
    source: e.sourceCapabilities?.firesTouchEvents,
  });
  const included = (target) => target === a || target === b || target === document;
  const observe = (e) => {
    if (!included(e.target)) return;
    if (e.type === scenario) e.preventDefault();
    log.push(row(e));
    if (e.type === 'pointerdown') {
      if (scenario === 'release') a.releasePointerCapture(e.pointerId);
      if (scenario === 'redirect') b.setPointerCapture(e.pointerId);
    }
    if (scenario === 'detach' && e.type === 'touchstart') a.remove();
  };
  for (const kind of 'pointerover pointerenter pointerdown gotpointercapture pointermove pointerup pointercancel lostpointercapture pointerout pointerleave touchstart touchmove touchend touchcancel mouseout mouseleave mouseover mouseenter mousemove mousedown mouseup click blur focus focusin focusout'.split(
    ' ',
  )) {
    document.addEventListener(kind, observe, { capture: true, passive: false });
    a.addEventListener(kind, (e) => {
      if (!a.isConnected) observe(e);
    });
  }
}
