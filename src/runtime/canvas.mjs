// Bounded CPU canvas for the npm runtime. A single backing store survives
// transfer. Reads never count as a paint and video frames are immutable copies.
import { makeCanvasStub } from './stubs.mjs';
import { EventTarget, eventTimestamp as now } from './events.mjs';
import { documentUsesStandard } from './conformance.mjs';

const states = new WeakMap(),
  offscreens = new WeakMap(),
  videos = new WeakMap();
const Bytes = Uint8ClampedArray,
  define = Object.defineProperty;
const error = TypeError;
let domError;
const finite = Number.isFinite,
  trunc = Math.trunc,
  min = Math.min,
  max = Math.max;
const token = {},
  hostClone = globalThis.structuredClone;
const get = Function.call.bind(WeakMap.prototype.get),
  set = Function.call.bind(WeakMap.prototype.set);
const illegal = () => {
  throw new error('Illegal invocation');
};
const invalid = () => {
  throw domError('InvalidStateError', 'Canvas ownership has changed');
};
const unsupported = () => {
  throw domError('NotSupportedError', 'Unsupported canvas operation');
};
const bytes = (w, h) => {
  if (w * h > 1048576) unsupported();
  return new Bytes(w * h * 4);
};
function surface(width, height) {
  return {
    width,
    height,
    context: null,
    placeholder: null,
    pixels: null,
    revision: 0,
  };
}
function resize(bitmap, key, n) {
  bitmap[key] = n;
  bitmap.pixels = null;
  bitmap.revision++;
  bitmap.painted = false;
  if (bitmap.placeholder) bitmap.reflect(key, String(n));
}
const pixels = (b) => (b.pixels ??= bytes(b.width, b.height));
const bitmapOf = (o) => get(offscreens, o) || illegal();
const paints = {
  __proto__: null,
  red: 0xff0000,
  blue: 0x0000ff,
  black: 0,
  white: 0xffffff,
};
const integer = Number.isSafeInteger;
function paint(bitmap, color, x, y, w, h) {
  // Fractional edge coverage needs an antialiasing rasterizer.
  if (!integer(x) || !integer(y) || !integer(w) || !integer(h)) unsupported();
  const dst = pixels(bitmap);
  const x1 = max(0, min(x, x + w)),
    y1 = max(0, min(y, y + h));
  const x2 = min(bitmap.width, max(x, x + w)),
    y2 = min(bitmap.height, max(y, y + h));
  for (let row = y1; row < y2; row++)
    for (let col = x1; col < x2; col++) {
      const i = 4 * (row * bitmap.width + col);
      dst[i] = (color >> 16) & 255;
      dst[i + 1] = (color >> 8) & 255;
      dst[i + 2] = color & 255;
      dst[i + 3] = color === null ? 0 : 255;
    }
  bitmap.revision++;
  bitmap.painted = true;
}
function sourceFrame(source) {
  return videoFrame(source) || get(states, source) || get(offscreens, source);
}
function context(canvas, b, kind) {
  if (kind !== '2d') return null;
  return (b.context ??= {
    canvas,
    fillStyle: '#000000',
    measureText(text) {
      return { width: String(text).length * 6 };
    },
    // Keep the legacy gradient interface. Raster paint supports solid colors only.
    createLinearGradient: makeCanvasStub().createLinearGradient,
    clearRect(x, y, w, h) {
      paint(b, null, x, y, w, h);
    },
    fillRect(x, y, w, h) {
      const color = String(this.fillStyle).toLowerCase();
      const rgb =
        paints[color] ??
        (/^#[0-9a-f]{6}$/.test(color)
          ? parseInt(color.slice(1), 16)
          : unsupported());
      paint(b, rgb, x, y, w, h);
    },
    getImageData(x, y, width, height) {
      x = trunc(x);
      y = trunc(y);
      width = trunc(width);
      height = trunc(height);
      if (!(width > 0) || !(height > 0))
        throw domError('IndexSizeError', 'Empty image');
      const data = bytes(width, height),
        src = pixels(b);
      for (let j = 0; j < height; j++)
        for (let i = 0; i < width; i++) {
          const sx = x + i,
            sy = y + j;
          if (sx < 0 || sy < 0 || sx >= b.width || sy >= b.height) continue;
          const index = 4 * (sy * b.width + sx);
          data.set(src.subarray(index, index + 4), 4 * (j * width + i));
        }
      return { data, width, height };
    },
    drawImage(source, x, y) {
      if (x !== 0 || y !== 0 || arguments.length !== 3) unsupported();
      const frame = sourceFrame(source);
      if (!frame || frame.width !== b.width || frame.height !== b.height)
        unsupported();
      // Supported sources have binary alpha. Source-over leaves transparent
      // pixels alone, including when the source and destination alias.
      const src = pixels(frame),
        dst = pixels(b);
      for (let i = 0; i < src.length; i += 4) {
        if (src[i + 3]) dst.set(src.subarray(i, i + 4), i);
      }
      b.revision++;
      b.painted = true;
    },
  });
}
function dimension(value) {
  const n = trunc(+value);
  if (!finite(n) || n < 0 || n > 2147483647)
    throw new error('Invalid canvas dimension');
  return n;
}
export class OffscreenCanvas extends EventTarget {
  constructor(w, h) {
    super();
    set(offscreens, this, surface(dimension(w), dimension(h)));
  }
  get width() {
    return bitmapOf(this).width;
  }
  get height() {
    return bitmapOf(this).height;
  }
  set width(n) {
    resize(bitmapOf(this), 'width', dimension(n));
  }
  set height(n) {
    resize(bitmapOf(this), 'height', dimension(n));
  }
  getContext(kind) {
    const bitmap = bitmapOf(this);
    if (bitmap.detached) invalid();
    return context(this, bitmap, kind);
  }
}
export function canvasClone(value, options) {
  const bitmap = get(offscreens, value);
  if (!bitmap) return hostClone(value, options);
  const list = options?.transfer;
  if (bitmap.detached || list?.length !== 1 || list[0] !== value)
    throw domError('DataCloneError', 'Invalid transfer');
  if (bitmap.context) invalid();
  const copy = new OffscreenCanvas(0, 0);
  set(offscreens, copy, bitmap);
  set(offscreens, value, { ...surface(0, 0), detached: true });
  return copy;
}

