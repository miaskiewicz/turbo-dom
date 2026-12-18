(() => {
  const canvas = (doc = document) => doc.createElement('canvas');
  const C = HTMLCanvasElement.prototype;
  const error = fn => {
    try { fn(); return null; }
    catch (e) { return [e.name, e.message]; }
  };
  const out = {};
  for (const key of ['captureStream', 'transferControlToOffscreen']) {
    const {value: fn, writable, enumerable, configurable} = Object.getOwnPropertyDescriptor(C, key);
    out[key] = [writable, enumerable, configurable, fn.name, fn.length, Reflect.ownKeys(fn),
      Object.getPrototypeOf(fn) === Function.prototype, Function.prototype.toString.call(fn),
      error(() => new fn())?.[0], error(() => fn.call({})), error(() => fn.call(Object.create(C))),
      error(() => fn.call(new Proxy(canvas(), {})))];
  }
  const c = canvas(); c.width = 16; c.height = 8;
  const stream = c.captureStream(0), [track] = stream.getTracks();
  const clone = track.clone();
  out.track = [stream instanceof MediaStream, stream.active, stream.getAudioTracks().length,
    stream.getVideoTracks()[0] === track, stream.getTrackById(track.id) === track,
    track instanceof CanvasCaptureMediaStreamTrack, track instanceof MediaStreamTrack,
    track instanceof EventTarget, track.kind, track.muted, track.enabled, track.readyState,
    track.canvas === c, track.requestFrame(), track.getSettings().width, track.getSettings().height,
    clone.canvas === c, clone.id !== track.id, clone.readyState, Object.prototype.toString.call(track),
    Reflect.ownKeys(CanvasCaptureMediaStreamTrack.prototype).map(String),
    error(() => CanvasCaptureMediaStreamTrack.prototype.requestFrame.call({})),
    error(() => Object.getOwnPropertyDescriptor(CanvasCaptureMediaStreamTrack.prototype,'canvas').get.call({})),
    error(() => new CanvasCaptureMediaStreamTrack())];
  out.args = [undefined, -1, NaN, Infinity, -Infinity, 1n, Symbol(), {valueOf(){ throw Error('coercion'); }}].map(x => error(() => c.captureStream(x)));
  out.rates = [0, null, 0.5, '20', 10000].map(x => {
    const t = c.captureStream(x, 1).getTracks()[0];
    const value = t.getSettings().frameRate; t.stop(); return value;
  });
  const zero = canvas(); zero.width = 0;
  out.zero = error(() => zero.captureStream());
  let ended = 0;
  track.onended = () => ++ended;
  track.stop(); track.stop();
  out.stop = [track.readyState, stream.active, track.canvas === c, track.requestFrame(), clone.readyState, ended, stream.getTracks()[0] === track];
  clone.stop();
  const p = canvas(); p.width = 2; p.height = 3;
  const off = p.transferControlToOffscreen({valueOf(){ throw Error('extra'); }});
  out.transfer = [off instanceof OffscreenCanvas,off.width,off.height,
    error(() => p.getContext('2d')), error(() => p.getContext('invalid')),
    error(() => p.transferControlToOffscreen()), error(() => {p.width = 2;}), error(() => {p.height = 3;})];
  p.setAttribute('width','6');
  out.attr = [off.width,p.width,p.getAttribute('width')];
  c.getContext('2d');
  out.context = error(() => c.transferControlToOffscreen());
  const frame = document.createElement('iframe'); document.body.append(frame);
  const win = frame.contentWindow;
  const child = canvas(win.document);
  const s = C.captureStream.call(child), t = s.getTracks()[0], o = C.transferControlToOffscreen.call(child);
  out.foreign = [s instanceof win.MediaStream, t instanceof win.CanvasCaptureMediaStreamTrack,
    t.canvas === child, o instanceof win.OffscreenCanvas, t instanceof CanvasCaptureMediaStreamTrack,
    error(() => CanvasCaptureMediaStreamTrack.prototype.requestFrame.call(t)),
    error(() => win.HTMLCanvasElement.prototype.transferControlToOffscreen.call(p))?.[0]];
  frame.remove();
  out.removed = [t.readyState, t.canvas === child, error(() => t.requestFrame()),error(() => o.getContext('2d'))?.[0]];
  t.stop();
  return out;
})()
