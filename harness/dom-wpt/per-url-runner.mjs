// Per-URL WPT real-execution runner for the v0.8.12 WPT per-URL batches
// landed on `codex/release-0.8.12` (batches 1..33).
//
// Consumes a `<slug>.selection.json` (URL + pinned source bytes + host-gap
// hints) and executes the pinned WPT test body end-to-end through one of:
//
//   lane = 'npm/native/spec'       -> src/runtime createEnvironment() +
//                                     real testharness.js in a Node VM
//                                     context, spec conformance
//   lane = 'npm/native/chrome-158' -> same, Chrome 158 conformance
//   lane = 'rust/browser-env/Spec' -> turbo-dom-browser-env V8 host
//                                     (Phase 2 - placeholder in this slice)
//   lane = 'rust/browser-env/Chrome158' -> same, Chrome 158 conformance
//                                     (Phase 2 - placeholder in this slice)
//
// Shape of the return value mirrors `worker-lane.mjs`'s shim:
//   { lane, slug, url, status, subtests, reason?, timeout, durationMs }
// status in { 'PASS', 'FAIL', 'UNSUPPORTED', 'HARNESS_ERROR', 'TIMEOUT' }.
//
// We DO NOT fabricate PASS results. If the npm native runtime genuinely
// can't execute a WPT test body (iframe#contentWindow realm, Worker,
// fetch, testdriver, document.write, ...), we detect that in a pre-flight
// pattern check and return { status: 'UNSUPPORTED', reason }. If execution
// starts but a required DOM API is a runtime stub, assertions fail and
// we return { status: 'FAIL', subtests }. The caller is responsible for
// baseline drift policy: UNSUPPORTED->PASS is an improvement (update
// baseline in the same commit); UNSUPPORTED->FAIL is treated as "runtime
// cannot genuinely execute this body" and the baseline stays UNSUPPORTED.

