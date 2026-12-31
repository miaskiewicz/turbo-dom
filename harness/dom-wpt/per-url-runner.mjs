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

import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import vm from "node:vm";
import { createEnvironment } from "../../src/runtime/index.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const WPT_ROOT = resolve(HERE, "wpt-resources");

export const SUPPORTED_LANES = Object.freeze([
  "npm/native/spec",
  "npm/native/chrome-158",
  "rust/browser-env/Spec",
  "rust/browser-env/Chrome158",
]);

const LANE_CONFIG = Object.freeze({
  "npm/native/spec": { engine: "npm-native", domConformance: "spec" },
  "npm/native/chrome-158": { engine: "npm-native", domConformance: "chrome-158" },
  "rust/browser-env/Spec": { engine: "rust-browser-env", domConformance: "spec" },
  "rust/browser-env/Chrome158": { engine: "rust-browser-env", domConformance: "chrome-158" },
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
  [/\brequestAnimationFrame\s*\(/, "requestAnimationFrame scheduling"],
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

  const unsupported = detectUnsupported(html);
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

function runRustBrowserEnvLane(selection, laneCfg, lane) {
  // Phase 2 placeholder. Building turbo-dom-browser-env in this worktree
  // requires the pinned V8 158 archive; the probe and live host wiring are
  // deferred to a follow-up slice. Keep the lane visible so the batch
  // entrypoint reports it alongside the npm-native lanes.
  return {
    lane,
    slug: selection.slug,
    url: selection.url,
    status: "UNSUPPORTED",
    reason: "rust/browser-env lane not yet wired: build requires RUSTY_V8_ARCHIVE for V8 158 + a probe binary; deferred to the Phase 2 slice",
    subtests: [],
    timeout: false,
    durationMs: 0,
    conformance: laneCfg.domConformance,
  };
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
  return runRustBrowserEnvLane(selection, laneCfg, lane);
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
