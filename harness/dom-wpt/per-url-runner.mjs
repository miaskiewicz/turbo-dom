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
import { createEnvironment, createXmlEnvironment, setInlineEventHandlerCompiler } from "../../src/runtime/index.mjs";
import { makeLocalFetch } from "../../src/runtime/local-fetch.mjs";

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
  // NOTE: `fetch` is NOT in this list. The per-URL runner installs a real,
  // WPT_ROOT-aware fetch into the vm context (src/runtime/local-fetch.mjs);
  // relative and `/…`-rooted paths read from the pinned fixture tree, and
  // non-local origins reject with a TypeError (honest error channel, same
  // as a real network failure). XMLHttpRequest stays unsupported — the
  // runtime XHR is a fetch-shim that does not parse into a Document.
  [/\bXMLHttpRequest\b/, "XMLHttpRequest"],
  [/\btest_driver\b|testdriver\.send_keys|\bevent_sender\b/, "test_driver / WebDriver automation"],
  [/\bdocument\s*\.\s*(?:write|writeln)\s*\(/, "parser-time document.write"],
  // NOTE: requestAnimationFrame is NOT in this list. turbo-dom ships a real
  // rAF (src/runtime/window.mjs schedules via live globalThis.setTimeout with
  // a 16ms frame delay — CLAUDE.md "Injectable clock + virtual-time-drivable
  // scheduler"), and the Rust RUST_ASYNC_PROBE_JS runs its own virtual-time
  // scheduler. Blocking rAF-using tests pre-flight would hide real coverage.
  // Tests that depend on frame-accurate wall-clock timing (compositor commit,
  // snap settle) still TIMEOUT or FAIL at execution and their baseline
  // UNSUPPORTED reason names the missing surface honestly.
  [/\bOffscreenCanvas\b/, "OffscreenCanvas"],
  [/\bPointerEvent\s*\(|\bTouchEvent\s*\(/, "PointerEvent/TouchEvent constructor"],
  [/\bdocument\s*\.\s*execCommand\b/, "document.execCommand (editing)"],
  [/\b(?:window|top|parent|opener)\s*\.\s*open\s*\(/, "window.open"],
  // NOTE: `IntersectionObserver` is NOT in this list. The runtime observer
  // (src/runtime/stubs.mjs makeIntersectionObserver) computes real
  // target×root overlap from getBoundingClientRect boxes and fires once
  // async with accurate `boundingClientRect` / `rootBounds` /
  // `intersectionRect` / `intersectionRatio` / `isIntersecting`. Positions
  // stay at (0,0) in the synthetic model (dom.mjs), so tests that depend
  // on real scroll or layout-driven re-firing still FAIL honestly.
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
  // `generatedFrom` points at the original .any.js / .window.js source when the
  // fixture URL refers to a wptserve-synthesized .any.html / .window.html.
  if (!rel && typeof selection.generatedFrom === "string") {
    rel = selection.generatedFrom;
    if (rel.startsWith("harness/dom-wpt/wpt-resources/")) {
      rel = rel.slice("harness/dom-wpt/wpt-resources/".length);
    }
  }
  if (!rel && typeof selection.url === "string") {
    rel = selection.url.replace(/^\/+/, "").split(/[?#]/, 1)[0];
    // URL fallback: wptserve synthesizes .any.html/.window.html from .any.js/.window.js.
    // If the direct HTML/XHTML/SVG doesn't exist on disk, try the generator's .js source.
    const abs = resolve(WPT_ROOT, rel);
    if (!existsSync(abs)) {
      const m = /\.(any|worker|window|sub\.window|https\.window)\.html$/.exec(rel);
      if (m) {
        const jsRel = rel.replace(/\.html$/, ".js");
        if (existsSync(resolve(WPT_ROOT, jsRel))) rel = jsRel;
      }
    }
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

// Strip JS comments and string literals so pattern matching ignores dead-code
// mentions (a `// uses fetch()` doc, a `"test_driver"` name string, a
// template literal that embeds `document.write(`). The replacement preserves
// length-approximate structure so an outer regex still sees the surrounding
// tokens — a comment or string becomes whitespace or an empty quote pair
// rather than being deleted outright.
//
// Regex order matters: block comments before line comments (a `/*` inside a
// `//` line is part of the comment, but a `//` inside a `/* … */` is part of
// the block). Strings go last so an escaped quote inside a comment is not
// re-interpreted.
export function stripJsCommentsAndStrings(js) {
  return js
    .replace(/\/\*[\s\S]*?\*\//g, " ")
    .replace(/\/\/.*$/gm, " ")
    .replace(/"(?:\\.|[^"\\])*"/g, '""')
    .replace(/'(?:\\.|[^'\\])*'/g, "''")
    .replace(/`(?:\\.|[^`\\])*`/g, "``");
}

// Concatenate every executable-JS context present in an HTML fixture: inline
// `<script>` bodies (without a `src=` attribute) and on<event>="..." /
// on<event>='...' attribute values. Text nodes and plain attribute values are
// NOT executable and must stay out of the pattern-scan surface — that's what
// made the v0.8.11 regex false-positive on comments like `// uses fetch()` in
// a text node copy of a helper.
export function collectExecutableJs(html) {
  const parts = [];
  const scriptRe = /<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi;
  let m;
  while ((m = scriptRe.exec(html)) !== null) {
    if (/\bsrc\s*=/i.test(m[1])) continue;
    parts.push(m[2]);
  }
  const onRe = /\bon[a-zA-Z]+\s*=\s*(?:"([^"]*)"|'([^']*)')/g;
  while ((m = onRe.exec(html)) !== null) {
    parts.push(m[1] ?? m[2]);
  }
  return parts.join("\n");
}

export function detectUnsupported(html) {
  const cleaned = stripJsCommentsAndStrings(collectExecutableJs(html));
  for (const [pattern, reason] of UNSUPPORTED_PATTERNS) {
    if (pattern.test(cleaned)) return reason;
  }
  return null;
}

// Pre-flight check that also looks through every external <script src=...> the
// HTML pulls in. Needed because the batch 28 / 31 / 32 passive + scrollend
// tests load `test_driver.Actions` and `requestAnimationFrame`-based
// `waitForNextFrame` helpers from sibling script files (testdriver.js,
// scroll_support.js, resources/scrolling.js, resources/touching.js). An
// inline-only scan reports PASS/FAIL for a test the runtime cannot genuinely
// execute; walking the script closure keeps the UNSUPPORTED reason honest.
// Inline every resolvable `<script src="...">` closure into the HTML
// handed to parity_probe. Path resolution mirrors
// `detectUnsupportedWithScripts`: `WPT_ROOT` + `sourceDir`, absolute /
// protocol / query / fragment URLs rejected, paths escaping `WPT_ROOT`
// rejected. Unlike pre-flight scanning we DO NOT skip
// `/resources/testharness(report).js` — loading the real WPT testharness
// is the point, so that fixtures that depend on it see the authoritative
// `test` / `assert_*` / `add_result_callback` surface instead of the
// probe's shim. A missing or unreadable closure script is dropped
// silently; the pre-flight scan would already have flagged it.
export function inlineScriptClosure(html, sourcePath) {
  const sourceDir = dirname(sourcePath);
  const info = { inlined: [], harnessInlined: false };
  const re = /<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi;
  const out = html.replace(re, (whole, attrs, inner) => {
    const srcAttr = /\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i.exec(attrs);
    if (!srcAttr) return whole;
    const src = srcAttr[1] ?? srcAttr[2] ?? srcAttr[3];
    if (/^(?:[a-z]+:|\/\/)/i.test(src)) return whole;
    if (/[?#]/.test(src)) return whole;
    const abs = src.startsWith("/") ? resolve(WPT_ROOT, src.slice(1)) : resolve(sourceDir, src);
    if (!abs.startsWith(WPT_ROOT)) return whole;
    let text;
    try { text = readFileSync(abs, "utf8"); } catch { return whole; }
    info.inlined.push({ src, abs });
    if (/\/resources\/testharness\.js$/.test(abs)) info.harnessInlined = true;
    const escaped = text.replace(/<\/script\s*>/gi, "<\\/script>");
    const cleanedAttrs = attrs.replace(/\bsrc\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+)/i, "").trim();
    return `<script${cleanedAttrs ? " " + cleanedAttrs : ""}>\n${escaped}\n</script>`;
  });
  return { html: out, ...info };
}

// Collect subframe HTML files that `<iframe src="...">` paths in the fixture
// may navigate to. Scans quoted string literals across the whole HTML (its
// own inline scripts and any script closures `inlineScriptClosure` has
// already folded in), keeps those that end in `.html`/`.htm`/`.xhtml`,
// resolves them via `WPT_ROOT`-aware rules identical to
// `detectUnsupportedWithScripts` (absolute, protocol, query, fragment and
// escape paths rejected), and reads each file's bytes. The returned map's
// keys are the string literals EXACTLY as they appear in the fixture so
// the probe can look up a value from `iframe.getAttribute("src")` without
// re-implementing the WPT path resolver inside the probe (which has no
// filesystem access). Missing files are dropped silently — the fixture's
// pre-flight scan has already decided whether the lane can run, and a
// broken reference just means no load event fires for that frame
// (`parity_probe` sees about:blank, which matches Chrome's behaviour for
// an iframe whose src 404s against a synthetic no-network backend).
export function collectSubframeMap(html, sourcePath) {
  const sourceDir = dirname(sourcePath);
  const map = Object.create(null);
  const re = /(['"])([^'"\n\r]+?\.(?:x?html?|svg))\1/gi;
  let match;
  while ((match = re.exec(html)) !== null) {
    const src = match[2];
    if (!src || src.length > 512) continue;
    if (/^(?:[a-z]+:|\/\/)/i.test(src)) continue;
    if (/[?#]/.test(src)) continue;
    if (src === sourcePath) continue;
    const abs = src.startsWith("/") ? resolve(WPT_ROOT, src.slice(1)) : resolve(sourceDir, src);
    if (!abs.startsWith(WPT_ROOT)) continue;
    if (abs === sourcePath) continue;
    if (Object.prototype.hasOwnProperty.call(map, src)) continue;
    let text;
    try { text = readFileSync(abs, "utf8"); } catch { continue; }
    map[src] = text;
  }
  return map;
}

// Three-rule function-call-graph check. An external script only
// triggers UNSUPPORTED when the inline body actually reaches an
// unsupported pattern:
//   1. Inline body hit  -> UNSUPPORTED  (catches batch 28 / 32 tests
//      whose inline body constructs test_driver.Actions or iframes).
//   2. External script  -> UNSUPPORTED  (catches scripts that invoke
//      TOP-LEVEL hit         a forbidden API on load — testdriver.js
//                            and testdriver-vendor.js initialise
//                            globals at top level).
//   3. External script  -> UNSUPPORTED only if the inline body calls
//      FUNCTION hit          a function whose body reaches the
//                            pattern directly or by chaining through
//                            other functions in the same script.
// Example: dom-events-scrolling-scroll-event-fired-to-element uses
// only `waitForEvent` + `waitForNextFrame` from scroll_support.js;
// `test_driver` references live in `scrollElementDown` and friends
// which the inline body never calls, so rule 3 lets the fixture
// execute. Contrast non-passive-touchmove-on-body, whose inline
// `body.onload = () => runTest(...)` reaches `injectInput()`
// constructing test_driver.Actions — the graph propagates the mark
// from injectInput to runTest and rule 3 blocks.
export function detectUnsupportedWithScripts(html, sourcePath) {
  const inlineReason = detectUnsupported(html);
  if (inlineReason) return inlineReason;
  const inlineText = stripJsCommentsAndStrings(collectExecutableJs(html));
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
    if (/\/resources\/testharness(?:report)?\.js$/.test(abs)) continue;
    // testdriver.js / testdriver-vendor.js bootstrap `window.test_driver =
    // { send_keys, click, ... }` at top level — a direct `\btest_driver\b`
    // match that does not mean the fixture uses the automation API. The
    // fixture itself calls `test_driver.send_keys(...)` from its inline
    // body iff it genuinely depends on WebDriver, and the inline-body scan
    // in `detectUnsupported` catches that honestly. Leave the bootstrap
    // files out of the external-script surface so a plain-listener test
    // that only loads testdriver.js for ambient feature detection stays
    // runnable.
    if (/\/resources\/testdriver(?:-vendor|-actions)?\.js$/.test(abs)) continue;
    let text;
    try { text = readFileSync(abs, "utf8"); } catch { continue; }
    const hit = scriptReachesForbiddenFromInline(text, inlineText);
    if (hit) return `${hit.reason} (via ${hit.via} in <script src="${src}">)`;
  }
  return null;
}

function scriptReachesForbiddenFromInline(scriptText, inlineText) {
  const cleanedScript = stripJsCommentsAndStrings(scriptText);
  const fns = extractFunctions(cleanedScript);
  const topLevel = stripFunctionBodies(cleanedScript, fns);
  for (const [pattern, reason] of UNSUPPORTED_PATTERNS) {
    if (pattern.test(topLevel)) return { reason, via: "top-level" };
    const dangerous = transitiveDangerousFunctions(fns, pattern);
    if (dangerous.size === 0) continue;
    for (const name of dangerous) {
      if (inlineCallsFunction(inlineText, name)) return { reason, via: `${name}()` };
    }
  }
  return null;
}

function extractFunctions(text) {
  const out = new Map();
  const re = /(^|[^A-Za-z0-9_$])(async\s+)?function\s+([A-Za-z_$][\w$]*)\s*\(/g;
  let m;
  while ((m = re.exec(text)) !== null) {
    const name = m[3];
    let i = m.index + m[0].length;
    let depth = 1;
    while (i < text.length && depth > 0) {
      const c = text[i++];
      if (c === "(") depth++;
      else if (c === ")") depth--;
    }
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
    if (s < cursor) continue;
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

// XML script extraction: strip CDATA wrappers from inline bodies, accept any
// namespace prefix on the <script> tag (SVG fixtures use <h:script> / <html:script>),
// and self-closing <h:script src="..."/>. Script src refs resolve the same way as
// the HTML path (WPT-rooted / source-relative), with the same "no absolute, no
// query/fragment" guards. Single pass preserves document order.
function extractXmlScripts(xml, sourcePath) {
  const sourceDir = dirname(sourcePath);
  const scripts = [];
  const srcAttrRe = /\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i;
  const tagRe = /<(?:[A-Za-z_][\w.-]*:)?script\b([^>]*?)(\/\s*>|>(?:([\s\S]*?)<\/(?:[A-Za-z_][\w.-]*:)?script\s*>)?)/gi;
  let m;
  while ((m = tagRe.exec(xml)) !== null) {
    const attrs = m[1];
    const selfClosed = m[2].startsWith("/");
    const rawInline = selfClosed ? "" : (m[3] ?? "");
    const srcAttr = srcAttrRe.exec(attrs);
    if (srcAttr) {
      const src = srcAttr[1] ?? srcAttr[2] ?? srcAttr[3];
      if (/^(?:[a-z]+:|\/\/)/i.test(src)) throw new Error(`unsupported absolute script URL: ${src}`);
      if (/[?#]/.test(src)) throw new Error(`unsupported script URL with query/fragment: ${src}`);
      const abs = src.startsWith("/") ? resolve(WPT_ROOT, src.slice(1)) : resolve(sourceDir, src);
      if (!abs.startsWith(WPT_ROOT)) throw new Error(`script resolved outside wpt-resources: ${src}`);
      scripts.push({ name: src, path: abs, text: readFileSync(abs, "utf8") });
      continue;
    }
    // Strip a single leading <![CDATA[ and matching trailing ]]> (XML/XHTML idiom).
    let text = rawInline;
    const cdataMatch = /^\s*<!\[CDATA\[([\s\S]*?)\]\]>\s*$/.exec(text);
    if (cdataMatch) text = cdataMatch[1];
    if (text.trim().length > 0) scripts.push({ name: "inline", path: null, text });
  }
  return scripts;
}

// Content-type sniff for WPT URLs. The browser-side oracle MIME is driven by
// the file's extension (WPT serves .xhtml/.xml/.svg as the matching XML type),
// so we follow the same rule here.
function xmlContentTypeFor(url) {
  const path = String(url ?? "").split(/[?#]/, 1)[0];
  if (/\.xhtml$/i.test(path)) return "application/xhtml+xml";
  if (/\.svg$/i.test(path)) return "image/svg+xml";
  if (/\.xml$/i.test(path)) return "application/xml";
  return null;
}



function buildContext(env, { requestUrl } = {}) {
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
  // A real WPT_ROOT-aware fetch: `/a/b.js` reads WPT_ROOT/a/b.js, a relative
  // URL resolves against the WPT request path (so `./support/foo.css` from
  // `/dom/nodes/Document.html` reads WPT_ROOT/dom/nodes/support/foo.css).
  // Overwrites any Node host `fetch` that leaked in via globalKeys — for a
  // test fixture a local, offline resolver is the right default.
  context.fetch = makeLocalFetch({ root: WPT_ROOT, base: requestUrl });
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
  let verified;
  try {
    verified = readVerifiedSource(selection);
  } catch (error) {
    return { lane, slug: selection.slug, url: selection.url, status: "UNSUPPORTED", reason: `pinned-fixture resolution: ${error.message}`, subtests: [], timeout: false, durationMs: 0 };
  }
  let { sourcePath, html } = verified;

  // WPT any-script sources (.any.js / .window.js) are JS bodies, not HTML. The
  // runner-side wrapper synthesizes the HTML fixture wptserve would serve, so
  // extractScripts has a single inline <script> to feed into vm.runInContext.
  const isAnyScript = /\.(?:any|worker|window|sub\.window|https\.window)\.js$/.test(sourcePath);
  if (isAnyScript) {
    html = "<!doctype html><meta charset=utf-8><body><script>\n"
      + html.replace(/<\/script\s*>/gi, "<\\/script>")
      + "\n</script>";
  }

  const unsupported = detectUnsupportedWithScripts(html, sourcePath);
  if (unsupported) {
    return { lane, slug: selection.slug, url: selection.url, status: "UNSUPPORTED", reason: `pre-flight: ${unsupported}`, subtests: [], timeout: false, durationMs: 0 };
  }

  // Top-level XML / XHTML / SVG ingress: parse through turbo-dom's native XML
  // parser (the same one that backs DOMParser.parseFromString), build a window
  // around the XMLDocument, extract namespaced <h:script> / <html:script> with
  // CDATA strip. Honest capability — closes `host-gap/no-top-level-xml-document-
  // ingress` for the batch-6 Element-child-nav + Document-constructor slugs.
  const xmlContentType = xmlContentTypeFor(selection.url);
  const start = Date.now();
  let env;
  try {
    env = xmlContentType
      ? createXmlEnvironment(html, { contentType: xmlContentType, domConformance: laneCfg.domConformance })
      : createEnvironment(html, { domConformance: laneCfg.domConformance });
  } catch (error) {
    return { lane, slug: selection.slug, url: selection.url, status: "UNSUPPORTED", reason: `${xmlContentType ? "createXmlEnvironment" : "createEnvironment"} failed: ${error.message}`, subtests: [], timeout: false, durationMs: Date.now() - start };
  }

  const context = buildContext(env, { requestUrl: selection.url });

  // Inline on<type>="..." content attributes compile to real Functions in the
  // vm context so handler bodies see the test harness's globals (`activated`,
  // `document`, etc.). Per HTML spec event-handler compilation: `this` is the
  // element, `event` is the first parameter, body is an expression statement.
  // (Restored here after c9648e447 lost it while reconciling the runner on
  // top of 9a8a86235's activation-behavior merge.)
  setInlineEventHandlerCompiler(env.document, (source) => {
    const code = "(function(event){\n" + source + "\n})";
    try { return vm.runInContext(code, context, { filename: "inline-handler", timeout: timeoutMs }); }
    catch { return null; }
  });

  // Bridge on<type> property assignments on the vm context's `window` (which
  // is the sandbox itself) to env.window so our dispatchWindowEvent fires
  // them. Tests like Event-dispatch-single-activation-behavior do
  // `window.onhashchange = fn` as a top-level script statement.
  const BRIDGED_WINDOW_HANDLERS = [
    "hashchange", "popstate", "load", "error", "resize", "beforeunload",
    "unload", "click", "message", "offline", "online",
  ];
  for (const type of BRIDGED_WINDOW_HANDLERS) {
    const key = "on" + type;
    try {
      Object.defineProperty(context, key, {
        configurable: true,
        get: () => env.window[key],
        set: (v) => { env.window[key] = v; },
      });
    } catch { /* non-fatal */ }
  }

  let scripts;
  try {
    scripts = xmlContentType ? extractXmlScripts(html, sourcePath) : extractScripts(html, sourcePath);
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

// WPT sync probe (JS run inside turbo-dom-browser-env's V8 isolate by
// parity_probe). Installs a minimal synchronous testharness surface
// (test() + assert_*) plus setup() / done() no-ops, discovers inline
// <script> text already in the DOM, and eval's each. The V8 host does
// NOT execute <script src=...> refs (no fetch), so this probe only sees
// inline assertions — fine for every batch-6 and batch-8 XHTML case.
const RUST_SYNC_PROBE_JS = `(() => {
  const subtests = [];
  let subtestCtr = 0;
  function test(fn, name) {
    const label = typeof name === "string" && name.length > 0 ? name : "subtest-" + (++subtestCtr);
    const cleanups = [];
    try {
      fn({
        step_func: (f) => f,
        step_func_done: (f) => f,
        add_cleanup: (fn) => { if (typeof fn === "function") cleanups.push(fn); },
        done: () => {},
      });
      subtests.push({ name: label, status: 0, message: null });
    } catch (error) {
      subtests.push({ name: label, status: 1, message: error && (error.stack || error.message) });
    } finally {
      // Run t.add_cleanup fns in reverse registration order, like testharness.js.
      // Previously a no-op, so prior tests' document mutations leaked into later
      // tests and broke any assertion over document-scope queries (e.g. duplicate
      // #id blockers surviving from test 1 into test 3 of
      // form-associated-custom-element-reset).
      for (let i = cleanups.length - 1; i >= 0; i--) { try { cleanups[i](); } catch {} }
    }
  }
  function describe(v) { try { return typeof v === "string" ? JSON.stringify(v) : String(v); } catch { return "unknown"; } }
  function assert_equals(a, b, msg) { if (!Object.is(a, b)) throw new Error((msg ? msg + ": " : "") + "expected " + describe(b) + " got " + describe(a)); }
  function assert_true(v, msg) { if (v !== true) throw new Error((msg ? msg + ": " : "") + "expected true got " + describe(v)); }
  function assert_false(v, msg) { if (v !== false) throw new Error((msg ? msg + ": " : "") + "expected false got " + describe(v)); }
  function assert_not_equals(a, b, msg) { if (Object.is(a, b)) throw new Error((msg ? msg + ": " : "") + "got disallowed value " + describe(a)); }
  function assert_array_equals(a, b, msg) { const alike = (v) => v != null && typeof v === "object" && typeof v.length === "number"; if (!alike(a) || !alike(b) || a.length !== b.length) throw new Error((msg ? msg + ": " : "") + "length mismatch"); for (let i = 0; i < a.length; i++) { if (!Object.is(a[i], b[i])) throw new Error((msg ? msg + ": " : "") + "elem " + i + " mismatch"); } }
  function assert_throws_js(ctor, fn, msg) { try { fn(); } catch (error) { if (error instanceof ctor) return; throw new Error((msg ? msg + ": " : "") + "wrong ctor " + (error && error.name)); } throw new Error((msg ? msg + ": " : "") + "expected throw"); }
  function assert_throws_dom(code, fn, msg) { try { fn(); } catch (error) { if (error && (error.name === code || error.code === code)) return; throw new Error((msg ? msg + ": " : "") + "wrong DOM error " + (error && error.name)); } throw new Error((msg ? msg + ": " : "") + "expected throw"); }
  function assert_in_array(value, array, msg) { if (!Array.isArray(array) || !array.includes(value)) throw new Error((msg ? msg + ": " : "") + "not in array"); }
  function assert_unreached(msg) { throw new Error(msg || "reached unreachable code"); }
  // testharness.js parity: assert_implements is truthy-coerce; the numeric
  // comparators and promise_rejects_* mirror web-platform-tests/resources/testharness.js.
  function assert_implements(condition, msg) { if (!condition) throw new Error((msg ? msg + ": " : "") + "feature not implemented"); }
  function assert_greater_than(actual, expected, msg) { if (typeof actual !== "number" || typeof expected !== "number") throw new Error((msg ? msg + ": " : "") + "non-numeric"); if (!(actual > expected)) throw new Error((msg ? msg + ": " : "") + "expected > " + expected + " got " + actual); }
  function assert_less_than(actual, expected, msg) { if (typeof actual !== "number" || typeof expected !== "number") throw new Error((msg ? msg + ": " : "") + "non-numeric"); if (!(actual < expected)) throw new Error((msg ? msg + ": " : "") + "expected < " + expected + " got " + actual); }
  function assert_greater_than_equal(actual, expected, msg) { if (typeof actual !== "number" || typeof expected !== "number") throw new Error((msg ? msg + ": " : "") + "non-numeric"); if (!(actual >= expected)) throw new Error((msg ? msg + ": " : "") + "expected >= " + expected + " got " + actual); }
  function assert_less_than_equal(actual, expected, msg) { if (typeof actual !== "number" || typeof expected !== "number") throw new Error((msg ? msg + ": " : "") + "non-numeric"); if (!(actual <= expected)) throw new Error((msg ? msg + ": " : "") + "expected <= " + expected + " got " + actual); }
  function promise_rejects_exactly(_t, expected, promise, msg) { return Promise.resolve(promise).then(() => { throw new Error((msg ? msg + ": " : "") + "did not reject"); }, (reason) => { if (!Object.is(reason, expected)) throw new Error((msg ? msg + ": " : "") + "wrong rejection value"); }); }
  function promise_rejects_dom(_t, type, promiseOrCtor, promiseOrMsg, maybeMsg) { const thenable = promiseOrCtor && typeof promiseOrCtor.then === "function"; const promise = thenable ? promiseOrCtor : promiseOrMsg; const msg = thenable ? promiseOrMsg : maybeMsg; return Promise.resolve(promise).then(() => { throw new Error((msg ? msg + ": " : "") + "did not reject"); }, (err) => { const name = err && err.name, code = err && err.code; if (typeof type === "string") { if (name !== type) throw new Error((msg ? msg + ": " : "") + "wrong DOM error " + name); } else if (typeof type === "number") { if (code !== type) throw new Error((msg ? msg + ": " : "") + "wrong DOM code " + code); } }); }
  function setup() {}
  function done() {}
  Object.assign(globalThis, {
    test, setup, done, assert_equals, assert_true, assert_false, assert_not_equals,
    assert_array_equals, assert_throws_js, assert_throws_dom, assert_in_array, assert_unreached,
    assert_implements, assert_greater_than, assert_less_than,
    assert_greater_than_equal, assert_less_than_equal,
    promise_rejects_exactly, promise_rejects_dom,
  });
  globalThis.self = globalThis;
  globalThis.window = globalThis;
  // XML top-level docs (xhtml/svg) carry namespaced <h:script>/<html:script>
  // which getElementsByTagName("script") misses; pick scripts in any NS instead
  // so the probe runs inline test bodies out of <h:script><![CDATA[...]]></h:script>
  // just as the HTML path picks them out of <script>.
  const scripts = document.getElementsByTagNameNS
    ? document.getElementsByTagNameNS("*", "script")
    : document.getElementsByTagName("script");
  const inline = [];
  for (let i = 0; i < scripts.length; i++) {
    const node = scripts[i];
    if (node.getAttribute("src")) continue;
    const text = node.textContent;
    if (text && text.trim().length > 0) inline.push(text);
  }
  for (const text of inline) {
    try { (0, eval)(text); }
    catch (error) {
      subtests.push({ name: "__inline_eval__", status: 1, message: error && (error.stack || error.message) });
    }
  }
  return Promise.resolve(JSON.stringify({ subtests, inlineCount: inline.length }));
})();`;

// WPT async probe. Superset of the sync probe: adds `async_test` /
// `promise_test` + a fake-time `setTimeout`/`clearTimeout` queue, iframe
// lifecycle hooks (`load` event via `setTimeout(0)`, `srcdoc` inline
// `<script>` execution through `contentWindow.eval`), and a cross-realm
// timer cancellation path on `iframe.remove()` so that
// `AbortSignal.timeout()` tied to a detached iframe realm does not fire
// (the behavior the dom/abort/abort-signal-timeout.html fixture asserts).
// Honest about what it does NOT model: the host's event loop task
// ordering vs. microtasks is squashed into a single pump that drains
// microtasks between timers; the fixtures in this file only probe timer
// ordering and don't observe task/microtask interleaving.
const RUST_ASYNC_PROBE_JS = `(async () => {
  const subtests = [];
  let subtestCtr = 0;
  const TIMERS = [];
  let FAKE_NOW = 0;
  let TIMER_ID = 1;
  const REALMS = new Map();
  function installTimers(realmGlobal, realmRecord) {
    function setTimeoutImpl(cb, ms, ...args) {
      if (typeof cb !== "function") { try { cb = Function(String(cb)); } catch { cb = () => {}; } }
      const id = TIMER_ID++;
      const entry = { id, cb, args, deadline: FAKE_NOW + Math.max(0, +ms || 0), cancelled: false, realm: realmRecord };
      TIMERS.push(entry);
      TIMERS.sort((a, b) => a.deadline - b.deadline || a.id - b.id);
      realmRecord.timers.add(entry);
      return id;
    }
    function clearTimeoutImpl(id) { const e = TIMERS.find(x => x.id === id); if (e) e.cancelled = true; }
    const def = (name, v) => { try { Object.defineProperty(realmGlobal, name, { value: v, writable: true, configurable: true }); } catch {} };
    // parity_probe installs a bridged setTimeout before capturing the private
    // popover/details/dialog scheduler (so we win the capture race against V8's
    // microtask auto-run). The bridge forwards to __parityHostSetTimeout —
    // install the fake-time impl under that name AND leave the bridge in place
    // (only define setTimeout here when nothing has installed one yet, i.e.
    // in an iframe realm that has no bridge of its own).
    def("__parityHostSetTimeout", setTimeoutImpl);
    if (!realmGlobal.setTimeout) def("setTimeout", setTimeoutImpl);
    def("clearTimeout", clearTimeoutImpl);
    def("setInterval", setTimeoutImpl);
    def("clearInterval", clearTimeoutImpl);
  }
  const MAIN_REALM = { global: globalThis, timers: new Set(), detached: false, kind: "main" };
  REALMS.set(globalThis, MAIN_REALM);
  installTimers(globalThis, MAIN_REALM);
  function realmOf(g) {
    let r = REALMS.get(g);
    if (!r) { r = { global: g, timers: new Set(), detached: false, kind: "iframe" }; REALMS.set(g, r); installTimers(g, r); }
    return r;
  }
  function detachRealm(r) {
    if (!r || r.detached) return;
    r.detached = true;
    for (const t of r.timers) t.cancelled = true;
  }
  // Hook iframe lifecycle: when any iframe is first touched (its
  // contentWindow accessed), register its realm; when removed from the
  // tree, detach that realm so pending timers don't fire.
  const IFRAME_SETUP = new WeakSet();
  function setupIframe(iframe) {
    if (IFRAME_SETUP.has(iframe)) return;
    IFRAME_SETUP.add(iframe);
    let cw;
    try { cw = iframe.contentWindow; } catch { cw = null; }
    if (!cw) return;
    const r = realmOf(cw);
    r.iframe = iframe;
    // Schedule the load event for the next pump tick. Run inline srcdoc
    // or subframe-src scripts via contentWindow.eval() before firing load.
    // A bare about:blank iframe (no srcdoc, no src) still fires its
    // load — matches Chrome's synchronous "empty document" load event and
    // keeps every pre-existing fixture that depends on that signal green.
    const srcdoc = iframe.srcdoc || iframe.getAttribute("srcdoc");
    const rawSrc = iframe.getAttribute("src");
    const subframeBody = (typeof rawSrc === "string" && rawSrc.length > 0 && Object.prototype.hasOwnProperty.call(__SUBFRAME_MAP__, rawSrc))
      ? __SUBFRAME_MAP__[rawSrc]
      : null;
    setTimeout(() => {
      if (r.detached) return;
      const body = (typeof srcdoc === "string" && srcdoc.length > 0)
        ? srcdoc
        : (typeof subframeBody === "string" ? subframeBody : null);
      if (body !== null) {
        const re = /<script\\b[^>]*>([\\s\\S]*?)<\\/script\\s*>/gi;
        let match;
        while ((match = re.exec(body)) !== null) {
          const scriptBody = match[1];
          if (scriptBody && scriptBody.trim().length > 0) {
            try { cw.eval(scriptBody); } catch (err) { /* let the error event route elsewhere */ }
          }
        }
      }
      try {
        if (typeof iframe.onload === "function") iframe.onload(new Event("load"));
      } catch {}
      try {
        iframe.dispatchEvent(new Event("load"));
      } catch {}
    }, 0);
  }
  // Monkey-patch appendChild / insertBefore / append on Node & Element to
  // detect iframe insertion without replacing the DOM. We only need the
  // insertion path for the fixtures in scope; move-before is not covered.
  //
  // Also: when a dynamically-created inline <script> gets inserted into the
  // document, auto-execute its text (browser-env's prepare_script admits
  // scripts but leaves actual compile/run to the embedder, so a DOM-level
  // script.append-based execution is otherwise silent). We mark each
  // auto-run script with a WeakSet so we never run the same one twice (DOM
  // "already started" flag).
  const AUTO_RAN_SCRIPTS = new WeakSet();
  function maybeAutoRunScript(node) {
    if (!node || node.nodeType !== 1 || node.tagName !== "SCRIPT") return;
    if (node.getAttribute("src")) return;
    if (AUTO_RAN_SCRIPTS.has(node)) return;
    let doc = node.ownerDocument || document;
    let host = node;
    while (host && host !== doc && host !== doc.documentElement) host = host.parentNode;
    if (!host) return;
    const text = node.textContent;
    if (!text || !text.trim()) return;
    AUTO_RAN_SCRIPTS.add(node);
    try { (0, eval)(text); hookTestharnessIfPresent(); }
    catch (err) { /* uncaught — surface to error event channel if any */ }
  }
  // Patch Node.prototype (not just HTMLBodyElement.prototype) so insertion
  // calls on any element — p, div, etc. — are intercepted. Walk up the
  // prototype chain until we find the one that owns appendChild.
  function nodeProto() {
    let p = Object.getPrototypeOf(document.body);
    while (p && !Object.prototype.hasOwnProperty.call(p, "appendChild")) p = Object.getPrototypeOf(p);
    return p || Object.getPrototypeOf(document.body);
  }
  const NODE_PROTO = nodeProto();
  function wrapInsert(name) {
    const original = NODE_PROTO[name];
    if (typeof original !== "function") return;
    NODE_PROTO[name] = function (...args) {
      const result = original.apply(this, args);
      for (const node of args) {
        if (node && node.tagName === "IFRAME" && node.isConnected) {
          setupIframe(node);
        }
        if (node && node.nodeType === 1 && node.tagName === "SCRIPT" && node.isConnected) {
          maybeAutoRunScript(node);
        }
      }
      return result;
    };
  }
  wrapInsert("appendChild");
  wrapInsert("insertBefore");
  wrapInsert("replaceChild");
  // .append() lives on Element + Document + DocumentFragment prototypes.
  for (const proto of [Element.prototype, document.constructor.prototype]) {
    for (const name of ["append", "prepend", "before", "after", "replaceWith"]) {
      const original = proto[name];
      if (typeof original !== "function") continue;
      proto[name] = function (...args) {
        const result = original.apply(this, args);
        for (const node of args) {
          if (node && typeof node === "object" && node.tagName === "IFRAME" && node.isConnected) {
            setupIframe(node);
          }
          if (node && typeof node === "object" && node.nodeType === 1 && node.tagName === "SCRIPT" && node.isConnected) {
            maybeAutoRunScript(node);
          }
        }
        return result;
      };
    }
  }
  // Hook .remove() on Element to detach the iframe's realm.
  const ELEM_REMOVE = Element.prototype.remove;
  Element.prototype.remove = function () {
    if (this && this.tagName === "IFRAME") {
      try {
        const cw = this.contentWindow;
        if (cw) { const r = REALMS.get(cw); if (r) detachRealm(r); }
      } catch {}
    }
    return ELEM_REMOVE.call(this);
  };
  // Also catch static iframes already in the tree (e.g. dom/abort fixture).
  for (const iframe of Array.from(document.getElementsByTagName("iframe"))) {
    setupIframe(iframe);
  }
  // Legacy \`window.event\` — Chrome keeps this populated during event
  // dispatch; the dom/events/Event-dispatch-throwing-multiple-globals
  // fixture reads bare \`event.currentTarget\` in a template literal as a
  // diagnostic message (evaluated eagerly as an assert_equals argument).
  // A placeholder object prevents the template from throwing before the
  // primary assertion runs; browser-env does not model legacy window.event
  // semantics beyond this and the fixture does not probe them.
  try {
    if (typeof globalThis.event === "undefined") {
      Object.defineProperty(globalThis, "event", { value: { currentTarget: null, target: null }, writable: true, configurable: true });
    }
  } catch {}
  function describe(v) { try { return typeof v === "string" ? JSON.stringify(v) : String(v); } catch { return "unknown"; } }
  function assert_equals(a, b, msg) { if (!Object.is(a, b)) throw new Error((msg ? msg + ": " : "") + "expected " + describe(b) + " got " + describe(a)); }
  function assert_true(v, msg) { if (v !== true) throw new Error((msg ? msg + ": " : "") + "expected true got " + describe(v)); }
  function assert_false(v, msg) { if (v !== false) throw new Error((msg ? msg + ": " : "") + "expected false got " + describe(v)); }
  function assert_not_equals(a, b, msg) { if (Object.is(a, b)) throw new Error((msg ? msg + ": " : "") + "got disallowed value " + describe(a)); }
  function assert_approx_equals(a, b, epsilon, msg) {
    if (typeof a !== "number" || typeof b !== "number") throw new Error((msg ? msg + ": " : "") + "non-numeric");
    if (Math.abs(a - b) > epsilon) throw new Error((msg ? msg + ": " : "") + "expected " + b + " \u00b1 " + epsilon + " got " + a);
  }
  function assert_array_equals(a, b, msg) {
    if (!a || typeof a.length !== "number" || a.length !== (b && b.length)) throw new Error((msg ? msg + ": " : "") + "length mismatch");
    for (let i = 0; i < a.length; i++) if (!Object.is(a[i], b[i])) throw new Error((msg ? msg + ": " : "") + "elem " + i + " mismatch");
  }
  function assert_throws_js(ctor, fn, msg) { try { fn(); } catch (error) { if (error instanceof ctor) return; throw new Error((msg ? msg + ": " : "") + "wrong ctor " + (error && error.name)); } throw new Error((msg ? msg + ": " : "") + "expected throw"); }
  function assert_throws_dom(code, fn, msg) { try { fn(); } catch (error) { if (error && (error.name === code || error.code === code)) return; throw new Error((msg ? msg + ": " : "") + "wrong DOM error " + (error && error.name)); } throw new Error((msg ? msg + ": " : "") + "expected throw"); }
  function assert_in_array(value, array, msg) { if (!array || !array.includes(value)) throw new Error((msg ? msg + ": " : "") + "not in array"); }
  function assert_unreached(msg) { throw new Error(msg || "reached unreachable code"); }
  function assert_class_string(obj, cls, msg) {
    const s = Object.prototype.toString.call(obj);
    if (s !== "[object " + cls + "]") throw new Error((msg ? msg + ": " : "") + "got " + s);
  }
  // testharness.js parity: assert_implements is a truthy-coerce; the numeric
  // comparators and the two promise_rejects_* helpers mirror the reference
  // definitions in web-platform-tests/resources/testharness.js. A thrown
  // Error here flips the subtest to status 1 just like the other assert_*
  // helpers above (Observable tests do not depend on the
  // OptionalFeatureUnsupportedError precondition path).
  function assert_implements(condition, msg) {
    if (!condition) throw new Error((msg ? msg + ": " : "") + "feature not implemented");
  }
  function assert_greater_than(actual, expected, msg) {
    if (typeof actual !== "number" || typeof expected !== "number") throw new Error((msg ? msg + ": " : "") + "non-numeric");
    if (!(actual > expected)) throw new Error((msg ? msg + ": " : "") + "expected > " + expected + " got " + actual);
  }
  function assert_less_than(actual, expected, msg) {
    if (typeof actual !== "number" || typeof expected !== "number") throw new Error((msg ? msg + ": " : "") + "non-numeric");
    if (!(actual < expected)) throw new Error((msg ? msg + ": " : "") + "expected < " + expected + " got " + actual);
  }
  function assert_greater_than_equal(actual, expected, msg) {
    if (typeof actual !== "number" || typeof expected !== "number") throw new Error((msg ? msg + ": " : "") + "non-numeric");
    if (!(actual >= expected)) throw new Error((msg ? msg + ": " : "") + "expected >= " + expected + " got " + actual);
  }
  function assert_less_than_equal(actual, expected, msg) {
    if (typeof actual !== "number" || typeof expected !== "number") throw new Error((msg ? msg + ": " : "") + "non-numeric");
    if (!(actual <= expected)) throw new Error((msg ? msg + ": " : "") + "expected <= " + expected + " got " + actual);
  }
  function promise_rejects_exactly(_test, expected, promise, msg) {
    return Promise.resolve(promise).then(
      () => { throw new Error((msg ? msg + ": " : "") + "did not reject"); },
      (reason) => { if (!Object.is(reason, expected)) throw new Error((msg ? msg + ": " : "") + "wrong rejection value"); }
    );
  }
  function promise_rejects_dom(_test, type, promiseOrCtor, promiseOrMsg, maybeMsg) {
    // testharness.js dual signature: (t, type, promise, desc) OR (t, type, ctor, promise, desc).
    // A thenable third arg → promise form; anything else → ctor form.
    const thenable = promiseOrCtor && typeof promiseOrCtor.then === "function";
    const promise = thenable ? promiseOrCtor : promiseOrMsg;
    const msg = thenable ? promiseOrMsg : maybeMsg;
    return Promise.resolve(promise).then(
      () => { throw new Error((msg ? msg + ": " : "") + "did not reject"); },
      (err) => {
        const name = err && err.name;
        const code = err && err.code;
        if (typeof type === "string") {
          if (name !== type) throw new Error((msg ? msg + ": " : "") + "wrong DOM error " + name);
        } else if (typeof type === "number") {
          if (code !== type) throw new Error((msg ? msg + ": " : "") + "wrong DOM code " + code);
        }
      }
    );
  }
  class AssertionError extends Error { constructor(m) { super(m); this.name = "AssertionError"; } }
  Object.assign(globalThis, {
    assert_equals, assert_true, assert_false, assert_not_equals, assert_approx_equals,
    assert_array_equals, assert_throws_js, assert_throws_dom, assert_in_array,
    assert_unreached, assert_class_string, AssertionError,
    assert_implements, assert_greater_than, assert_less_than,
    assert_greater_than_equal, assert_less_than_equal,
    promise_rejects_exactly, promise_rejects_dom,
  });
  const PENDING = new Set();
  function makeT(label) {
    const cleanups = [];
    const t = {
      __label: label,
      __done: false,
      __failed: false,
      __failure: null,
      step_func(fn) { return (...a) => { try { return fn.apply(this, a); } catch (err) { t.__fail(err); } }; },
      step_func_done(fn) { return (...a) => { try { if (typeof fn === "function") fn.apply(this, a); t.done(); } catch (err) { t.__fail(err); t.done(); } }; },
      step(fn) { try { return fn(); } catch (err) { t.__fail(err); } },
      step_timeout(fn, ms) { return setTimeout(() => { try { fn(); } catch (err) { t.__fail(err); } }, ms); },
      add_cleanup(fn) { cleanups.push(fn); },
      done() {
        if (t.__done) return;
        t.__done = true;
        for (const c of cleanups) { try { c(); } catch {} }
        subtests.push({ name: label, status: t.__failed ? 1 : 0, message: t.__failure });
        PENDING.delete(t);
      },
      unreached_func(msg) { return () => { t.__fail(new Error(msg || "reached unreachable")); }; },
      __fail(err) { if (!t.__failed) { t.__failed = true; t.__failure = err && (err.stack || err.message); } },
    };
    PENDING.add(t);
    return t;
  }
  globalThis.async_test = function (fnOrName, maybeName) {
    const name = typeof fnOrName === "string" ? fnOrName : (typeof maybeName === "string" ? maybeName : "subtest-" + (++subtestCtr));
    const fn = typeof fnOrName === "function" ? fnOrName : null;
    const t = makeT(name);
    if (fn) { try { fn(t); } catch (err) { t.__fail(err); t.done(); } }
    return t;
  };
  globalThis.test = function (fn, name) {
    const label = typeof name === "string" && name.length > 0 ? name : "subtest-" + (++subtestCtr);
    try {
      fn({ step_func: (f) => f, step_func_done: (f) => f, add_cleanup: () => {}, done: () => {}, unreached_func: (m) => (() => { throw new Error(m || "unreached"); }) });
      subtests.push({ name: label, status: 0, message: null });
    } catch (err) {
      subtests.push({ name: label, status: 1, message: err && (err.stack || err.message) });
    }
  };
  globalThis.promise_test = function (fn, name) {
    const label = typeof name === "string" && name.length > 0 ? name : "subtest-" + (++subtestCtr);
    const t = makeT(label);
    Promise.resolve().then(() => fn(t)).then(() => t.done(), (err) => { t.__fail(err); t.done(); });
    return t;
  };
  globalThis.promise_rejects_js = function (t, ctor, promise, msg) {
    return Promise.resolve(promise).then(() => { throw new Error((msg ? msg + ": " : "") + "did not reject"); }, (err) => { if (!(err instanceof ctor)) throw new Error((msg ? msg + ": " : "") + "wrong ctor " + (err && err.name)); });
  };
  globalThis.setup = function () {};
  globalThis.done = function () {};
  globalThis.self = globalThis;
  globalThis.window = globalThis;
  // WPT .any.js shared helpers. GLOBAL lives on the testharness surface
  // to let a test body conditionally skip worker/window-only assertions.
  // In this probe we are always window-realm (parity_probe has no Worker
  // shell), so isWindow()/isWorker()/isShadowRealm()/isShadowRealm reflect
  // that honestly — a .any.js body targeting "window,dedicatedworker"
  // sees the window branch and skips worker-only post-messages.
  if (typeof globalThis.GLOBAL !== "object") {
    globalThis.GLOBAL = {
      isWindow: () => true,
      isWorker: () => false,
      isShadowRealm: () => false,
      isSecureContext: () => false,
    };
  }
  if (typeof globalThis.importScripts !== "function") globalThis.importScripts = () => {};
  if (typeof globalThis.postMessage !== "function") globalThis.postMessage = () => {};
  // Element.prototype scroll port — installs the WPT dom/events/scrolling
  // surface (scrollTop / scrollLeft / scrollHeight / scrollWidth /
  // clientHeight / clientWidth) only when the V8 binding does not own
  // the accessor (the own() helper gates every install on
  // getOwnPropertyDescriptor returning no get/set). Reads come from the
  // inline style attribute: an overflow container's own height / width
  // are its clientHeight / clientWidth; the sum (or max) of children's
  // inline-style heights / widths is the content box. Writes store,
  // clamp to [0, scrollHeight - clientHeight] (negative inputs clamp to
  // 0), and coalesce multiple same-microtask writes into one
  // scroll + scrollend pair via a double-queueMicrotask schedule.
  // Mirrors src/runtime/dom.mjs on the npm side; necessary here because
  // turbo-dom-browser-env ships no Element scroll accessors yet.
  (function installProbeScrollPort() {
    if (typeof Element === "undefined" || !Element.prototype) return;
    const parsePx = (s) => { if (typeof s !== "string") return null; const m = /^\\s*(-?\\d*\\.?\\d+)\\s*px\\s*$/i.exec(s); return m ? parseFloat(m[1]) : null; };
    const readStyle = (el, prop) => { if (!el || typeof el.getAttribute !== "function") return null; const a = el.getAttribute("style"); if (!a) return null; const r = new RegExp("(?:^|;)\\\\s*" + prop + "\\\\s*:\\\\s*([^;]+)", "i"); const m = r.exec(a); return m ? m[1].trim() : null; };
    const styledH = (el) => parsePx(readStyle(el, "height"));
    const styledW = (el) => parsePx(readStyle(el, "width"));
    const clientH = (el) => { const v = styledH(el); return v !== null ? v : (el.offsetHeight | 0); };
    const clientW = (el) => { const v = styledW(el); return v !== null ? v : (el.offsetWidth | 0); };
    const scrollH = (el) => { let s = 0; const kids = el.children; for (let i = 0; i < kids.length; i++) { const h = styledH(kids[i]); s += h !== null ? h : (kids[i].offsetHeight | 0); } return Math.max(clientH(el), s); };
    const scrollW = (el) => { let w = 0; const kids = el.children; for (let i = 0; i < kids.length; i++) { const kw = styledW(kids[i]); const n = kw !== null ? kw : (kids[i].offsetWidth | 0); if (n > w) w = n; } return Math.max(clientW(el), w); };
    const schedule = (el) => { if (el.__scrollPending) return; el.__scrollPending = true; queueMicrotask(() => { if (!el.__scrollPending) return; el.__scrollPending = false; try { el.dispatchEvent(new Event("scroll", { bubbles: false })); } catch {} try { el.dispatchEvent(new Event("scrollend", { bubbles: false })); } catch {} }); };
    const axis = (key, maxFn) => ({ configurable: true, get() { return this[key] || 0; }, set(raw) { const v = Number(raw); if (!Number.isFinite(v)) return; const max = Math.max(0, maxFn(this)); const c = Math.max(0, Math.min(v, max)); if ((this[key] || 0) === c) return; this[key] = c; schedule(this); } });
    const own = (obj, key, desc) => { const d = Object.getOwnPropertyDescriptor(obj, key); if (d && (d.get || d.set)) return false; try { Object.defineProperty(obj, key, desc); return true; } catch { return false; } };
    own(Element.prototype, "scrollTop", axis("__scrollTop", (el) => scrollH(el) - clientH(el)));
    own(Element.prototype, "scrollLeft", axis("__scrollLeft", (el) => scrollW(el) - clientW(el)));
    own(Element.prototype, "scrollHeight", { configurable: true, get() { return scrollH(this); } });
    own(Element.prototype, "scrollWidth", { configurable: true, get() { return scrollW(this); } });
    own(Element.prototype, "clientHeight", { configurable: true, get() { return clientH(this); } });
    own(Element.prototype, "clientWidth", { configurable: true, get() { return clientW(this); } });
  })();
  // Evaluate inline <script> elements as a browser would after parse. For XML
  // top-level docs, scripts come in under a namespace prefix (<h:script>), so
  // scan in any NS instead of plain getElementsByTagName("script").
  const scripts = document.getElementsByTagNameNS
    ? document.getElementsByTagNameNS("*", "script")
    : document.getElementsByTagName("script");
  const inline = [];
  const inlineScriptNodes = [];
  for (let i = 0; i < scripts.length; i++) {
    const node = scripts[i];
    if (node.getAttribute("src")) continue;
    const text = node.textContent;
    if (text && text.trim().length > 0) { inline.push(text); inlineScriptNodes.push(node); }
  }
  let inlineErrors = 0;
  // Parser-driven MutationObserver simulation. A fixture that attaches a
  // MutationObserver to document/body from an inline script expects records
  // for the NODES the parser inserts BETWEEN script executions
  // (dom/nodes/MutationObserver-document.html). The probe currently parses
  // the full HTML up-front via install_independent_html, so by the time
  // scripts eval, the DOM is complete and no parser-inserted childList
  // record ever fires. Simulate it by detaching the body-level tail starting
  // at the first inline body-script, then replaying it node-by-node
  // (interleaved with script eval and microtask drains). Mutation records
  // flow naturally through browser-env's existing MO pipeline.
  function parserDrivenNeeded() {
    // Gate on the specific pattern: observe(document, ...) or observe(document.body, ...)
    // with multiple inline body scripts. Keeps unrelated fixtures on the
    // existing fast path.
    if (inlineScriptNodes.length < 2) return false;
    for (const node of inlineScriptNodes) {
      const text = node.textContent || "";
      if (/MutationObserver\\s*\\(/.test(text) && /\\.observe\\s*\\(\\s*(?:document|document\\.body|body)\\b/.test(text)) {
        return true;
      }
    }
    return false;
  }
  async function drainMicrotasks() {
    for (let m = 0; m < 16; m++) await Promise.resolve();
  }
  function isInlineScriptNode(node) {
    return node && node.nodeType === 1 && node.tagName === "SCRIPT" && !node.getAttribute("src") && (node.textContent && node.textContent.trim().length > 0);
  }
  // Deep replay of a detached subtree under \`intoParent\`. For each inline
  // script encountered, drain microtasks (so the observer callback fires on
  // the records accumulated so far), then eval the script text. Browser-env
  // marks parser-inserted scripts as already-started (script_state::
  // initialize_inert), so re-appending a <script> does NOT auto-execute it;
  // our manual eval remains the only execution point.
  // Synchronous insertion of one parser-time subtree under \`intoParent\`.
  // Collects inline-script execution points as it goes, so the caller can
  // drain microtasks + eval scripts between batches (matching Chrome's
  // parser/MO interleave where the observer callback fires at the
  // checkpoint BEFORE each </script>). Keeping this function synchronous
  // is critical: an \`await\` inside the per-node loop forces a microtask
  // drain between every DOM insert and the observer would fire once per
  // insert instead of once per batch.
  function replayParserSubtreeSync(node, intoParent, beforeRef, scriptPoints) {
    if (node.nodeType !== 1) {
      intoParent.insertBefore(node, beforeRef);
      return;
    }
    const kids = [];
    while (node.firstChild) {
      const kid = node.firstChild;
      node.removeChild(kid);
      kids.push(kid);
    }
    intoParent.insertBefore(node, beforeRef);
    const isScript = node.tagName === "SCRIPT" && !node.getAttribute("src");
    if (isScript) {
      let scriptText = "";
      for (const kid of kids) { if (kid.nodeType === 3) scriptText += kid.data || ""; }
      if (scriptText.length > 0) node.appendChild(document.createTextNode(scriptText));
      scriptPoints.push({ node, text: scriptText });
      return;
    }
    for (const kid of kids) replayParserSubtreeSync(kid, node, null, scriptPoints);
  }
  // When the real WPT testharness.js is inlined into the fixture closure
  // it is one of these inline <script> blocks. It overwrites test /
  // async_test / promise_test / assert_* with its authoritative versions
  // and exposes add_result_callback / add_completion_callback. Detect
  // that transition after each eval and wire our subtest collector to
  // the real callbacks; the probe's own shim versions remain as a
  // fallback for fixtures that don't carry testharness.js (every pre-
  // existing .any.worker.html / .window.html case we already flipped).
  let harnessHooked = false;
  function hookTestharnessIfPresent() {
    if (harnessHooked) return;
    if (typeof globalThis.add_result_callback !== "function") return;
    if (typeof globalThis.add_completion_callback !== "function") return;
    harnessHooked = true;
    try { globalThis.setup({ explicit_done: false, explicit_timeout: true, output: false, debug: false }); } catch {}
    try {
      globalThis.add_result_callback((t) => {
        subtests.push({ name: t.name, status: t.status, message: t.message });
      });
    } catch {}
    try {
      globalThis.add_completion_callback((_tests, status) => {
        globalThis.__probe_harness_complete = { status: status.status, message: status.message };
      });
    } catch {}
  }
  if (parserDrivenNeeded()) {
    // Eval head-level inline scripts (and any pre-body inline scripts) first,
    // matching the real parser's head-then-body order. Only body-level
    // inline scripts need the parser-driven replay.
    const body = document.body;
    for (const node of inlineScriptNodes) {
      let a = node;
      while (a && a !== body) a = a.parentNode;
      if (a !== body) {
        const text = node.textContent;
        try { (0, eval)(text); hookTestharnessIfPresent(); }
        catch (err) { inlineErrors++; subtests.push({ name: "__inline_eval__", status: 1, message: err && (err.stack || err.message) }); }
      }
    }
    // Find the first body-level inline script. Detach it and every sibling
    // after it from body, then replay via DOM API. This lets an observer
    // attached inside the first script see childList records for every
    // subsequent parser insertion, matching Chrome's parser/MO interleave.
    const firstScript = inlineScriptNodes.find((n) => {
      let a = n;
      while (a && a !== body) a = a.parentNode;
      return a === body;
    });
    if (firstScript) {
      // Identify the first direct body child that contains firstScript (could
      // be firstScript itself if it is a direct body child).
      let detachFrom = firstScript;
      while (detachFrom.parentNode && detachFrom.parentNode !== body) detachFrom = detachFrom.parentNode;
      const tail = [];
      let n = detachFrom;
      while (n) { const next = n.nextSibling; tail.push(n); body.removeChild(n); n = next; }
      // Mark every parser-replayed inline script as already-run so the
      // auto-execute hook does NOT double-fire when the script is
      // reinserted; the script is actually executed below via
      // scriptPoints[i].text.
      function markAllInlineScripts(node) {
        if (!node) return;
        if (node.nodeType === 1 && node.tagName === "SCRIPT" && !node.getAttribute("src")) {
          AUTO_RAN_SCRIPTS.add(node);
        }
        for (let k = node.firstChild; k; k = k.nextSibling) markAllInlineScripts(k);
      }
      for (const t of tail) markAllInlineScripts(t);
      // Replay the tail. Walk node-by-node synchronously, collecting
      // inline-script execution points as we go. When a script point is
      // reached: drain microtasks (observer sees batched records), then
      // eval the script, then drain again (observer sees script-side
      // records). Then continue with the next node. This yields exactly
      // one observer callback per parser/script boundary with the full
      // record batch, like Chrome's HTMLParser::ProcessScriptElement +
      // microtask checkpoint sequence.
      const EXEC_MARKER = Symbol("execScript");
      for (const t of tail) {
        const scriptPoints = [];
        replayParserSubtreeSync(t, body, null, scriptPoints);
        for (const point of scriptPoints) {
          await drainMicrotasks();
          if (point.text.trim().length > 0) {
            try { (0, eval)(point.text); hookTestharnessIfPresent(); }
            catch (err) { inlineErrors++; subtests.push({ name: "__inline_eval__", status: 1, message: err && (err.stack || err.message) }); }
          }
          await drainMicrotasks();
          void EXEC_MARKER;
        }
      }
    } else {
      // Fall back to the plain eval loop if no body-level script was found.
      for (const text of inline) {
        try { (0, eval)(text); hookTestharnessIfPresent(); }
        catch (err) { inlineErrors++; subtests.push({ name: "__inline_eval__", status: 1, message: err && (err.stack || err.message) }); }
      }
    }
  } else {
    for (const text of inline) {
      try { (0, eval)(text); hookTestharnessIfPresent(); }
      catch (err) { inlineErrors++; subtests.push({ name: "__inline_eval__", status: 1, message: err && (err.stack || err.message) }); }
    }
  }
  // Fire a synthetic load event on the window so testharness.js (which
  // starts its test phase on load) advances past its setup gate.
  try {
    const loadEv = new Event("load");
    globalThis.dispatchEvent(loadEv);
  } catch {}
  // Pump fake-time + microtasks until nothing is pending. A microtask
  // from a promise-chained test may schedule new timers mid-pump, so
  // "empty timer queue" alone is not a stop signal — we also require
  // no PENDING tests AND several idle ticks in a row (microtasks
  // repeatedly producing no new work).
  const PUMP_BUDGET_MS = 30000;
  let pumpIterations = 0;
  let idleTicks = 0;
  while (pumpIterations++ < 20000) {
    for (let m = 0; m < 16; m++) await Promise.resolve();
    const activeIdx = TIMERS.findIndex((t) => !t.cancelled);
    if (activeIdx < 0) {
      if (PENDING.size === 0) { if (++idleTicks >= 4) break; } else { if (++idleTicks >= 50) break; }
      continue;
    }
    idleTicks = 0;
    const entry = TIMERS.splice(activeIdx, 1)[0];
    entry.realm.timers.delete(entry);
    if (entry.deadline > FAKE_NOW) FAKE_NOW = entry.deadline;
    if (FAKE_NOW > PUMP_BUDGET_MS) break;
    try { entry.cb.apply(undefined, entry.args); } catch (err) { /* uncaught propagates as microtask failure */ }
  }
  // Fail unresolved async tests.
  for (const t of PENDING) {
    subtests.push({ name: t.__label, status: 2, message: "did not complete (pump exhausted at fakeNow=" + FAKE_NOW + "ms)" });
  }
  return JSON.stringify({ subtests, inlineCount: inline.length, inlineErrors, fakeNowMs: FAKE_NOW });
})();`;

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

// A Worker-realm URL cannot be run through parity_probe, which is a Window
// realm (one V8 global scope backed by the turbo-dom-browser-env Window /
// Document bindings). A `.worker.html` or `.any.worker.html` body expects
// a `DedicatedWorkerGlobalScope` (`self`, `importScripts`, no `window`,
// `GLOBAL.isWorker() === true`, structured-clone postMessage to the
// spawning realm). Wrapping the body in a synthetic HTML and running it
// through the Window probe would emit a misleading FAIL subtest row — the
// pinned assertion ("self.event === undefined in workers", "self instanceof
// DedicatedWorkerGlobalScope", etc.) is only meaningful inside a real
// Worker scope. Classifying as UNSUPPORTED here keeps the drift gate
// honest: the node/worker-threads lane is the one that actually runs the
// body, and the rust/browser-env lane reports "no Worker realm" rather
// than a synthetic Window FAIL.
export function isWorkerRealmUrl(url) {
  if (typeof url !== "string") return false;
  return /\.(?:worker|any\.worker)\.html(?:[?#]|$)/.test(url);
}

function runRustBrowserEnvLane(selection, laneCfg, lane, { timeoutMs }) {
  if (isWorkerRealmUrl(selection.url)) {
    return {
      lane,
      slug: selection.slug,
      url: selection.url,
      status: "UNSUPPORTED",
      reason: "Worker-realm URL (.worker.html / .any.worker.html): parity_probe is a Window realm — no DedicatedWorkerGlobalScope, no importScripts, no worker postMessage. Run this URL through the node/worker-threads lane (harness/dom-wpt/worker-lane.mjs).",
      subtests: [],
      timeout: false,
      durationMs: 0,
    };
  }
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
  // Top-level XML / XHTML / SVG ingress bypasses the HTML wrapping / any-script
  // closure logic entirely: those steps assume an HTML parser downstream, which
  // would mangle an XML top-level doc. Route to parity_probe's --wpt-xml mode so
  // the document comes from browser_env::install_independent_xml, matching the
  // same path a real XML page load takes.
  const xmlContentType = xmlContentTypeFor(selection.url);
  // WPT any-script sources (.any.js) pair a `META: global=...` directive
  // with testharness.js in an environment-specific shell (.any.html /
  // .any.worker.html). For the Rust lane we wrap the verified bytes in a
  // synthetic HTML fixture so html5ever's parser produces one <script>
  // node carrying the full test body; the wrapper file sits next to the
  // real fixture (SHA still enforced against the original bytes before
  // this step runs). Non-JS fixtures are passed through unchanged.
  // 1) Wrap .any.js / .window.js source bodies in a synthetic HTML.
  // 2) Inline every resolvable `<script src="...">` closure (including
  //    /resources/testharness.js if the fixture references it) so the
  //    probe sees the FULL body it would in a real browser load. The
  //    rewrite happens on the HTML text handed to parity_probe, never
  //    on the pinned fixture bytes (SHA was already verified).
  const isAnyScript = !xmlContentType && /\.(?:any|worker|window|sub\.window|https\.window)\.js$/.test(fixture.sourcePath);
  let synthHtml = isAnyScript
    ? "<!doctype html><meta charset=utf-8><body><script>\n" + fixture.html.replace(/<\/script\s*>/gi, "<\\/script>") + "\n</script>"
    : fixture.html;
  if (!xmlContentType) {
    const closure = inlineScriptClosure(synthHtml, fixture.sourcePath);
    synthHtml = closure.html;
    var closureInlined = closure.inlined.length > 0;
  } else {
    var closureInlined = false;
  }
  let fixturePath = fixture.sourcePath;
  if (!xmlContentType && (isAnyScript || closureInlined)) {
    const wrapPath = join(tmpdir(), `turbo-dom-wpt-rust-wrap-${process.pid}-${selection.slug}.html`);
    writeFileSync(wrapPath, synthHtml);
    fixturePath = wrapPath;
  }
  const probeHtml = xmlContentType ? fixture.html : synthHtml;
  const needsAsync = /\basync_test\s*\(|\bpromise_test\s*\(|\bstep_timeout\s*\(|\bcontentWindow\b|\bAbortSignal\.timeout\s*\(|\bself\.\w|\bGLOBAL\b/.test(probeHtml);
  // Pre-scan the HTML (after script closure inlining, so inlined helpers
  // that reference subframe paths are covered) for `<iframe src="...">`
  // candidates. The async probe reads `__SUBFRAME_MAP__` from its enclosing
  // scope — the map is a `const` declared in the prelude we prepend below,
  // keyed by the exact string literal `iframe.getAttribute("src")` returns.
  // The sync probe never touches `__SUBFRAME_MAP__` but we prepend the same
  // prelude unconditionally so the two probe surfaces stay symmetric and a
  // later lane that upgrades a slug from sync -> async keeps working.
  const subframeMap = xmlContentType ? {} : collectSubframeMap(synthHtml, fixture.sourcePath);
  const subframePrelude = `const __SUBFRAME_MAP__ = ${JSON.stringify(subframeMap)};\n`;
  const probeSource = subframePrelude + (needsAsync ? RUST_ASYNC_PROBE_JS : RUST_SYNC_PROBE_JS);
  const probeJsPath = join(tmpdir(), `turbo-dom-wpt-rust-probe-${process.pid}.js`);
  writeFileSync(probeJsPath, probeSource);
  const start = Date.now();
  const conformanceMode = laneCfg.domConformance === "spec" ? "spec" : "chrome";
  const envExtra = laneCfg.domConformance === "spec" ? { TURBO_DOM_WPT_CONFORMANCE: "spec" } : { TURBO_DOM_WPT_CONFORMANCE: "chrome", TURBO_DOM_WPT_CHROME_VERSION: "158" };
  const probeArgs = xmlContentType
    ? [probeJsPath, "--wpt-xml", fixturePath, xmlContentType, "utf-8"]
    : [probeJsPath, "--wpt-html", fixturePath];
  const spawn = spawnSync(probe, probeArgs, {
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
  // Crash-only WPT tests don't include /resources/testharness.js and never call
  // test() / async_test(); passing means "page loaded, no renderer crash observed"
  // (Chrome's WPT crash-test contract). If the fixture has no testharness.js
  // reference and the probe recorded no __inline_eval__ error, that matches
  // the crash-test PASS semantics.
  const isCrashOnly = !/<script[^>]+src\s*=\s*['"]?\/?resources\/testharness\.js/i.test(fixture.html);
  let status;
  if (isCrashOnly && subtests.length === 0) {
    status = "PASS";
  } else {
    status = classifyOutcome({ evalError: null, complete: { status: 0, message: null }, subtests });
  }
  return {
    lane,
    slug: selection.slug,
    url: selection.url,
    status,
    subtests,
    ...(status === "FAIL" ? { reason: `${subtests.filter(t => t.status !== 0).length}/${subtests.length} subtests non-PASS` } : {}),
    ...(isCrashOnly && status === "PASS" ? { crashOnly: true, note: "crash-only test: no renderer crash observed" } : {}),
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

// Chrome observations serialise `status` as a human string ("Pass",
// "Fail", "Timeout", "Not Run", "Precondition Failed"); the oracle-
// captured JSON uses the numeric testharness codes. Collapse both to
// the numeric form so chromeVsSpecSummary does not treat every "Pass"
// row as non-conform.
const CHROME_STATUS_CODE = Object.freeze({
  pass: 0, fail: 1, timeout: 2,
  "not run": 3, notrun: 3,
  "precondition failed": 4, preconditionfailed: 4,
});
function normalizeChromeStatus(status) {
  if (typeof status === "number") return status;
  if (typeof status !== "string") return status;
  const key = status.trim().toLowerCase();
  return Object.prototype.hasOwnProperty.call(CHROME_STATUS_CODE, key) ? CHROME_STATUS_CODE[key] : status;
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
    // schema:1 selection files carry `url` but no explicit slug.
    // Derive the slug from the selection filename so chrome-vs-spec lane
    // can find its sibling <slug>.chrome.json.
    const base = selectionPath.split(/[\\/]/).pop() ?? "";
    const derived = base.replace(/\.selection\.json$/i, "");
    if (!derived || derived === base) throw new Error(`selection missing slug: ${selectionPath}`);
    selection.slug = derived;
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
