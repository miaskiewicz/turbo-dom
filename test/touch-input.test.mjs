import test from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';
import { dispatchHostTouches, hasCapture } from '../src/runtime/touch-device.mjs';
import { unregisterWindowEventTarget } from '../src/runtime/events.mjs';

function page(options) {
  const env = createEnvironment('<!doctype html><body><div id=a></div><div id=b></div>', options);
  const { window, document } = env;
  const a = document.getElementById('a'),
    b = document.getElementById('b');
  const send = (phase, ...points) => dispatchHostTouches(window, phase, points);
  const p = { id: 7, hit: a, x: 10, y: 15 },
    q = { id: 8, hit: b, x: 140, y: 16 };
  return { env, window, document, a, b, p, q, send };
}

test('host tap carries genuine snapshots and guest dispatch cannot inherit trust', () => {
  const { window: w, document, a, p, send } = page();
  assert.throws(() => new w.Touch(), TypeError);
  assert.throws(() => new w.Touch({ identifier: 1, target: {} }), TypeError);
  assert.throws(() => new w.Touch({ identifier: 1, target: a, force: NaN }), TypeError);
  assert.throws(() => new w.TouchList(), TypeError);
  assert.equal(w.dispatchHostTouches, undefined);
  const rows = [];
  let start;
  for (const name of [
    'pointerdown',
    'touchstart',
    'gotpointercapture',
    'pointerup',
    'lostpointercapture',
    'touchend',
    'mousemove',
    'mousedown',
    'mouseup',
    'click',
  ]) {
    document.addEventListener(name, (e) => {
      rows.push([name, e.isTrusted]);
      if (name === 'touchstart') start = e;
    });
  }
  a.dispatchEvent(new w.TouchEvent('touchstart', { bubbles: true }));
  assert.deepEqual(rows.pop(), ['touchstart', false]);
  send('pointerDown', p);
  assert.equal(a.hasPointerCapture(2), true);
  assert.ok(start instanceof w.TouchEvent);
  const list = start.touches;
  assert.ok(list instanceof w.TouchList);
  assert.equal(Object.prototype.toString.call(list), '[object TouchList]');
  assert.equal(list.length, 1);
  assert.equal(list.item(0), list[0]);
  assert.throws(() => list.item(), TypeError);
  assert.equal(list.item(1), null);
  const [t] = list;
  assert.equal(Object.prototype.toString.call(t), '[object Touch]');
  assert.ok(t instanceof w.Touch);
  assert.equal(t.identifier, 7);
  assert.equal(t.clientX, 10);
  assert.equal(t.target, a);
  send('pointerUp', p);
  assert.equal(a.hasPointerCapture(2), false);
  assert.deepEqual(
    rows.map(([name]) => name),
    [
      'pointerdown',
      'touchstart',
      'gotpointercapture',
      'pointerup',
      'lostpointercapture',
      'touchend',
      'mousemove',
      'mousedown',
      'mouseup',
      'click',
    ],
  );
  assert.ok(rows.every(([, trusted]) => trusted));
  a.dispatchEvent(start);
  assert.deepEqual(rows.at(-1), ['touchstart', false]);
});

test('touch cancellation suppresses mouse compatibility, canceled pointerdown preserves click', () => {
  for (const type of ['touchstart', 'touchend', 'pointerdown']) {
    const { a, p, send } = page(),
      seen = [];
    a.addEventListener(type, (e) => e.preventDefault());
    for (const name of ['mousedown', 'click']) a.addEventListener(name, () => seen.push(name));
    send('pointerDown', p);
    send('pointerUp', p);
    assert.deepEqual(seen, type === 'pointerdown' ? ['click'] : []);
  }
});

test('host contact changes preserve original targets and batched lists', () => {
  const { document, a, b, p, q, send } = page({ domConformance: 'spec' });
  const events = [];
  for (const name of ['touchstart', 'touchmove', 'touchcancel'])
    document.addEventListener(name, (e) => events.push(e));
  send('pointerDown', p, q);
  assert.equal(events[0].target, a);
  assert.equal(events[1].target, b);
  assert.deepEqual(
    events.map((e) => [e.touches.length, e.targetTouches.length, e.changedTouches.length]),
    [
      [2, 1, 1],
      [2, 1, 1],
    ],
  );
  send('pointerMove', { ...p, hit: b, x: 110 }, q);
  assert.equal(events[2].changedTouches[0].target, a);
  assert.equal(events[2].touches[0].clientX, 110);
  assert.equal(events[0].touches[0].clientX, 10);
  send('pointerCancel', p, q);
  assert.equal(events.at(-1).cancelable, false);
  assert.equal(events.at(-1).touches.length, 0);
  assert.equal(b.hasPointerCapture(3), false);
});