// The frame host owns the lifetime of the creating document, even after
// adoption. Detached canvas elements in a live document keep capturing.
const activity = new WeakMap(),
  versions = new WeakMap();
export function retireCanvasDocument(document) {
  set(versions, document, {});
}
export function setCanvasDocumentActivity(document, isActive) {
  set(activity, document, isActive);
}
const tracks = new WeakMap(),
  streams = new WeakMap();
let nextId = 0;
function trackState(track) {
  const state = get(tracks, track) || illegal();
  const active = get(activity, state.doc);
  if ((active && !active()) || state.version !== get(versions, state.doc))
    state.ended = true;
  return state;
}
export class MediaStreamTrack extends EventTarget {
  constructor(key) {
    super();
    if (key !== token) throw new error('Illegal constructor');
  }
  get kind() {
    trackState(this);
    return 'video';
  }
  get id() {
    return trackState(this).id;
  }
  get enabled() {
    return trackState(this).enabled;
  }
  set enabled(value) {
    trackState(this).enabled = !!value;
  }
  get readyState() {
    return trackState(this).ended ? 'ended' : 'live';
  }
  stop() {
    trackState(this).ended = true;
  }
  getSettings() {
    const t = trackState(this);
    // DOM-DEVIATION:canvas-track-resize: Chrome reports the last delivered size.
    const { width, height } = documentUsesStandard(t.doc, 'canvas-track-resize')
      ? t.bitmap
      : t.size;
    return { width, height, frameRate: t.rate };
  }
}
export class CanvasCaptureMediaStreamTrack extends MediaStreamTrack {
  get canvas() {
    return trackState(this).canvas;
  }
  requestFrame() {
    trackState(this).request = true;
  }
}
export class MediaStream extends EventTarget {
  constructor() {
    super();
    set(streams, this, []);
  }
  getTracks() {
    return get(streams, this).slice();
  }
  getVideoTracks() {
    return get(streams, this).slice();
  }
  getAudioTracks() {
    if (!get(streams, this)) illegal();
    return [];
  }
  get active() {
    return get(streams, this).some((track) => !trackState(track).ended);
  }
}
function frameDue(t, b, time) {
  return (
    b.painted &&
    t.revision !== b.revision &&
    (t.request || (t.rate > 0 && time >= t.next))
  );
}
function deliverFrame(t, b, time) {
  const data = t.enabled ? new Bytes(pixels(b)) : bytes(b.width, b.height);
  if (!t.enabled) for (let i = 3; i < data.length; i += 4) data[i] = 255;
  t.size = { width: b.width, height: b.height, pixels: data };
  t.request = false;
  t.revision = b.revision;
  t.next = time + 1000 / t.rate;
}
function videoFrame(video) {
  const stream = get(videos, video);
  if (!stream) return null;
  const [track] = get(streams, stream);
  if (!track) return null;
  const t = trackState(track),
    b = t.bitmap,
    time = now();
  if (t.ended) return null;
  if (frameDue(t, b, time)) deliverFrame(t, b, time);
  return t.size.pixels ? t.size : null;
}
export function resizeCanvasAttribute(target, key, namespace) {
  if (namespace !== null || (key !== 'width' && key !== 'height')) return;
  const b = get(states, target);
  if (b && !b.placeholder) resize(b, key, b.read(key));
}
export function installCanvas(
  Canvas,
  Video,
  check,
  read,
  write,
  owner,
  exception,
) {
  domError = exception;
  const P = Canvas.prototype;
  const fromAttribute = (c, key) => {
    const text = read(c, key),
      m = /^\s*\+?(\d+)/.exec(text);
    return m && +m[1] <= 2147483647 ? +m[1] : key === 'width' ? 300 : 150;
  };
  function bitmap(c) {
    check(c, '', 'canvas');
    let value = get(states, c);
    if (!value) {
      value = surface(fromAttribute(c, 'width'), fromAttribute(c, 'height'));
      value.read = (key) => fromAttribute(c, key);
      set(states, c, value);
    }
    return value;
  }
  function geometry(c, key) {
    const b = bitmap(c);
    // DOM-DEVIATION:canvas-placeholder-size: Chrome keeps the attribute sizing hints.
    const size = documentUsesStandard(owner(c), 'canvas-placeholder-size')
      ? b
      : {
          width: fromAttribute(c, 'width'),
          height: fromAttribute(c, 'height'),
        };
    const px = /^(\d+)px$/.exec(c.style.width);
    if (!px) return size[key];
    return key === 'width'
      ? +px[1]
      : Math.round((+px[1] * size.height) / size.width);
  }
  for (const name of ['width', 'height']) {
    define(P, name, {
      enumerable: true,
      configurable: true,
      get() {
        check(this, '', 'canvas');
        return fromAttribute(this, name);
      },
      set(value) {
        const b = bitmap(this),
          n = +value >>> 0;
        if (b.placeholder) invalid();
        write(this, name, String(n));
      },
    });
  }
  define(P, 'clientWidth', {
    enumerable: true,
    configurable: true,
    get() {
      return geometry(this, 'width');
    },
  });
  define(P, 'clientHeight', {
    enumerable: true,
    configurable: true,
    get() {
      return geometry(this, 'height');
    },
  });
  const methods = {
    getContext(kind) {
      const b = bitmap(this);
      if (b.placeholder) invalid();
      return context(this, b, kind);
    },
    transferControlToOffscreen() {
      const b = bitmap(this);
      if (b.placeholder || b.context) invalid();
      const off = new OffscreenCanvas(0, 0);
      b.placeholder = this;
      b.reflect = (key, value) => write(this, key, value);
      set(offscreens, off, b);
      return off;
    },
    captureStream() {
      const b = bitmap(this),
        rate = arguments[0] === undefined ? 60 : +arguments[0];
      if (!finite(rate)) throw new error('Invalid frame rate');
      if (rate < 0) unsupported();
      const stream = new MediaStream(),
        track = new CanvasCaptureMediaStreamTrack(token);
      set(tracks, track, {
        id: String(++nextId),
        canvas: this,
        bitmap: b,
        doc: owner(this),
        enabled: true,
        version: get(versions, owner(this)),
        request: true,
        revision: 0,
        rate: min(rate, 1000),
        size: { width: b.width, height: b.height },
      });
      set(streams, stream, [track]);
      return stream;
    },
  };
  for (const name of Object.keys(methods))
    define(P, name, {
      enumerable: true,
      configurable: true,
      writable: true,
      value: methods[name],
    });
  const V = Video.prototype;
  define(V, 'HAVE_NOTHING', { enumerable: true, value: 0 });
  define(V, 'srcObject', {
    enumerable: true,
    configurable: true,
    get() {
      return get(videos, this) ?? null;
    },
    set(value) {
      check(this, '', 'video');
      if (value != null && !get(streams, value))
        throw new error('Invalid stream');
      set(videos, this, value);
    },
  });
  define(V, 'readyState', {
    enumerable: true,
    configurable: true,
    get() {
      return videoFrame(this) ? 2 : 0;
    },
  });
}
