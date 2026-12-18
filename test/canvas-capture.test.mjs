import test from 'node:test';
import { readFileSync } from 'node:fs';
import { readNativeCssOwner } from '../src/runtime/dom.mjs';
import assert from 'node:assert/strict';
import { createEnvironment, setClock } from '../src/runtime/index.mjs';
function setup(domConformance = 'chrome') {
  const { document, window } = createEnvironment('<body>', { domConformance });
  const make = (tag) => document.createElement(tag);
  const c = make('canvas'),
    v = make('video');
  document.body.appendChild(c);
  return { c, v, make, w: window };
}
const throws = (f, name) => assert.throws(f, { name });
const pixel = (ctx) => [...ctx.getImageData(0, 0, 1, 1).data];
const blue = [0, 0, 255, 255],
  red = [255, 0, 0, 255],
  blank = [0, 0, 0, 0];
test('DOM and stream brands, detached clones and invalid calls', () => {
  const { c, v, w } = setup();
  assert.equal(c.constructor, w.HTMLCanvasElement);
  assert.equal(readNativeCssOwner(c), w.document);
  assert.equal(readNativeCssOwner(v), w.document);
  assert.equal(v.constructor, w.HTMLVideoElement);
  for (const name of ['captureStream', 'transferControlToOffscreen']) {
    const fn = w.HTMLCanvasElement.prototype[name];
    assert.equal(fn.name, name);
    assert.equal(fn.length, 0);
    assert.throws(() => new fn(), TypeError);
    assert.throws(() => fn.call({}), TypeError);
  }
  for (const make of [
    () => new w.MediaStreamTrack(),
    () => new w.CanvasCaptureMediaStreamTrack(),
    () => new w.HTMLCanvasElement(),
    () => w.MediaStreamTrack.prototype.stop.call({}),
    () => w.MediaStream.prototype.getAudioTracks.call({}),
    () => w.OffscreenCanvas.prototype.getContext.call({}),
    () => c.captureStream(NaN),
    () => new w.OffscreenCanvas(-1, 1),
    () => new w.OffscreenCanvas(2 ** 31, 1),
    () => new w.OffscreenCanvas(1),
    () => {
      v.srcObject = {};
    },
  ])
    assert.throws(make, TypeError);
  throws(() => c.captureStream(-1), 'NotSupportedError');
  assert.equal(c.width, 300);
  assert.equal(c.height, 150);
  assert.equal(c.getContext('other'), null);
  const off = c.transferControlToOffscreen();
  assert.ok(off instanceof w.OffscreenCanvas);
  for (const f of [
    () => c.transferControlToOffscreen(),
    () => c.getContext('2d'),
    () => {
      c.width = 1;
    },
    () => {
      c.height = 1;
    },
  ])
    throws(f, 'InvalidStateError');
  for (const transfer of [undefined, [], [off, off], [c]])
    throws(() => w.structuredClone(off, { transfer }), 'DataCloneError');
  const clone = w.structuredClone(off, { transfer: [off] });
  assert.equal(off.width, 0);
  assert.equal(off.height, 0);
  assert.equal(clone.width, 300);
  throws(() => w.structuredClone(off, { transfer: [off] }), 'DataCloneError');
  throws(() => off.getContext('2d'), 'InvalidStateError');
  clone.getContext('2d');
  throws(
    () => w.structuredClone(clone, { transfer: [clone] }),
    'InvalidStateError',
  );
  assert.deepEqual(w.structuredClone({ a: 2 }), { a: 2 });
});
test('offscreen paints update real placeholder and manual stream pixels independently', () => {
  const { c, v, w, make } = setup();
  c.width = 2;
  c.height = 2;
  const stream = c.captureStream(0),
    [t] = stream.getVideoTracks();
  assert.ok(stream instanceof w.MediaStream);
  assert.ok(t instanceof w.CanvasCaptureMediaStreamTrack);
  assert.ok(t instanceof w.MediaStreamTrack);
  assert.equal(t.canvas, c);
  assert.equal(t.kind, 'video');
  assert.ok(t.id);
  assert.deepEqual(stream.getTracks(), [t]);
  assert.deepEqual(stream.getAudioTracks(), []);
  assert.equal(t.readyState, 'live');
  assert.equal(stream.active, true);
  const off = c.transferControlToOffscreen(),
    copy = w.structuredClone(off, { transfer: [off] });
  const ctx = copy.getContext('2d'),
    target = make('canvas');
  target.width = target.height = 2;
  const read = target.getContext('2d');
  assert.equal(v.srcObject, null);
  v.srcObject = stream;
  assert.equal(v.srcObject, stream);
  assert.deepEqual(pixel(ctx), blank);
  assert.equal(v.readyState, v.HAVE_NOTHING);
  const draw = (source) => {
    read.drawImage(source, 0, 0);
    return pixel(read);
  };
  ctx.fillStyle = 'red';
  ctx.fillRect(0, 0, 2, 2);
  assert.equal(v.readyState, 2);
  assert.deepEqual(draw(v), red);
  assert.deepEqual(draw(c), red);
  assert.deepEqual(draw(copy), red);
  ctx.fillStyle = 'blue';
  ctx.fillRect(0, 0, 2, 2);
  assert.deepEqual(draw(v), red);
  assert.deepEqual(draw(c), blue);
  t.requestFrame();
  assert.deepEqual(draw(v), blue);
  c.remove();
  assert.equal(t.readyState, 'live');
  copy.width = 3;
  copy.height = 4;
  assert.equal(c.width, 3);
  assert.equal(c.height, 4);
  assert.deepEqual(t.getSettings(), { width: 2, height: 2, frameRate: 0 });
  assert.deepEqual(pixel(ctx), blank);
  t.stop();
  t.stop();
  t.requestFrame();
  assert.equal(t.readyState, 'ended');
  assert.equal(stream.active, false);
  assert.equal(v.readyState, 0);
  v.srcObject = null;
  assert.equal(v.readyState, 0);
  v.srcObject = new w.MediaStream();
  assert.equal(v.readyState, 0);
});
test('clock rate limits, prepaint and direct attribute resize', (t) => {
  let tick = 0;
  setClock(() => tick);
  t.after(() => setClock(null));
  const { c, v, make } = setup();
  c.width = c.height = 1;
  const ctx = c.getContext('2d');
  assert.equal(c.getContext('2d'), ctx);
  assert.equal(ctx.canvas, c);
  assert.equal(ctx.measureText('abc').width, 18);
  ctx.createLinearGradient(0, 0, 1, 1).addColorStop(0, 'red');
  throws(() => c.transferControlToOffscreen(), 'InvalidStateError');
  const out = make('canvas');
  out.width = out.height = 1;
  const read = out.getContext('2d');
  ctx.fillStyle = '#ff0000';
  ctx.fillRect(0, 0, 1, 1);
  v.srcObject = c.captureStream(10);
  read.drawImage(v, 0, 0);
  assert.deepEqual(pixel(read), red);
  ctx.clearRect(0, 0, 1, 1);
  read.drawImage(v, 0, 0);
  assert.deepEqual(pixel(read), red);
  tick = 100;
  read.clearRect(0, 0, 1, 1);
  read.drawImage(v, 0, 0);
  assert.deepEqual(pixel(read), blank);
  ctx.fillStyle = 'blue';
  ctx.fillRect(0, 0, 1, 1);
  c.setAttributeNS('urn:test', 'width', '44');
  assert.deepEqual(pixel(ctx), blue);
  c.setAttribute('width', '2');
  assert.deepEqual(pixel(ctx), blank);
  assert.equal(c.width, 2);
  c.removeAttribute('height');
  assert.equal(c.height, 150);
  c.setAttribute('width', '4294967296');
  assert.equal(c.width, 300);
  assert.equal(c.captureStream().getTracks()[0].getSettings().frameRate, 60);
});
test('out-of-range reads and unsupported operations fail closed', () => {
  const { c, make } = setup();
  c.width = c.height = 1;
  const ctx = c.getContext('2d');
  ctx.fillStyle = 'red';
  ctx.fillRect(0, 0, 1, 1);
  assert.deepEqual(
    [...ctx.getImageData(-1, -1, 3, 3).data],
    [...Array(16).fill(0), ...red, ...Array(16).fill(0)],
  );
  for (const args of [
    [0, 1],
    [1, 0],
  ])
    throws(() => ctx.getImageData(0, 0, ...args), 'IndexSizeError');
  ctx.fillStyle = 'unsupported';
  const big = make('canvas');
  big.width = big.height = 2048;
  const tall = make('canvas');
  tall.width = 1;
  tall.height = 2;
  for (const f of [
    () => ctx.fillRect(0, 0, 1, 1),
    () => ctx.getImageData(0, 0, 2 ** 30, 2),
    () => ctx.drawImage(c, 1, 0),
    () => ctx.drawImage(c, 0, 1),
    () => ctx.drawImage(c, 0, 0, 1, 1),
    () => ctx.drawImage({}, 0, 0),
    () => ctx.drawImage(big, 0, 0),
    () => ctx.drawImage(tall, 0, 0),
  ])
    throws(f, 'NotSupportedError');
});
test('strict geometry tracks the backing and Chrome keeps attribute hints', () => {
  for (const mode of ['chrome', 'spec']) {
    const { c } = setup(mode);
    c.width = 64;
    c.height = 32;
    const track = c.captureStream().getTracks()[0],
      off = c.transferControlToOffscreen();
    c.setAttribute('width', '200');
    c.setAttribute('height', '100');
    assert.equal(c.clientWidth, mode === 'spec' ? 64 : 200);
    assert.equal(c.clientHeight, mode === 'spec' ? 32 : 100);
    c.style.width = '128px';
    assert.equal(c.clientWidth, 128);
    assert.equal(c.clientHeight, 64);
    off.width = 20;
    assert.equal(track.getSettings().width, mode === 'spec' ? 20 : 64);
  }
});
test('source-over keeps destination behind transparent pixels', () => {
  const { c, make } = setup();
  const oracle = JSON.parse(
    readFileSync(
      new URL(
        '../crates/turbo-dom-browser-env/src/canvas_capture_chrome158.json',
        import.meta.url,
      ),
    ),
  ).facts;
  const src = make('canvas');
  c.width = c.height = src.width = src.height = 1;
  const ctx = c.getContext('2d');
  ctx.fillStyle = 'red';
  ctx.fillRect(0, 0, 1, 1);
  ctx.drawImage(src, 0, 0);
  assert.deepEqual(pixel(ctx), oracle.transparentOverRed);
});
test('negative rectangles draw in reverse and unsupported coverage fails closed', () => {
  const { c } = setup();
  c.width = c.height = 1;
  const oracle = JSON.parse(
    readFileSync(
      new URL(
        '../crates/turbo-dom-browser-env/src/canvas_capture_chrome158.json',
        import.meta.url,
      ),
    ),
  ).facts;
  const ctx = c.getContext('2d');
  ctx.fillStyle = 'blue';
  ctx.fillRect(1, 1, -1, -1);
  assert.deepEqual(pixel(ctx), oracle.negativeExtent);
  assert.ok(oracle.fractional[3] > 0 && oracle.fractional[3] < 255);
  for (const args of [
    [0, 0, 0.5, 1],
    [0.2, 0, 1, 1],
    [0, 0.5, 1, 1],
    [0, 0, 1, 0.5],
  ])
    throws(() => ctx.fillRect(...args), 'NotSupportedError');
  assert.deepEqual(pixel(ctx), blue);
});