test('pending capture can move, release and retire during delivery', () => {
  for (const when of ['move', 'up', 'release']) {
    const { document, a, b, p, send } = page();
    const seen = [];
    for (const type of ['gotpointercapture', 'lostpointercapture', 'pointermove', 'pointerup'])
      document.addEventListener(type, (e) => seen.push([type, e.target.id || 'doc']));
    send('pointerDown', p);
    assert.throws(() => document.createElement('span').setPointerCapture(2), { name: 'InvalidStateError' });
    b.releasePointerCapture(2);
    b.setPointerCapture(2);
    assert.equal(b.hasPointerCapture(2), true);
    send('pointerMove', p);
    if (when === 'release') b.releasePointerCapture(2);
    if (when === 'move') b.remove();
    if (when === 'up')
      b.addEventListener('pointerup', () => {
        a.setPointerCapture(2);
        b.remove();
      });
    send('pointerUp', p);
    assert.deepEqual(seen.slice(0, 2), [
      ['gotpointercapture', 'b'],
      ['pointermove', 'b'],
    ]);
    assert.deepEqual(
      seen.find((e) => e[0] === 'lostpointercapture'),
      ['lostpointercapture', when === 'release' ? 'b' : 'doc'],
    );
  }
});

test('host validates the entire tick and no page capability survives reset', () => {
  const { env, window: w, document, a, p, send } = page();
  assert.throws(() => dispatchHostTouches({}, 'pointerDown', [p]), TypeError);
  assert.throws(() => w.Element.prototype.hasPointerCapture.call({}, 1), TypeError);
  assert.throws(() => hasCapture({}, 1), TypeError);
  assert.throws(() => a.setPointerCapture(2), { name: 'NotFoundError' });
  assert.throws(() => a.releasePointerCapture(2), { name: 'NotFoundError' });
  assert.equal(a.setPointerCapture(1), undefined);
  assert.throws(() => send('tap', p), TypeError);
  assert.throws(() => send('pointerDown'), RangeError);
  assert.throws(() => send('pointerDown', p, p), TypeError);
  assert.throws(() => send('pointerDown', { ...p, hit: {} }), TypeError);
  assert.throws(() => send('pointerUp', p), TypeError);
  for (const bad of [{ x: NaN }, { y: Infinity }, { id: 1.5 }])
    assert.throws(() => send('pointerDown', { ...p, ...bad }), TypeError);
  let reentrant = false;
  a.addEventListener('pointerdown', () => {
    try {
      send('pointerUp', p);
    } catch {
      reentrant = true;
    }
  });
  send('pointerDown', p);
  assert.ok(reentrant);
  assert.throws(() => send('pointerDown', p), TypeError);
  env.reset();
  assert.equal(a.hasPointerCapture(2), false);
  assert.throws(() => send('pointerUp', { ...p, hit: document.body }), TypeError);
});

test('a retired window, adoption or closed shadow cannot receive a stale touch list', () => {
  for (const action of ['retire', 'adopt', 'shadow', 'reset']) {
    const { env, document, window: w, a, b, p, send } = page();
    send('pointerDown', p);
    if (action === 'retire') a.addEventListener('pointerup', () => unregisterWindowEventTarget(w, document));
    if (action === 'adopt') page().document.body.append(a);
    if (action === 'shadow') b.attachShadow({ mode: 'closed' }).append(a);
    if (action === 'reset') a.addEventListener('pointerup', () => env.reset());
    assert.throws(() => send('pointerUp', { ...p, hit: b }), TypeError);
  }
});

test('same tick down and up split in Chrome mode, move and cancel remain grouped', () => {
  for (const spec of [false, true])
    for (const cancel of [false, true]) {
      const { a, p, send } = page(spec ? { domConformance: 'spec' } : undefined);
      const q = { ...p, id: 8, x: 15 };
      const rows = [];
      for (const type of ['touchstart', 'touchmove', 'touchend', 'touchcancel'])
        a.addEventListener(type, (e) =>
          rows.push([
            type,
            [...e.changedTouches].map((t) => t.identifier),
            [...e.touches].map((t) => t.identifier),
          ]),
        );
      send('pointerDown', p, q);
      p.y = q.y = 90;
      send('pointerMove', p, q);
      send(cancel ? 'pointerCancel' : 'pointerUp', p, q);
      const expected = spec
        ? [['touchstart', [7, 8], [7, 8]]]
        : [
            ['touchstart', [7], [7]],
            ['touchstart', [8], [7, 8]],
          ];
      expected.push(['touchmove', [7, 8], [7, 8]]);
      if (cancel) expected.push(['touchcancel', [7, 8], []]);
      else if (spec) expected.push(['touchend', [7, 8], []]);
      else expected.push(['touchend', [7], [8]], ['touchend', [8], []]);
      assert.deepEqual(rows, expected);
    }
});

