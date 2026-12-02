(() => {
  const root = document.createElement('main');
  root.id = 'selector-clone-root';
  const target = document.createElement('div');
  target.id = 'selector-clone-target';
  const input = document.createElement('input');
  input.id = 'selector-clone-input';
  input.type = 'checkbox';
  root.append(target, input);
  document.body.append(root);

  const ready = '.selector-clone-ready';
  const methods = [
    ['matches', (selector) => target.matches(selector)],
    ['closest', (selector) => target.closest(selector) === target],
    ['element.querySelector', (selector) => root.querySelector(selector) === target],
    ['element.querySelectorAll', (selector) => root.querySelectorAll(selector).length === 1],
    ['document.querySelector', (selector) => document.querySelector(selector) === target],
    ['document.querySelectorAll', (selector) => document.querySelectorAll(selector).length === 1],
  ];
  const dynamicMethods = [
    ['matches', (selector) => input.matches(selector)],
    ['closest', (selector) => input.closest(selector) === input],
    ['element.querySelector', (selector) => root.querySelector(selector) === input],
    ['element.querySelectorAll', (selector) => root.querySelectorAll(selector).length === 1],
    ['document.querySelector', (selector) => document.querySelector(selector) === input],
    ['document.querySelectorAll', (selector) => document.querySelectorAll(selector).length === 1],
  ];
  const capture = (call, selector, marker) => {
    try {
      return { kind: 'return', value: call(selector) };
    } catch (error) {
      return {
        kind: 'throw',
        name: error?.name ?? null,
        messageUtf16: error?.message == null ? null : Array.from(
          { length: String(error.message).length },
          (_, index) => String(error.message).charCodeAt(index),
        ),
        sameMarker: marker ? error === marker : null,
      };
    }
  };
  const rows = {};
  try {
    target.className = 'selector-clone-ready';
    rows.literal = Object.fromEntries(methods.map(([name, call]) => [name, capture(call, ready)]));

    let conversions = 0;
    const reentrant = [];
    const converted = {};
    for (const [name, call] of methods) {
      target.className = '';
      const selector = {
        [Symbol.toPrimitive](hint) {
          conversions++;
          target.className = 'selector-clone-ready';
          reentrant.push({ hint, matched: target.matches(ready) });
          return ready;
        },
      };
      converted[name] = capture(call, selector);
    }
    rows.converted = { results: converted, conversions, reentrant };

    const marker = new Error('selector conversion sentinel');
    const throwing = { [Symbol.toPrimitive]() { throw marker; } };
    rows.throwing = Object.fromEntries(
      methods.map(([name, call]) => [name, capture(call, throwing, marker)]),
    );
    for (const [label, selector] of [
      ['symbol', Symbol('selector')], ['null', null], ['undefined', undefined],
    ]) {
      rows[label] = Object.fromEntries(
        methods.map(([name, call]) => [name, capture(call, selector)]),
      );
    }

    input.required = true;
    rows.requiredOn = Object.fromEntries(
      dynamicMethods.map(([name, call]) => [name, capture(call, 'input:required')]),
    );
    input.required = false;
    rows.requiredOff = Object.fromEntries(
      dynamicMethods.map(([name, call]) => [name, capture(call, 'input:required')]),
    );
    input.checked = true;
    rows.checkedOn = Object.fromEntries(
      dynamicMethods.map(([name, call]) => [name, capture(call, 'input:checked')]),
    );
    input.checked = false;
    rows.checkedOff = Object.fromEntries(
      dynamicMethods.map(([name, call]) => [name, capture(call, 'input:checked')]),
    );

    target.className = 'selector-clone-ready';
    const escaped = String.raw`.\73 elector-clone-ready`;
    rows.escaped = {
      utf16: Array.from(escaped, (char) => char.charCodeAt(0)),
      results: Object.fromEntries(methods.map(([name, call]) => [name, capture(call, escaped)])),
    };
    const lone = String.fromCharCode(0xd800);
    rows.loneSurrogate = {
      utf16: [lone.charCodeAt(0)],
      results: Object.fromEntries(methods.map(([name, call]) => [name, capture(call, lone)])),
    };
    for (const invalid of ['', 'a..b', ':nope']) {
      rows[`invalid:${invalid}`] = Object.fromEntries(
        methods.map(([name, call]) => [name, capture(call, invalid)]),
      );
    }
    return rows;
  } finally {
    root.remove();
  }
})()
