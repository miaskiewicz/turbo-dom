(async () => {
  const types = { Screen: typeof Screen, ScreenOrientation: typeof ScreenOrientation, screen: typeof screen };
  if (types.Screen !== 'function' || types.ScreenOrientation !== 'function' || types.screen !== 'object') return JSON.stringify({ types });
  const names = value => Reflect.ownKeys(value).map(key => typeof key === 'symbol' ? String(key) : key);
  const descriptor = (object, key) => { const d = Object.getOwnPropertyDescriptor(object, key); return d ? { get: typeof d.get === 'function', set: typeof d.set === 'function', writable: d.writable === undefined ? null : d.writable, enumerable: d.enumerable, configurable: d.configurable } : null; };
  const error = fn => { try { fn(); return null; } catch (e) { return e.name; } };
  const settle = async fn => { try { const value = fn(); if (value && typeof value.then === 'function') { try { await value; return ['fulfilled']; } catch (e) { return ['rejected', e.name]; } } return ['returned', typeof value]; } catch (e) { return ['thrown', e.name]; } };
  const s = screen, o = s.orientation, width = Object.getOwnPropertyDescriptor(Screen.prototype, 'width').get;
  const angle = Object.getOwnPropertyDescriptor(ScreenOrientation.prototype, 'angle').get;
  const out = {
    types,
    shape: {
      screenKeys: names(s), orientationKeys: names(o), screenPrototype: names(Screen.prototype), orientationPrototype: names(ScreenOrientation.prototype),
      screenTag: Object.prototype.toString.call(s), orientationTag: Object.prototype.toString.call(o),
      screenEventTarget: s instanceof EventTarget, orientationEventTarget: o instanceof EventTarget,
      screenParent: Object.getPrototypeOf(Screen.prototype) === EventTarget.prototype, orientationParent: Object.getPrototypeOf(ScreenOrientation.prototype) === EventTarget.prototype,
      sameScreen: screen === s, sameOrientation: s.orientation === o,
      windowDescriptor: descriptor(window, 'screen'), screenGetter: descriptor(Screen.prototype, 'orientation'),
      width: descriptor(Screen.prototype, 'width'), angle: descriptor(ScreenOrientation.prototype, 'angle'), handler: descriptor(ScreenOrientation.prototype, 'onchange'),
      constructors: [Screen, ScreenOrientation].map(C => [C.name, C.length, descriptor(C, 'prototype'), error(() => new C()), Function.prototype.toString.call(C).includes('[native code]')]),
      methods: ['lock','unlock'].map(name => [name, ScreenOrientation.prototype[name].length, descriptor(ScreenOrientation.prototype,name), Function.prototype.toString.call(ScreenOrientation.prototype[name]).includes('[native code]')]),
    },
    metrics: { finiteNonnegative: ['width','height','availWidth','availHeight','colorDepth','pixelDepth'].every(key => typeof s[key] === 'number' && Number.isFinite(s[key]) && s[key] >= 0), availableWithin: s.availWidth <= s.width && s.availHeight <= s.height, depth: [s.colorDepth,s.pixelDepth] },
    orientation: [o.type,o.angle],
    brands: [error(() => width.call({})),error(() => width.call(Object.create(Screen.prototype))),error(() => angle.call({})),error(() => angle.call(Object.create(ScreenOrientation.prototype)))],
  };
  const events = [];
  o.addEventListener('change', function(event) { events.push(['listener',this===o,event.target===o,event.isTrusted]); });
  o.onchange = function(event) { events.push(['handler',this===o,event.target===o,event.isTrusted]); };
  out.eventResult = o.dispatchEvent(new Event('change'));
  o.onchange = 1;
  out.handlerCleared = o.onchange === null;
  o.dispatchEvent(new Event('change'));
  out.events = events;
  const screenSlot = Object.getOwnPropertyDescriptor(window, 'screen');
  out.windowBrands = [error(() => screenSlot.get.call({})),error(() => screenSlot.set.call({}, 1))];
  out.lock = [];
  for (const value of ['portrait','landscape','any','natural','bad',Symbol('x')]) out.lock.push(await settle(() => o.lock(value)));
  out.lockMissing = await settle(() => o.lock());
  out.lockForged = await settle(() => ScreenOrientation.prototype.lock.call(Object.create(ScreenOrientation.prototype),'any'));
  out.unlock = await settle(() => o.unlock());
  out.unlockForged = await settle(() => ScreenOrientation.prototype.unlock.call({},'any'));
  window.screen = { host: true };
  out.replaceable = [window.screen.host, descriptor(window,'screen')];
  Object.defineProperty(window, 'screen', screenSlot);
  return JSON.stringify(out);
})()