test('Chrome pointer and compatibility mouse boundaries carry the opposite target', () => {
  for (const mode of ['release', 'redirect', 'switch', 'detach']) {
    const { document, a, b, p, q, send } = page();
    const seen = [];
    const prefix = mode === 'switch' ? 'mouse' : 'pointer';
    for (const suffix of ['over', 'out', 'enter', 'leave']) {
      document.addEventListener(
        prefix + suffix,
        (e) => {
          if (e.target === a || e.target === b)
            seen.push([suffix, e.target.id, e.relatedTarget?.id, e.isTrusted]);
        },
        true,
      );
    }
    send('pointerDown', p);
    if (mode === 'release') a.releasePointerCapture(2);
    if (mode === 'redirect') b.setPointerCapture(2);
    if (mode === 'switch') send('pointerUp', p);
    if (mode === 'detach') a.remove();
    seen.length = 0;
    if (mode === 'switch') {
      send('pointerDown', q);
      send('pointerUp', q);
    } else send('pointerMove', { ...q, id: p.id });
    const expected = [
      ['out', 'a', 'b', true],
      ['leave', 'a', 'b', true],
      ['over', 'b', 'a', true],
      ['enter', 'b', 'a', true],
    ];
    assert.deepEqual(seen, mode === 'detach' ? expected.slice(2) : expected, mode);
  }
});

test('adoption during a boundary or capture event aborts before further dispatch', () => {
  for (const type of ['pointerover', 'pointerenter', 'gotpointercapture', 'lostpointercapture']) {
    const { a, p, send } = page(),
      foreign = page().document;
    const leaked = [];
    for (const name of ['pointerenter', 'pointerdown', 'pointermove', 'pointerout', 'touchstart', 'touchend'])
      foreign.addEventListener(name, () => leaked.push(name), true);
    a.addEventListener(type, () => foreign.body.append(a));
    assert.throws(() => {
      send('pointerDown', p);
      send('pointerUp', p);
    }, /changed trees/);
    assert.equal(a.ownerDocument, foreign);
    assert.deepEqual(leaked, []);
  }
});

test('guest collection hooks cannot read or alter host device or contact records', () => {
  const { window: w, a, p, send } = page();
  const original = [],
    hooks = [];
  const apply = Reflect.apply,
    own = Object.hasOwn;
  const patch = (object, name, callback) => {
    const method = object[name];
    original.push(() => {
      object[name] = method;
    });
    object[name] = function (...args) {
      const result = apply(method, this, args);
      callback(this, args, result);
      return result;
    };
  };
  const contact = (o) => o && own(o, 'target') && own(o, 'pending') && own(o, 'pointer');
  const device = (o) => o && own(o, 'last') && own(o, 'contacts');
  let sequence = '';
  for (const name of ['pointerdown', 'touchstart', 'pointerup', 'touchend', 'click'])
    a.addEventListener(name, (e) => {
      sequence += e.type + ':' + e.isTrusted + ' ';
    });
  try {
    for (const name of ['get', 'set', 'delete', 'has'])
      patch(WeakMap.prototype, name, (_, args, result) => {
        if (device(result) || device(args[1])) hooks[hooks.length] = name;
      });
    for (const name of ['push', 'find', 'map', 'filter', Symbol.iterator])
      patch(Array.prototype, name, (receiver, args) => {
        if (contact(receiver[0]) || contact(args[0])) hooks[hooks.length] = name;
      });
    patch(Object, 'assign', (_, args) => {
      if (contact(args[0])) hooks[hooks.length] = 'assign';
    });
    for (const name of ['Touch', 'TouchEvent', 'MouseEvent', 'PointerEvent'])
      w[name] = () => {
        throw Error('guest constructor');
      };
    send('pointerDown', p);
    send('pointerUp', p);
  } finally {
    for (let i = original.length - 1; i >= 0; i--) original[i]();
  }
  assert.deepEqual(hooks, []);
  assert.equal(sequence, 'pointerdown:true touchstart:true pointerup:true touchend:true click:true ');
  assert.equal(a.hasPointerCapture(2), false);
});