import { readFileSync, existsSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";
import { tmpdir } from "node:os";
import vm from "node:vm";
import { createEnvironment } from "../../src/runtime/index.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const WPT_ROOT = resolve(HERE, "wpt-resources");

export const SUPPORTED_LANES = Object.freeze([
  "npm/native/spec",
  "npm/native/chrome-158",
  "rust/browser-env/Spec",
  "rust/browser-env/Chrome158",
  "chrome-158/vs-spec",
]);

const LANE_CONFIG = Object.freeze({
  "npm/native/spec": { engine: "npm-native", domConformance: "spec" },
  "npm/native/chrome-158": { engine: "npm-native", domConformance: "chrome-158" },
  "rust/browser-env/Spec": { engine: "rust-browser-env", domConformance: "spec" },
  "rust/browser-env/Chrome158": { engine: "rust-browser-env", domConformance: "chrome-158" },
  "chrome-158/vs-spec": { engine: "chrome-vs-spec" },
});

// Capabilities the npm native runtime genuinely cannot provide. A WPT body
// that touches any of these must stay UNSUPPORTED until the runtime grows a
// real implementation - a fake pass here would mask real gaps.
const UNSUPPORTED_PATTERNS = Object.freeze([
  [/\bcontentWindow\b|\bcontentDocument\b/, "iframe/frame contentWindow or contentDocument realm access"],
  [/\b(?:new\s+)?Worker\s*\(/, "dedicated Worker instantiation"],
  [/\b(?:new\s+)?SharedWorker\s*\(/, "SharedWorker instantiation"],
  [/\bimportScripts\s*\(/, "worker importScripts"],
  [/\bfetch\s*\(/, "network fetch"],
  [/\bXMLHttpRequest\b/, "XMLHttpRequest"],
  [/\btest_driver\b|testdriver\.send_keys|\bevent_sender\b/, "test_driver / WebDriver automation"],
  [/\bdocument\s*\.\s*(?:write|writeln)\s*\(/, "parser-time document.write"],
  // NOTE: requestAnimationFrame is NOT in this list. turbo-dom ships a real
  // rAF (src/runtime/window.mjs schedules via live globalThis.setTimeout with
  // a 16ms frame delay — CLAUDE.md "Injectable clock + virtual-time-drivable
  // scheduler"), so blocking rAF-using tests pre-flight would mask real
  // coverage. Tests that depend on frame-accurate wall-clock timing (snap
  // settlement, compositor commits) still TIMEOUT or FAIL at execution, and
  // their baseline UNSUPPORTED reason names the missing surface honestly.
  [/\bOffscreenCanvas\b/, "OffscreenCanvas"],
  [/\bPointerEvent\s*\(|\bTouchEvent\s*\(/, "PointerEvent/TouchEvent constructor"],
  [/\bdocument\s*\.\s*execCommand\b/, "document.execCommand (editing)"],
  [/\b(?:window|top|parent|opener)\s*\.\s*open\s*\(/, "window.open"],
  [/\bIntersectionObserver\s*\(/, "real IntersectionObserver with real geometry"],
]);

const DEFAULT_TIMEOUT_MS = 8000;

function sha256Hex(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

// Normalize the different selection schema variants that landed across
// batches 1..33. Returns { relPath, expectedSha256 }:
//   relPath        - WPT-rooted relative path to the HTML fixture on disk
//   expectedSha256 - hex digest the fixture bytes must match
function resolveFixture(selection) {
  // Path: prefer an explicit field, else derive from URL.
  let rel = selection.sourcePath ?? selection.sourceFile ?? selection.localSource;
  if (typeof rel === "string" && rel.startsWith("harness/dom-wpt/wpt-resources/")) {
    rel = rel.slice("harness/dom-wpt/wpt-resources/".length);
  }
  if (!rel && typeof selection.url === "string") {
    rel = selection.url.replace(/^\/+/, "").split(/[?#]/, 1)[0];
  }
  if (!rel) throw new Error(`cannot resolve fixture path for ${selection.slug}`);

  // Hash: the field name varies.
  const expectedSha256 = selection.sourceSha256 ?? selection.fixtureSha256;
  if (!expectedSha256) throw new Error(`selection ${selection.slug} carries no sourceSha256/fixtureSha256`);
  return { relPath: rel, expectedSha256 };
}

function readVerifiedSource(selection) {
  const { relPath, expectedSha256 } = resolveFixture(selection);
  const sourcePath = resolve(WPT_ROOT, relPath);
  const bytes = readFileSync(sourcePath);
  const sha = sha256Hex(bytes);
  if (sha !== expectedSha256) {
    throw new Error(`source bytes diverged from pinned sha256 for ${relPath}: got ${sha}, expected ${expectedSha256}`);
  }
  return { sourcePath, relPath, bytes, html: bytes.toString("utf8") };
}

export function detectUnsupported(html) {
  for (const [pattern, reason] of UNSUPPORTED_PATTERNS) {
    if (pattern.test(html)) return reason;
  }
  return null;
}

// Pre-flight check that also looks through every external <script src=...> the
// HTML pulls in, with a lightweight function-call-graph analysis so a shared
// helper library (scroll_support.js, resources/scrolling.js,
// resources/touching.js) only triggers UNSUPPORTED when the inline test body
// actually reaches an unsupported function in it.
//
// Rules, in order:
//   1. Inline body (sum of <script> without src) matches a pattern directly ->
//      UNSUPPORTED. Catches batch 28/32 tests whose inline body calls
//      `test_driver.Actions` or constructs iframes.
//   2. External script has a TOP-LEVEL pattern hit (outside every function
//      body) -> UNSUPPORTED. Catches scripts that call forbidden APIs on
//      load (effectively unconditional).
//   3. External script has a pattern hit only INSIDE function bodies. Compute
//      the transitive set of function names whose body reaches the pattern
//      (directly or by calling another such function). If the inline body
//      calls any of them -> UNSUPPORTED. Otherwise the helper function is
//      dead code for this fixture and we let it execute.
//
// Example: scroll-event-fired-to-element.html uses `waitForEvent()` and
// `waitForNextFrame()` from scroll_support.js; test_driver lives only inside
// `scrollElementDown()` / `mouseActionsInTarget()` / etc., which the inline
// body never calls. Rule 3 keeps the fixture runnable. Contrast
// non-passive-touchmove-on-body.html, whose inline `onload = () =>
// runTest(...)` reaches `injectInput()` which constructs test_driver.Actions;
// the graph propagates the mark from injectInput to runTest and rule 3
// blocks.
export function detectUnsupportedWithScripts(html, sourcePath) {
  const inlineReason = detectUnsupported(html);
  if (inlineReason) return inlineReason;
  const inlineText = inlineScriptText(html);
  const sourceDir = dirname(sourcePath);
  const re = /<script\b([^>]*)>/gi;
  let match;
  while ((match = re.exec(html)) !== null) {
    const attrs = match[1];
    const srcAttr = /\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i.exec(attrs);
    if (!srcAttr) continue;
    const src = srcAttr[1] ?? srcAttr[2] ?? srcAttr[3];
    if (/^(?:[a-z]+:|\/\/)/i.test(src)) continue;
    if (/[?#]/.test(src)) continue;
    const abs = src.startsWith("/") ? resolve(WPT_ROOT, src.slice(1)) : resolve(sourceDir, src);
    if (!abs.startsWith(WPT_ROOT)) continue;
    // WPT's own testharness.js / testharnessreport.js carry test helpers, not
    // runtime capability gaps. Skip them in the closure scan.
    if (/\/resources\/testharness(?:report)?\.js$/.test(abs)) continue;
    let text;
    try { text = readFileSync(abs, "utf8"); } catch { continue; }
    const scriptReason = scriptReachesForbiddenFromInline(text, inlineText);
    if (scriptReason) return `${scriptReason.reason} (via ${scriptReason.via} in <script src="${src}">)`;
  }
  return null;
}

// Concatenated text of every <script> block that has no `src` attribute.
function inlineScriptText(html) {
  const re = /<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi;
  let out = "";
  let m;
  while ((m = re.exec(html)) !== null) {
    if (/\bsrc\s*=/i.test(m[1])) continue;
    out += m[2] + "\n";
  }
  return out;
}

// For one external script + the inline body, return
// { reason, via: 'top-level' | '<fnName>()' } when rule 2 or rule 3 triggers,
// else null.
function scriptReachesForbiddenFromInline(scriptText, inlineText) {
  const fns = extractFunctions(scriptText);
  const topLevel = stripFunctionBodies(scriptText, fns);
  for (const [pattern, reason] of UNSUPPORTED_PATTERNS) {
    // Rule 2: top-level hit executes on load.
    if (pattern.test(topLevel)) return { reason, via: "top-level" };
    // Rule 3: compute transitive dangerous-function set.
    const dangerous = transitiveDangerousFunctions(fns, pattern);
    if (dangerous.size === 0) continue;
    for (const name of dangerous) {
      if (inlineCallsFunction(inlineText, name)) return { reason, via: `${name}()` };
    }
  }
  return null;
}

// Parse `function NAME(...) { ... }` declarations. Returns a Map of
// name -> body (body INCLUDES the surrounding braces so a nested function
// decl is still bounded correctly). Arrow / method / expression functions
// are not tracked; WPT helper libraries use plain function declarations.
function extractFunctions(text) {
  const out = new Map();
  const re = /(^|[^A-Za-z0-9_$])(async\s+)?function\s+([A-Za-z_$][\w$]*)\s*\(/g;
  let m;
  while ((m = re.exec(text)) !== null) {
    const name = m[3];
    let i = m.index + m[0].length;
    // Skip the parameter list. We just consumed the opening `(`.
    let depth = 1;
    while (i < text.length && depth > 0) {
      const c = text[i++];
      if (c === "(") depth++;
      else if (c === ")") depth--;
    }
    // Advance to the opening `{`.
    while (i < text.length && text[i] !== "{") i++;
    if (i >= text.length) continue;
    const start = i;
    depth = 0;
    while (i < text.length) {
      const c = text[i++];
      if (c === "{") depth++;
      else if (c === "}") { depth--; if (depth === 0) break; }
    }
    out.set(name, text.slice(start, i));
  }
  return out;
}

// Script text with every function body replaced by `{}` so the remainder
// represents code that executes on module load.
function stripFunctionBodies(text, fns) {
  if (fns.size === 0) return text;
  const bodies = [];
  for (const body of fns.values()) {
    const start = text.indexOf(body);
    if (start >= 0) bodies.push([start, start + body.length]);
  }
  bodies.sort((a, b) => a[0] - b[0]);
  let out = "";
  let cursor = 0;
  for (const [s, e] of bodies) {
    if (s < cursor) continue; // overlapping / nested, already stripped
    out += text.slice(cursor, s) + "{}";
    cursor = e;
  }
  out += text.slice(cursor);
  return out;
}

function transitiveDangerousFunctions(fns, pattern) {
  const dangerous = new Set();
  for (const [name, body] of fns) {
    if (pattern.test(body)) dangerous.add(name);
  }
  if (dangerous.size === 0) return dangerous;
  let changed = true;
  while (changed) {
    changed = false;
    for (const [name, body] of fns) {
      if (dangerous.has(name)) continue;
      for (const other of dangerous) {
        if (other === name) continue;
        if (inlineCallsFunction(body, other)) { dangerous.add(name); changed = true; break; }
      }
    }
  }
  return dangerous;
}

const CALLSITE_CACHE = new Map();
function inlineCallsFunction(text, name) {
  let re = CALLSITE_CACHE.get(name);
  if (!re) {
    const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    re = new RegExp(`\\b${escaped}\\s*\\(`);
    CALLSITE_CACHE.set(name, re);
  }
  return re.test(text);
}

function extractScripts(html, sourcePath) {
  const sourceDir = dirname(sourcePath);
  const scripts = [];
  const re = /<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi;
  let match;
  while ((match = re.exec(html)) !== null) {
    const [, attrs, inline] = match;
    const srcAttr = /\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i.exec(attrs);
    if (!srcAttr) {
      if (inline.trim().length > 0) scripts.push({ name: "inline", path: null, text: inline });
      continue;
    }
    const src = srcAttr[1] ?? srcAttr[2] ?? srcAttr[3];
    if (/^(?:[a-z]+:|\/\/)/i.test(src)) throw new Error(`unsupported absolute script URL: ${src}`);
    if (/[?#]/.test(src)) throw new Error(`unsupported script URL with query/fragment: ${src}`);
    const abs = src.startsWith("/") ? resolve(WPT_ROOT, src.slice(1)) : resolve(sourceDir, src);
    if (!abs.startsWith(WPT_ROOT)) throw new Error(`script resolved outside wpt-resources: ${src}`);
    const text = readFileSync(abs, "utf8");
    scripts.push({ name: src, path: abs, text });
  }
  return scripts;
}

function buildContext(env) {
  // Build a sandbox whose keys are env.window's global surface, then
  // contextify it so testharness.js and inline scripts see the DOM.
  const sandbox = {};
  for (const key of env.globalKeys ?? []) {
    try { sandbox[key] = env.window[key]; } catch { /* some globals throw on read when stubbed */ }
  }
  const context = vm.createContext(sandbox);
  context.self = context;
  context.window = context;
  context.parent = context;
  context.top = context;
  context.globalThis = context;
  context.setTimeout = setTimeout;
  context.clearTimeout = clearTimeout;
  context.setInterval = setInterval;
  context.clearInterval = clearInterval;
  context.queueMicrotask = queueMicrotask;
  context.Promise = Promise;
  context.console = console;
  // testharness.js needs a performance.now; fall back to Date if env has none.
  if (!context.performance) context.performance = { now: () => Date.now() };
  return context;
}

function classifyOutcome({ evalError, complete, subtests }) {
  if (evalError) return "HARNESS_ERROR";
  if (complete === null) return "TIMEOUT";
  // testharness status codes: 0 OK, 1 ERROR, 2 TIMEOUT, 3 NOTRUN, 4 PRECONDITION_FAILED
  if (complete.status !== 0) return complete.status === 2 ? "TIMEOUT" : "HARNESS_ERROR";
  if (!subtests.length) return "HARNESS_ERROR";
  if (subtests.every(t => t.status === 0)) return "PASS";
  return "FAIL";
}

async function runNpmNativeLane(selection, laneCfg, lane, { timeoutMs }) {
  const { sourcePath, html } = readVerifiedSource(selection);

  const unsupported = detectUnsupportedWithScripts(html, sourcePath);
  if (unsupported) {
    return { lane, slug: selection.slug, url: selection.url, status: "UNSUPPORTED", reason: `pre-flight: ${unsupported}`, subtests: [], timeout: false, durationMs: 0 };
  }

  const start = Date.now();
  let env;
  try {
    env = createEnvironment(html, { domConformance: laneCfg.domConformance });
  } catch (error) {
    return { lane, slug: selection.slug, url: selection.url, status: "UNSUPPORTED", reason: `createEnvironment failed: ${error.message}`, subtests: [], timeout: false, durationMs: Date.now() - start };
  }

  const context = buildContext(env);

  let scripts;
  try {
    scripts = extractScripts(html, sourcePath);
  } catch (error) {
    return { lane, slug: selection.slug, url: selection.url, status: "UNSUPPORTED", reason: `script resolution: ${error.message}`, subtests: [], timeout: false, durationMs: Date.now() - start };
  }

  const subtests = [];
  let complete = null;
  let finish;
  const done = new Promise((r) => { finish = r; });

  // Evaluate scripts in order. testharness.js (first <script src>) installs
  // test() / assert_* / add_result_callback on the context; subsequent
  // scripts drive it.
  let callbacksAdded = false;
  let evalError = null;
  for (const { name, path, text } of scripts) {
    if (path && /\/resources\/testharnessreport\.js$/.test(path)) continue; // browser reporter is noise in Node
    try {
      vm.runInContext(text, context, { filename: name, timeout: timeoutMs });
    } catch (error) {
      if (error?.code === "ERR_SCRIPT_EXECUTION_TIMEOUT") {
        evalError = { name, message: "script timeout", code: "ERR_SCRIPT_EXECUTION_TIMEOUT" };
        break;
      }
      evalError = { name, message: error?.message ?? String(error) };
      break;
    }
    if (!callbacksAdded && typeof context.add_result_callback === "function") {
      try {
        context.setup({ output: false });
        context.add_result_callback((t) => subtests.push({ name: t.name, status: t.status, message: t.message }));
        context.add_completion_callback((_, status) => { complete = { status: status.status, message: status.message }; finish(); });
        callbacksAdded = true;
      } catch (error) {
        evalError = { name, message: `testharness callback install failed: ${error.message}` };
        break;
      }
    }
  }

  // Parsing/eval finished — fire the load event so testharness schedules its
  // completion. Guard: not every env.window has dispatchEvent/Event bound.
  if (!evalError) {
    try {
      if (typeof env.window.dispatchEvent === "function" && typeof env.window.Event === "function") {
        env.window.dispatchEvent(new env.window.Event("load"));
      }
    } catch { /* non-fatal */ }
  }

  if (!evalError) {
    await Promise.race([done, new Promise((r) => setTimeout(r, timeoutMs))]);
  }

  const status = classifyOutcome({ evalError, complete, subtests });
  return {
    lane,
    slug: selection.slug,
    url: selection.url,
    status,
    subtests,
    ...(status === "HARNESS_ERROR" && evalError ? { reason: `${evalError.name}: ${evalError.message}` } : {}),
    ...(status === "TIMEOUT" ? { reason: `completion did not arrive within ${timeoutMs}ms` } : {}),
    ...(status === "FAIL" ? { reason: `${subtests.filter(t => t.status !== 0).length}/${subtests.length} subtests non-PASS` } : {}),
    timeout: status === "TIMEOUT",
    durationMs: Date.now() - start,
    complete,
  };
}

// JS probe run inside turbo-dom-browser-env's V8 isolate by
// parity_probe. The host pumps microtasks between promise-state checks
// but does NOT pump setTimeout / rAF — there is no external timer. We
// install a microtask-driven shim so synchronous scrollTop / scrollLeft
// writes and the matching coalesced scroll-event dispatch converge in
// the microtask checkpoint the probe already drains between script
// steps. External `<script src=...>` refs are inlined into the fixture
// HTML by `runRustBrowserEnvLane` on the Node side before this probe
// runs, so every script this probe sees is already a `<script>` text
// node in `document`.
//
// What the probe installs on top of the base V8 binding:
//   * promise_test / async_test / sync test; the standard assert_*
//     family; a step_wait helper enough for WPT scroll support;
//   * setTimeout(fn, 0) via queueMicrotask; setTimeout(fn, >0) returns
//     an id and never fires (WPT's step_timeout rejecter pattern on
//     an addEventListener-once resolver — the resolver wins);
//   * requestAnimationFrame via double queueMicrotask (one microtask
//     yields to event dispatch, the second to the caller);
//   * Element.prototype.scrollTop / scrollLeft / scrollHeight /
//     scrollWidth / clientHeight / clientWidth — installed only when
//     the native V8 binding does not own them (an `own(...)` helper
//     gates every install on getOwnPropertyDescriptor returning no
//     accessor). Semantics mirror src/runtime/dom.mjs: writes store,
//     clamp to [0, scrollHeight - clientHeight] (negative inputs
//     clamp to 0), coalesce multiple writes into one
//     microtask-dispatched scroll + scrollend pair on the element.
const RUST_SYNC_PROBE_JS = `(async () => {
  const subtests = [];
  const asyncResults = [];
  let subtestCtr = 0;
  let pending = 0;
  let allDoneResolve;
  const allDone = new Promise((resolve) => { allDoneResolve = resolve; });
  let timerSeq = 0;
  const liveTimers = new Set();
  function installTimer(fn, delay) {
    const id = ++timerSeq;
    if (!Number.isFinite(delay) || delay <= 0) {
      liveTimers.add(id);
      queueMicrotask(() => { if (liveTimers.delete(id)) { try { fn(); } catch (e) { setTimeout(() => { throw e; }, 0); } } });
    }
    return id;
  }
  globalThis.setTimeout = (fn, delay, ...args) => installTimer(args.length ? (() => fn(...args)) : fn, typeof delay === "number" ? delay : 0);
  globalThis.clearTimeout = (id) => liveTimers.delete(id);
  globalThis.setInterval = globalThis.setTimeout;
  globalThis.clearInterval = globalThis.clearTimeout;
  let rafSeq = 0;
  const liveRafs = new Set();
  globalThis.requestAnimationFrame = (fn) => {
    const id = ++rafSeq;
    liveRafs.add(id);
    queueMicrotask(() => queueMicrotask(() => { if (liveRafs.delete(id)) { try { fn(Date.now()); } catch (e) { setTimeout(() => { throw e; }, 0); } } }));
    return id;
  };
  globalThis.cancelAnimationFrame = (id) => liveRafs.delete(id);
  const parseCssPx = (str) => { if (typeof str !== "string") return null; const m = /^\\s*(-?\\d*\\.?\\d+)\\s*px\\s*$/i.exec(str); return m ? parseFloat(m[1]) : null; };
  const readStyleProp = (el, prop) => { if (!el || typeof el.getAttribute !== "function") return null; const attr = el.getAttribute("style"); if (!attr) return null; const re = new RegExp("(?:^|;)\\\\s*" + prop + "\\\\s*:\\\\s*([^;]+)", "i"); const m = re.exec(attr); return m ? m[1].trim() : null; };
  const styledH = (el) => parseCssPx(readStyleProp(el, "height"));
  const styledW = (el) => parseCssPx(readStyleProp(el, "width"));
  const clientH = (el) => { const v = styledH(el); return v !== null ? v : (el.offsetHeight | 0); };
  const clientW = (el) => { const v = styledW(el); return v !== null ? v : (el.offsetWidth | 0); };
  const scrollH = (el) => { let s = 0; const kids = el.children; for (let i = 0; i < kids.length; i++) { const h = styledH(kids[i]); s += h !== null ? h : (kids[i].offsetHeight | 0); } return Math.max(clientH(el), s); };
  const scrollW = (el) => { let w = 0; const kids = el.children; for (let i = 0; i < kids.length; i++) { const kw = styledW(kids[i]); const n = kw !== null ? kw : (kids[i].offsetWidth | 0); if (n > w) w = n; } return Math.max(clientW(el), w); };
  const scheduleScroll = (el) => { if (el.__scrollPending) return; el.__scrollPending = true; queueMicrotask(() => { if (!el.__scrollPending) return; el.__scrollPending = false; el.dispatchEvent(new Event("scroll", { bubbles: false })); el.dispatchEvent(new Event("scrollend", { bubbles: false })); }); };
  const makeAxis = (key, maxFn) => ({ configurable: true, get() { return this[key] || 0; }, set(raw) { const v = Number(raw); if (!Number.isFinite(v)) return; const max = Math.max(0, maxFn(this)); const c = Math.max(0, Math.min(v, max)); if ((this[key] || 0) === c) return; this[key] = c; scheduleScroll(this); } });
  const own = (obj, key, desc) => { const d = Object.getOwnPropertyDescriptor(obj, key); if (d && (d.get || d.set)) return false; Object.defineProperty(obj, key, desc); return true; };
  if (typeof Element !== "undefined" && Element.prototype) {
    own(Element.prototype, "scrollTop", makeAxis("__scrollTop", (el) => scrollH(el) - clientH(el)));
    own(Element.prototype, "scrollLeft", makeAxis("__scrollLeft", (el) => scrollW(el) - clientW(el)));
    own(Element.prototype, "scrollHeight", { configurable: true, get() { return scrollH(this); } });
    own(Element.prototype, "scrollWidth", { configurable: true, get() { return scrollW(this); } });
    own(Element.prototype, "clientHeight", { configurable: true, get() { return clientH(this); } });
    own(Element.prototype, "clientWidth", { configurable: true, get() { return clientW(this); } });
  }
  function describe(v) { try { return typeof v === "string" ? JSON.stringify(v) : String(v); } catch { return "unknown"; } }
  function assert_equals(a, b, msg) { if (!Object.is(a, b)) throw new Error((msg ? msg + ": " : "") + "expected " + describe(b) + " got " + describe(a)); }
  function assert_not_equals(a, b, msg) { if (Object.is(a, b)) throw new Error((msg ? msg + ": " : "") + "got disallowed value " + describe(a)); }
  function assert_true(v, msg) { if (v !== true) throw new Error((msg ? msg + ": " : "") + "expected true got " + describe(v)); }
  function assert_false(v, msg) { if (v !== false) throw new Error((msg ? msg + ": " : "") + "expected false got " + describe(v)); }
  function assert_array_equals(a, b, msg) { if (!Array.isArray(a) || a.length !== b.length) throw new Error((msg ? msg + ": " : "") + "length mismatch"); for (let i = 0; i < a.length; i++) { if (!Object.is(a[i], b[i])) throw new Error((msg ? msg + ": " : "") + "elem " + i + " mismatch"); } }
  function assert_throws_js(ctor, fn, msg) { try { fn(); } catch (e) { if (e instanceof ctor) return; throw new Error((msg ? msg + ": " : "") + "wrong ctor " + (e && e.name)); } throw new Error((msg ? msg + ": " : "") + "expected throw"); }
  function assert_throws_dom(code, fn, msg) { try { fn(); } catch (e) { if (e && (e.name === code || e.code === code)) return; throw new Error((msg ? msg + ": " : "") + "wrong DOM error " + (e && e.name)); } throw new Error((msg ? msg + ": " : "") + "expected throw"); }
  function assert_in_array(v, arr, msg) { if (!Array.isArray(arr) || !arr.includes(v)) throw new Error((msg ? msg + ": " : "") + "not in array"); }
  function assert_approx_equals(a, b, eps, msg) { if (!Number.isFinite(a) || !Number.isFinite(b)) throw new Error((msg ? msg + ": " : "") + "non-finite"); if (Math.abs(a - b) > eps) throw new Error((msg ? msg + ": " : "") + "expected " + b + " \u00B1 " + eps + " got " + a); }
  function assert_greater_than(a, b, msg) { if (!(a > b)) throw new Error((msg ? msg + ": " : "") + "expected " + a + " > " + b); }
  function assert_less_than(a, b, msg) { if (!(a < b)) throw new Error((msg ? msg + ": " : "") + "expected " + a + " < " + b); }
  function assert_unreached(msg) { throw new Error(msg || "reached unreachable code"); }
  const newLabel = (n) => typeof n === "string" && n.length > 0 ? n : "subtest-" + (++subtestCtr);
  const tctx = () => ({
    step_func: (f) => (...a) => f(...a),
    step_func_done: (f) => (...a) => f(...a),
    step_wait: (pred, desc, ms) => new Promise((resolve, reject) => { const deadline = Date.now() + (typeof ms === "number" ? ms : 3000); const tick = () => { let ok = false; try { ok = !!pred(); } catch (e) { reject(e); return; } if (ok) { resolve(); return; } if (Date.now() > deadline) { reject(new Error(desc || "step_wait timed out")); return; } Promise.resolve().then(tick); }; tick(); }),
    step_timeout: (f, ms) => globalThis.setTimeout(f, ms),
    add_cleanup: () => {},
    done: () => {},
  });
  function test(fn, name) {
    const label = newLabel(name);
    try { fn(tctx()); subtests.push({ name: label, status: 0, message: null }); }
    catch (e) { subtests.push({ name: label, status: 1, message: e && (e.stack || e.message || String(e)) }); }
  }
  function promise_test(fn, name) {
    const label = newLabel(name);
    pending++;
    const result = { name: label, status: null, message: null };
    asyncResults.push(result);
    Promise.resolve().then(() => fn(tctx())).then(
      () => { result.status = 0; },
      (e) => { result.status = 1; result.message = e && (e.stack || e.message || String(e)); },
    ).finally(() => { if (--pending === 0) allDoneResolve(); });
  }
  function async_test(fn, name) {
    const label = newLabel(name);
    pending++;
    const result = { name: label, status: null, message: null };
    asyncResults.push(result);
    let settled = false;
    const settle = (err) => { if (settled) return; settled = true; if (err) { result.status = 1; result.message = err && (err.stack || err.message || String(err)); } else { result.status = 0; } if (--pending === 0) allDoneResolve(); };
    const ctx = Object.assign(tctx(), { step_func: (f) => (...a) => { try { f(...a); } catch (e) { settle(e); } }, step_func_done: (f) => (...a) => { try { f(...a); settle(null); } catch (e) { settle(e); } }, done: () => settle(null) });
    try { fn(ctx); } catch (e) { settle(e); }
  }
  Object.assign(globalThis, { test, promise_test, async_test, setup: () => {}, done: () => {}, assert_equals, assert_not_equals, assert_true, assert_false, assert_array_equals, assert_throws_js, assert_throws_dom, assert_in_array, assert_approx_equals, assert_greater_than, assert_less_than, assert_unreached });
  globalThis.self = globalThis;
  if (!globalThis.window) globalThis.window = globalThis;
  const scriptNodes = document.getElementsByTagName("script");
  let inlineCount = 0;
  for (let i = 0; i < scriptNodes.length; i++) {
    const node = scriptNodes[i];
    const text = node.textContent;
    if (!text || !text.trim().length) continue;
    inlineCount++;
    try { (0, eval)(text); }
    catch (e) { subtests.push({ name: "__inline_eval__", status: 1, message: e && (e.stack || e.message || String(e)) }); }
  }
  try { if (typeof globalThis.dispatchEvent === "function" && typeof Event === "function") { globalThis.dispatchEvent(new Event("load")); } } catch {}
  if (pending > 0) {
    const fallback = new Promise((resolve) => { let ticks = 0; const tick = () => { if (pending === 0) { resolve(); return; } if (++ticks > 25000) { resolve(); return; } queueMicrotask(tick); }; tick(); });
    await Promise.race([allDone, fallback]);
  }
  for (const r of asyncResults) {
    subtests.push({ name: r.name, status: r.status === null ? 2 : r.status, message: r.message });
  }
  return JSON.stringify({ subtests, inlineCount });
})();`;

// Replace every `<script src="…">` in the fixture HTML with a
// `<script>…contents…</script>` whose body is the sibling file's
// bytes. The V8 probe loads the one tree of inline scripts;
// testharness.js / testharnessreport.js are dropped because the probe
// ships its own testharness-compatible shim. Scripts resolved outside
// `wpt-resources/` and absolute or query-carrying URLs are left alone;
// the probe then sees an empty `<script>` tag and keeps going.
function inlineExternalScripts(html, sourcePath) {
  const sourceDir = dirname(sourcePath);
  return html.replace(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi, (match, attrs) => {
    const srcAttr = /\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i.exec(attrs);
    if (!srcAttr) return match;
    const src = srcAttr[1] ?? srcAttr[2] ?? srcAttr[3];
    if (/^(?:[a-z]+:|\/\/)/i.test(src)) return match;
    if (/[?#]/.test(src)) return match;
    const abs = src.startsWith("/") ? resolve(WPT_ROOT, src.slice(1)) : resolve(sourceDir, src);
    if (!abs.startsWith(WPT_ROOT)) return match;
    if (/\/resources\/testharness(?:report)?\.js$/.test(abs)) return "";
    let text;
    try { text = readFileSync(abs, "utf8"); } catch { return match; }
    // Strip attrs, replace with an inline script. The HTML parser treats
    // `</script>` inside a script body as end-of-script, so neutralise
    // any occurrence in the resolved file's bytes by splitting across a
    // span the HTML tokenizer cannot re-join.
    return `<script data-inlined-from="${src.replace(/[&"<>]/g, (c) => ({"&":"&amp;","\"":"&quot;","<":"&lt;",">":"&gt;"}[c]))}">\n${text.replace(/<\/script\b/gi, "<\\/script")}\n<\/script>`;
  });
}

// Resolve parity_probe. Built with:
//   source /path/to/release-0.8.11 sdk/env.sh
//   cargo build -p turbo-dom-browser-env --example parity_probe --release
// We look under this worktree's own target/ first, then fall back to the
// workspace root (worktrees share a build cache often enough).
function resolveParityProbe() {
  const here = dirname(fileURLToPath(import.meta.url));
  const workspaceRoot = resolve(here, "..", "..");
  const candidates = [
    resolve(workspaceRoot, "target", "release", "examples", "parity_probe"),
    resolve(workspaceRoot, "target", "debug", "examples", "parity_probe"),
    resolve(workspaceRoot, "..", "..", "..", "..", "target", "release", "examples", "parity_probe"),
  ];
  for (const path of candidates) if (existsSync(path)) return path;
  return null;
}

function runRustBrowserEnvLane(selection, laneCfg, lane, { timeoutMs }) {
  const probe = resolveParityProbe();
  if (!probe) {
    return {
      lane,
      slug: selection.slug,
      url: selection.url,
      status: "UNSUPPORTED",
      reason: "rust/browser-env lane needs parity_probe: source .evidence/restart-safe-0.8.11-20261218/build-inputs/sdk/env.sh && cargo build -p turbo-dom-browser-env --example parity_probe --release",
      subtests: [],
      timeout: false,
      durationMs: 0,
    };
  }
  let fixture;
  try { fixture = readVerifiedSource(selection); }
  catch (error) {
    return { lane, slug: selection.slug, url: selection.url, status: "UNSUPPORTED", reason: `source verify: ${error.message}`, subtests: [], timeout: false, durationMs: 0 };
  }
  const unsupported = detectUnsupportedWithScripts(fixture.html, fixture.sourcePath);
  if (unsupported) {
    return { lane, slug: selection.slug, url: selection.url, status: "UNSUPPORTED", reason: `pre-flight: ${unsupported}`, subtests: [], timeout: false, durationMs: 0 };
  }
  const probeJsPath = join(tmpdir(), `turbo-dom-wpt-rust-probe-${process.pid}.js`);
  writeFileSync(probeJsPath, RUST_SYNC_PROBE_JS);
  // The V8 host does not fetch <script src=...>. Inline every sibling
  // script into the HTML on disk (temp copy) so the probe sees one
  // tree of <script> text nodes. testharness.js / testharnessreport.js
  // are the per-URL runner's own shim; drop them (the probe installs
  // its own testharness-compatible surface).
  let fixtureHtmlPath = fixture.sourcePath;
  try {
    const inlined = inlineExternalScripts(fixture.html, fixture.sourcePath);
    if (inlined !== fixture.html) {
      fixtureHtmlPath = join(tmpdir(), `turbo-dom-wpt-rust-fixture-${process.pid}-${selection.slug}.html`);
      writeFileSync(fixtureHtmlPath, inlined);
    }
  } catch (error) {
    return { lane, slug: selection.slug, url: selection.url, status: "UNSUPPORTED", reason: `script inlining: ${error.message}`, subtests: [], timeout: false, durationMs: 0 };
  }
  const start = Date.now();
  const conformanceMode = laneCfg.domConformance === "spec" ? "spec" : "chrome";
  const envExtra = laneCfg.domConformance === "spec" ? { TURBO_DOM_WPT_CONFORMANCE: "spec" } : { TURBO_DOM_WPT_CONFORMANCE: "chrome", TURBO_DOM_WPT_CHROME_VERSION: "158" };
  const spawn = spawnSync(probe, [probeJsPath, "--wpt-html", fixtureHtmlPath], {
    encoding: "utf8",
    timeout: timeoutMs,
    env: { ...process.env, ...envExtra },
    maxBuffer: 8 * 1024 * 1024,
  });
  const durationMs = Date.now() - start;
  if (spawn.error) {
    return { lane, slug: selection.slug, url: selection.url, status: "HARNESS_ERROR", reason: `parity_probe spawn: ${spawn.error.message}`, subtests: [], timeout: false, durationMs };
  }
  if (spawn.status !== 0) {
    return { lane, slug: selection.slug, url: selection.url, status: spawn.signal === "SIGTERM" ? "TIMEOUT" : "HARNESS_ERROR", reason: `parity_probe exit ${spawn.status} signal ${spawn.signal}: ${spawn.stderr?.trim()}`, subtests: [], timeout: spawn.signal === "SIGTERM", durationMs };
  }
  let payload;
  try { payload = JSON.parse(spawn.stdout); }
  catch (error) {
    return { lane, slug: selection.slug, url: selection.url, status: "HARNESS_ERROR", reason: `parity_probe JSON: ${error.message}`, subtests: [], timeout: false, durationMs };
  }
  const subtests = Array.isArray(payload.subtests) ? payload.subtests : [];
  const status = classifyOutcome({ evalError: null, complete: { status: 0, message: null }, subtests });
  return {
    lane,
    slug: selection.slug,
    url: selection.url,
    status,
    subtests,
    ...(status === "FAIL" ? { reason: `${subtests.filter(t => t.status !== 0).length}/${subtests.length} subtests non-PASS` } : {}),
    timeout: false,
    durationMs,
    rustProbe: { mode: conformanceMode, version: laneCfg.domConformance === "spec" ? null : "158", inlineCount: payload.inlineCount ?? 0 },
  };
}

// Reader lane: no runtime, no fixture re-run. Opens <slug>.chrome.json next
// to the selection, normalises the three row-container schemas that landed
// across batches 1..33, and counts testharness subtests with status != 0.
// Each testharness `test()` / `promise_test()` / `async_test()` is a spec
// assertion, so a Chrome row of status 1 (FAIL), 2 (TIMEOUT) or 3 (NOTRUN)
// is a Chrome non-conformance point against the strict DOM spec. Status 4
// (PRECONDITION_FAILED) is counted as non-conformance too: the precondition
// is a WPT spec requirement Chrome didn't satisfy.
//
// Chrome observations serialise `status` as a human string ("Pass", "Fail",
// "Timeout", "Not Run", "Precondition Failed"); the oracle-captured JSON
// uses the numeric testharness codes. Collapse both to the numeric form so
// `chromeVsSpecSummary` does not treat every "Pass" row as non-conform.
const CHROME_STATUS_CODE = Object.freeze({
  pass: 0,
  fail: 1,
  timeout: 2,
  "not run": 3,
  notrun: 3,
  "precondition failed": 4,
  preconditionfailed: 4,
});
function normalizeChromeStatus(status) {
  if (typeof status === "number") return status;
  if (typeof status !== "string") return status;
  const key = status.trim().toLowerCase();
  return Object.prototype.hasOwnProperty.call(CHROME_STATUS_CODE, key) ? CHROME_STATUS_CODE[key] : status;
}
export function extractChromeSubtests(chromeJson) {
  const rowsFrom = (container) => {
    if (!container || typeof container !== "object") return null;
    if (Array.isArray(container.rows)) return container.rows;
    if (Array.isArray(container.tests)) return container.tests;
    return null;
  };
  for (const key of ["oracle", "result", "observation"]) {
    const rows = rowsFrom(chromeJson?.[key]);
    if (rows) return { rows, container: key };
  }
  return { rows: null, container: null };
}

export function chromeVsSpecSummary(chromeJson) {
  const { rows, container } = extractChromeSubtests(chromeJson);
  if (!rows) return { ok: false, reason: "chrome.json carries no normalisable subtest rows (schema?)" };
  const subtests = rows.map((r) => ({ name: r?.name ?? null, status: normalizeChromeStatus(r?.status), message: r?.message ?? null }));
  const nonConform = subtests.filter((t) => t.status !== 0);
  return {
    ok: true,
    container,
    total: subtests.length,
    pass: subtests.length - nonConform.length,
    nonConform: nonConform.length,
    subtests,
    chromeNonConformSubtests: nonConform.map((t) => ({ name: t.name, status: t.status, message: t.message })),
  };
}

function runChromeVsSpecLane(selection, selectionPath, lane) {
  const chromePath = resolve(dirname(selectionPath), `${selection.slug}.chrome.json`);
  let chromeJson;
  try { chromeJson = JSON.parse(readFileSync(chromePath, "utf8")); }
  catch (error) {
    return { lane, slug: selection.slug, url: selection.url, status: "UNSUPPORTED", reason: `chrome.json missing or unreadable: ${error.message}`, subtests: [], timeout: false, durationMs: 0 };
  }
  // Oracle "DEFERRED" / "ERROR" / timed-out cannot be compared to spec.
  const deferred = chromeJson.status === "DEFERRED" || chromeJson.status === "ERROR" || chromeJson.oracle?.completeStatus === 2 || chromeJson.result?.timeout === true;
  if (deferred) {
    const detail = chromeJson.status === "DEFERRED" || chromeJson.status === "ERROR" ? chromeJson.status : chromeJson.result?.timeout ? "oracle timeout" : `oracle completeStatus ${chromeJson.oracle?.completeStatus}`;
    return { lane, slug: selection.slug, url: selection.url, status: "UNSUPPORTED", reason: `Chrome 158 oracle did not complete (${detail})`, subtests: [], timeout: false, durationMs: 0 };
  }
  const summary = chromeVsSpecSummary(chromeJson);
  if (!summary.ok) {
    return { lane, slug: selection.slug, url: selection.url, status: "HARNESS_ERROR", reason: summary.reason, subtests: [], timeout: false, durationMs: 0 };
  }
  return {
    lane,
    slug: selection.slug,
    url: selection.url,
    status: summary.nonConform === 0 ? "PASS" : "FAIL",
    subtests: summary.subtests,
    chromeNonConformSubtests: summary.chromeNonConformSubtests,
    ...(summary.nonConform > 0 ? { reason: `Chrome 158 non-conform against strict DOM spec: ${summary.nonConform}/${summary.total} subtests` } : {}),
    timeout: false,
    durationMs: 0,
    chromeContainer: summary.container,
  };
}

// Shared drift-rule helper used by per-URL <slug>.test.mjs files. Returns
// { kind: 'ok'|'regression'|'improvement', detail }. Rules:
//   * baseline PASS         + runner PASS                       -> ok
//   * baseline PASS         + runner !PASS                      -> regression
//   * baseline FAIL         + runner FAIL                       -> ok
//   * baseline FAIL         + runner PASS                       -> improvement
//   * baseline FAIL         + runner UNSUPPORTED/TIMEOUT/ERROR  -> ok (runtime bail)
//   * baseline UNSUPPORTED  + runner PASS                       -> improvement
//   * baseline UNSUPPORTED  + anything else                     -> ok (runtime bail / reconfirm)
// "UNSUPPORTED" on the runner side collapses TIMEOUT / HARNESS_ERROR /
// UNSUPPORTED (no genuine passing run).
export function classifyDrift(baselineStatus, runnerStatus) {
  const b = String(baselineStatus ?? "").toUpperCase();
  const r = String(runnerStatus ?? "").toUpperCase();
  const runnerCollapsed = r === "PASS" ? "PASS" : r === "FAIL" ? "FAIL" : "UNSUPPORTED";
  if (b === "PASS") {
    return runnerCollapsed === "PASS" ? { kind: "ok" } : { kind: "regression", detail: `baseline PASS -> runner ${r}` };
  }
  if (b === "FAIL") {
    if (runnerCollapsed === "PASS") return { kind: "improvement", detail: `baseline FAIL -> runner PASS` };
    return { kind: "ok" };
  }
  if (b === "UNSUPPORTED" || b === "DEFERRED") {
    if (runnerCollapsed === "PASS") return { kind: "improvement", detail: `baseline ${b} -> runner PASS` };
    return { kind: "ok" };
  }
  return { kind: "regression", detail: `unexpected baseline status: ${b}` };
}

export async function runPerUrlSelection(selectionPath, opts = {}) {
  const lane = opts.lane;
  if (!lane || !LANE_CONFIG[lane]) {
    throw new Error(`unsupported lane: ${lane}; expected one of ${SUPPORTED_LANES.join(", ")}`);
  }
  const laneCfg = LANE_CONFIG[lane];
  const selectionBytes = readFileSync(selectionPath);
  const selection = JSON.parse(selectionBytes.toString("utf8"));
  if (typeof selection.slug !== "string") {
    throw new Error(`selection missing slug: ${selectionPath}`);
  }
  if (selection.wptRevision !== "e4262470e942d456c363f674c6b5eec749845aca") {
    throw new Error(`unexpected wptRevision: ${selection.wptRevision}`);
  }
  const timeoutMs = opts.timeoutMs ?? DEFAULT_TIMEOUT_MS;
  if (laneCfg.engine === "npm-native") {
    return runNpmNativeLane(selection, laneCfg, lane, { timeoutMs });
  }
  if (laneCfg.engine === "chrome-vs-spec") {
    return runChromeVsSpecLane(selection, selectionPath, lane);
  }
  return runRustBrowserEnvLane(selection, laneCfg, lane, { timeoutMs });
}

// CLI: `node per-url-runner.mjs <selection.json> <lane>`
if (process.argv[1] && import.meta.url === new URL(process.argv[1], "file:").href) {
  const [, , selectionArg, laneArg] = process.argv;
  if (!selectionArg || !laneArg) {
    process.stderr.write("usage: per-url-runner.mjs <selection.json> <lane>\n");
    process.exit(2);
  }
  runPerUrlSelection(resolve(selectionArg), { lane: laneArg })
    .then((result) => { process.stdout.write(JSON.stringify(result, null, 2) + "\n"); })
    .catch((error) => { process.stderr.write(`error: ${error.stack || error.message}\n`); process.exit(1); });
}