test('borrowed calls preserve the child document lifetime after adoption', async () => {
  const { installBlankFrameHost } =
    await import('../harness/dom-wpt/npm-blank-frame-host.mjs');
  const env = createEnvironment('<body>'),
    { document, window } = env;
  const host = installBlankFrameHost(env, window, { observable: false });
  try {
    const f = document.createElement('iframe');
    document.body.appendChild(f);
    const child = f.contentDocument;
    const c = child.createElement('canvas'),
      source = child.createElement('canvas');
    const capture = window.HTMLCanvasElement.prototype.captureStream;
    const stream = capture.call(c),
      [t] = stream.getTracks(),
      [adopted] = source.captureStream().getTracks();
    const sink = document.createElement('video');
    sink.srcObject = stream;
    c.getContext('2d').fillRect(0, 0, 1, 1);
    assert.equal(sink.readyState, 2);
    assert.equal(t.readyState, 'live');
    document.adoptNode(source);
    f.remove();
    const oracle = JSON.parse(
      readFileSync(
        new URL(
          '../crates/turbo-dom-browser-env/src/canvas_capture_chrome158.json',
          import.meta.url,
        ),
      ),
    );
    assert.deepEqual(
      [t.readyState, t.canvas === c],
      oracle.result.removed.slice(0, 2),
    );
    assert.deepEqual(
      [adopted.readyState, adopted.canvas === source],
      oracle.facts.adopted,
    );
    assert.equal(stream.active, false);
    assert.equal(sink.readyState, 0);
    document.body.appendChild(f);
    assert.equal(t.readyState, 'ended');
  } finally {
    host.dispose();
  }
});
test('reset retires existing captures without poisoning a new canvas', () => {
  const env = createEnvironment('<body>');
  const capture = () =>
    env.document.createElement('canvas').captureStream().getTracks()[0];
  const track = capture();
  assert.equal(track.readyState, 'live');
  env.reset();
  assert.equal(track.readyState, 'ended');
  assert.equal(capture().readyState, 'live');
});
test('a disabled track emits opaque black without mutating its source', () => {
  const { c, v, make } = setup(),
    target = make('canvas');
  c.width = c.height = target.width = target.height = 1;
  const stream = c.captureStream(0),
    [track] = stream.getTracks();
  assert.equal(track.enabled, true);
  track.enabled = false;
  v.srcObject = stream;
  const ctx = c.getContext('2d'),
    read = target.getContext('2d');
  ctx.fillStyle = 'red';
  ctx.fillRect(0, 0, 1, 1);
  read.drawImage(v, 0, 0);
  const oracle = JSON.parse(
    readFileSync(
      new URL(
        '../crates/turbo-dom-browser-env/src/canvas_capture_chrome158.json',
        import.meta.url,
      ),
    ),
  );
  assert.deepEqual([pixel(ctx), pixel(read)], oracle.facts.disabled);
  track.enabled = true;
  track.requestFrame();
  ctx.fillRect(0, 0, 1, 1);
  read.drawImage(v, 0, 0);
  assert.deepEqual(pixel(read), red);
});