test('capture methods check brand, required arguments and coercion in Chrome order', () => {
  const { a } = page();
  for (const name of ['setPointerCapture', 'releasePointerCapture', 'hasPointerCapture']) {
    let reads = 0;
    const bad = {
      valueOf() {
        reads++;
        throw 42;
      },
    };
    assert.throws(() => a[name].call({}, bad), TypeError);
    assert.throws(() => a[name](), TypeError);
    assert.equal(reads, 0);
    assert.throws(
      () => a[name](bad),
      (error) => error === 42,
    );
    assert.equal(reads, 1);
  }
});
test('light DOM touch keeps original target when a shadow descendant captures', () => {
  for (const mode of ['open', 'closed']) {
    const { document, a, b, p, q, send } = page();
    const capture = b.attachShadow({ mode }).appendChild(document.createElement('span'));
    const seen = [];
    a.addEventListener('pointerdown', (e) => capture.setPointerCapture(e.pointerId));
    document.addEventListener('pointerout', (e) => {
      if (e.target === a) seen.push(e.relatedTarget?.id);
    });
    document.addEventListener('pointermove', (e) => seen.push(e.target.id), true);
    capture.addEventListener('pointermove', (e) => seen.push(e.target === capture));
    a.addEventListener('touchmove', (e) => seen.push(e.changedTouches[0].target.id));
    send('pointerDown', p);
    assert.ok(capture.hasPointerCapture(2));
    send('pointerMove', { ...q, id: p.id });
    send('pointerUp', { ...q, id: p.id });
    assert.deepEqual(seen, ['b', 'b', true, 'a']);
    assert.equal(capture.hasPointerCapture(2), false);
  }
});
test('focus host step follows accepted mousedown and precedes mouseup', () => {
  for (const cancel of [true, false]) {
    const { window: w, a, p, send } = page(),
      events = [];
    for (const type of ['mousedown', 'mouseup'])
      a.addEventListener(type, (e) => {
        events.push(type);
        if (cancel) e.preventDefault();
      });
    send('pointerDown', p);
    dispatchHostTouches(w, 'pointerUp', [p], (target) => events.push(target.id));
    assert.deepEqual(events, cancel ? ['mousedown', 'mouseup'] : ['mousedown', 'a', 'mouseup']);
  }
});
test('host-reported internal editor capture is distinct from explicit element capture', () => {
  const { document, p, send } = page();
  const hit = document.body.appendChild(document.createElement('input'));
  const point = { ...p, hit, internalHit: true };
  send('pointerDown', point);
  assert.equal(hit.hasPointerCapture(2), false);
  hit.releasePointerCapture(2);
  hit.setPointerCapture(2);
  assert.equal(hit.hasPointerCapture(2), true);
  send('pointerCancel', point);
});

test('trusted text input focus matches the Chrome tap control and canceled mousedown', () => {
  for (const canceled of [false, true]) {
    const { window, document } = createEnvironment('<body><input id=a><input id=b>');
    const a = document.getElementById('a'),
      b = document.getElementById('b');
    b.focus();
    a.focus =
      a.dispatchEvent =
      b.dispatchEvent =
        () => {
          throw Error('guest override');
        };
    const rows = [];
    for (const name of ['mousedown', 'blur', 'focusout', 'focus', 'focusin', 'mouseup', 'click'])
      document.addEventListener(
        name,
        (e) => {
          rows.push([
            e.type,
            e.target.id,
            e.relatedTarget?.id,
            e.isTrusted,
            e.sourceCapabilities?.firesTouchEvents,
          ]);
          if (canceled && name === 'mousedown') e.preventDefault();
        },
        true,
      );
    for (const phase of ['pointerDown', 'pointerUp'])
      dispatchHostTouches(
        window,
        phase,
        [{ hit: a, id: 7, x: 20, y: 20, internalHit: true }],
        (hit) => hit === a,
      );
    assert.equal(document.activeElement, canceled ? b : a);
    const expected = [
      ['mousedown', 'a', undefined, true, true],
      ['mouseup', 'a', undefined, true, true],
      ['click', 'a', undefined, true, true],
    ];
    if (!canceled)
      expected.splice(
        1,
        0,
        ['blur', 'b', 'a', true, true],
        ['focusout', 'b', 'a', true, true],
        ['focus', 'a', 'b', true, true],
        ['focusin', 'a', 'b', true, true],
      );
    assert.deepEqual(rows, expected);
  }
});
test('trusted focus respects existing focus, reentry, detach and invalidated slots', () => {
  for (const mode of ['empty', 'same', 'blur', 'focus', 'detach', 'invalid']) {
    const { a, b, p, window: w, document, send } = page();
    if (mode === 'same') a.focus();
    if (mode === 'blur' || mode === 'detach') b.focus();
    if (mode === 'blur') b.addEventListener('blur', () => b.focus());
    if (mode === 'focus') a.addEventListener('focus', () => b.focus());
    if (mode === 'detach') b.addEventListener('blur', () => a.remove());
    if (mode === 'invalid')
      Object.defineProperty(document, '__active', {
        get() {
          throw Error('getter');
        },
      });
    send('pointerDown', p);
    const up = () => dispatchHostTouches(w, 'pointerUp', [p], () => true);
    if (mode === 'invalid') {
      assert.throws(up, { name: 'InvalidStateError' });
      continue;
    }
    up();
    assert.equal(
      document.activeElement,
      mode === 'blur' || mode === 'focus' ? b : mode === 'detach' ? document.body : a,
      mode,
    );
  }
});
test('inert document capture ignores a forged defaultView after argument conversion', () => {
  const { window, document } = page();
  const inert = document.implementation.createHTMLDocument();
  Object.defineProperty(inert, 'defaultView', { value: window });
  const el = inert.body;
  for (const name of ['setPointerCapture', 'releasePointerCapture', 'hasPointerCapture']) {
    let reads = 0;
    assert.equal(el[name](7), name === 'hasPointerCapture' ? false : undefined);
    assert.throws(() => el[name](), TypeError);
    assert.throws(
      () =>
        el[name]({
          valueOf() {
            reads++;
            throw 42;
          },
        }),
      (e) => e === 42,
    );
    assert.equal(reads, 1);
  }
});
test('the idle mouse remains active for connectedness checks', () => {
  const { document } = page();
  const element = document.createElement('span');
  assert.throws(() => element.setPointerCapture(1), { name: 'InvalidStateError' });
  assert.equal(element.releasePointerCapture(1), undefined);
  assert.equal(element.hasPointerCapture(1), false);
});

test('Chrome tap focusout follows whether blur listeners left another control focused', () => {
  for (const clear of [false, true]) {
    const { window, document } = createEnvironment('<body><input id=a><input id=b><input id=c>');
    const a = document.getElementById('a'),
      b = document.getElementById('b'),
      c = document.getElementById('c');
    b.focus();
    const rows = [],
      tapTrust = [];
    for (const type of ['blur', 'focus', 'focusin', 'focusout'])
      document.addEventListener(
        type,
        (e) => {
          rows.push([type, e.target.id, e.relatedTarget?.id ?? null]);
          if (e.target !== c) tapTrust.push(e.isTrusted);
        },
        true,
      );
    b.addEventListener(
      'blur',
      () => {
        c.focus();
        if (clear) c.blur();
      },
      { once: true },
    );
    const point = { hit: a, id: 7, x: 20, y: 20, internalHit: true };
    for (const phase of ['pointerDown', 'pointerUp'])
      dispatchHostTouches(window, phase, [point], (hit) => hit === a);
    assert.equal(document.activeElement, clear ? a : c);
    const expected = [
      ['blur', 'b', 'a'],
      ['focus', 'c', null],
      ['focusin', 'c', null],
    ];
    if (clear) expected.push(['blur', 'c', null], ['focusout', 'c', null]);
    expected.push(['focusout', 'b', clear ? 'a' : null]);
    if (clear) expected.push(['focus', 'a', 'b'], ['focusin', 'a', 'b']);
    assert.deepEqual(rows, expected);
    assert.deepEqual(tapTrust, clear ? [true, true, true, true] : [true, true]);
  }
});

test('cancel keeps contact geometry through capture loss and boundary events', () => {
  for (const cancel of [true, false]) {
    const { a, p, send } = page();
    const seen = [];
    const names = [
      cancel ? 'pointercancel' : 'pointerup',
      'lostpointercapture',
      'pointerout',
      'pointerleave',
    ];
    for (const type of names)
      a.addEventListener(type, (e) => seen.push([type, e.width, e.height, e.pressure, e.buttons]));
    send('pointerDown', p);
    send('pointerMove', { ...p, x: 110 });
    send(cancel ? 'pointerCancel' : 'pointerUp', { ...p, x: 110 });
    const size = cancel ? 2 : 1;
    assert.deepEqual(
      seen,
      names.map((type) => [type, size, size, 0, 0]),
    );
  }
});
