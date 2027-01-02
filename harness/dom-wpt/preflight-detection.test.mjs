// Preflight pattern-detection tests for per-url-runner.mjs
//
// Backs the v0.8.12 regex tightening: a MENTION of a blocked token (in a
// comment, string literal, HTML text node, or dead helper code the fixture
// never calls) must not flip the URL to UNSUPPORTED. Only an EXECUTABLE
// reference inside a reachable JS context should trigger.
//
// Each UNSUPPORTED_PATTERNS entry gets at least one positive + negative
// pair. Also covers every helper exported by the runner so new-code branch
// coverage hits 100%.

import test from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, writeFileSync, mkdirSync, rmSync } from "node:fs";
import { join, resolve, dirname } from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import {
  detectUnsupported,
  detectUnsupportedWithScripts,
  stripJsCommentsAndStrings,
  collectExecutableJs,
} from "./per-url-runner.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const WPT_ROOT = resolve(HERE, "wpt-resources");

// Scratch dir under WPT_ROOT for external-script resolution tests that need a
// path under WPT_ROOT (the runner rejects anything escaping it).
function scratchUnderWpt() {
  const dir = mkdtempSync(join(WPT_ROOT, "__preflight-detection-"));
  return { dir, cleanup: () => rmSync(dir, { recursive: true, force: true }) };
}

test("stripJsCommentsAndStrings blanks line comments", () => {
  const out = stripJsCommentsAndStrings("a // uses fetch(\nb");
  assert.ok(!/fetch\s*\(/.test(out), out);
  assert.ok(/a/.test(out) && /b/.test(out));
});

test("stripJsCommentsAndStrings blanks block comments", () => {
  const out = stripJsCommentsAndStrings("a /* new Worker(x) */ b");
  assert.ok(!/new\s+Worker\s*\(/.test(out));
  assert.ok(/a/.test(out) && /b/.test(out));
});

test("stripJsCommentsAndStrings blanks double-quoted strings including escapes", () => {
  const out = stripJsCommentsAndStrings('a "test_driver.send\\"()" b');
  assert.ok(!/test_driver/.test(out));
  assert.ok(/a/.test(out) && /b/.test(out));
});

test("stripJsCommentsAndStrings blanks single-quoted strings", () => {
  const out = stripJsCommentsAndStrings("a 'IntersectionObserver(x)' b");
  assert.ok(!/IntersectionObserver\s*\(/.test(out));
});

test("stripJsCommentsAndStrings blanks template literals", () => {
  const out = stripJsCommentsAndStrings("a `document.write(x)` b");
  assert.ok(!/document\s*\.\s*write/.test(out));
});

test("stripJsCommentsAndStrings handles empty input", () => {
  assert.equal(stripJsCommentsAndStrings(""), "");
});

test("collectExecutableJs picks up inline <script> body", () => {
  const js = collectExecutableJs("<script>fetch(\"/x\")</script>");
  assert.ok(/fetch\s*\(/.test(js));
});

test("collectExecutableJs skips <script src=...> external refs", () => {
  const js = collectExecutableJs('<script src="foo.js">fetch(/*ignored body*/)</script>');
  // External-src script tags are scanned separately by the external-script path.
  // Their textual content between the tags is template/metadata; the runner never
  // executes it. Keep it out of the inline collector so a test that mentions
  // `fetch(` inside a <script src=…></script> comment stays runnable.
  assert.ok(!/fetch\s*\(/.test(js), js);
});

test("collectExecutableJs picks up on* attribute values", () => {
  const js = collectExecutableJs('<body onload="runTest()"><p onclick=\'fetch("/x")\'></p>');
  assert.ok(/runTest\s*\(/.test(js));
  assert.ok(/fetch\s*\(/.test(js));
});

test("detectUnsupported: direct inline pattern → reason", () => {
  assert.match(detectUnsupported("<script>new Worker(\"w.js\")</script>"), /Worker/);
});

test("detectUnsupported: pattern buried in line comment → null", () => {
  assert.equal(
    detectUnsupported("<script>let x = 1; // not using new Worker(\"w.js\")\n</script>"),
    null,
  );
});

test("detectUnsupported: pattern inside string literal → null", () => {
  assert.equal(
    detectUnsupported('<script>const s = "fetch(\\\"/x\\\")"; let n = 1;</script>'),
    null,
  );
});

test("detectUnsupported: pattern inside block comment → null", () => {
  assert.equal(
    detectUnsupported('<script>let x = 1; /* test_driver */ let y = 2;</script>'),
    null,
  );
});

test("detectUnsupported: pattern inside HTML text node → null", () => {
  // Historically `/\bfetch\s*\(/.test(html)` matched a text node like
  // "<p>Uses fetch() across browsers</p>". After the tightening the runner
  // scans executable JS only.
  assert.equal(
    detectUnsupported("<p>Uses fetch() across browsers</p>"),
    null,
  );
});

test("detectUnsupported: pattern in on* attribute → reason", () => {
  assert.match(
    detectUnsupported('<body onload="fetch(\'/x\')"></body>'),
    /fetch/,
  );
});

test("detectUnsupported: iframe.contentWindow in inline script → reason", () => {
  assert.match(
    detectUnsupported('<script>const w = iframe.contentWindow;</script>'),
    /contentWindow/,
  );
});

test("detectUnsupported: iframe.contentWindow only as string literal → null", () => {
  assert.equal(
    detectUnsupported('<script>const label = "contentWindow"; log(label);</script>'),
    null,
  );
});

test("detectUnsupported: test_driver in comment only → null", () => {
  assert.equal(
    detectUnsupported('<script>// test_driver.Actions is unused here\nrun();</script>'),
    null,
  );
});

test("detectUnsupported: test_driver via actual call → reason", () => {
  assert.match(
    detectUnsupported('<script>test_driver.send_keys(el, "x");</script>'),
    /test_driver/,
  );
});

test("detectUnsupported: document.write(...) actual call → reason", () => {
  assert.match(
    detectUnsupported('<script>document.write("<div>");</script>'),
    /document\.write/,
  );
});

test("detectUnsupported: document.write in string literal → null", () => {
  assert.equal(
    detectUnsupported('<script>const label = "document.write is dangerous";</script>'),
    null,
  );
});

test("detectUnsupported: OffscreenCanvas as identifier → reason", () => {
  assert.match(
    detectUnsupported('<script>const c = new OffscreenCanvas(64, 64);</script>'),
    /OffscreenCanvas/,
  );
});

test("detectUnsupported: OffscreenCanvas in a comment → null", () => {
  assert.equal(
    detectUnsupported('<script>// OffscreenCanvas would be nice here\nlet x = 1;</script>'),
    null,
  );
});

test("detectUnsupported: window.open via actual call → reason", () => {
  assert.match(
    detectUnsupported('<script>window.open("/x");</script>'),
    /window\.open/,
  );
});

test("detectUnsupported: window.open in comment → null", () => {
  assert.equal(
    detectUnsupported('<script>// window.open is not used in this test\nrun();</script>'),
    null,
  );
});

test("detectUnsupported: IntersectionObserver constructor → reason", () => {
  assert.match(
    detectUnsupported('<script>new IntersectionObserver(cb);</script>'),
    /IntersectionObserver/,
  );
});

test("detectUnsupported: IntersectionObserver only mentioned as string → null", () => {
  assert.equal(
    detectUnsupported('<script>const name = "IntersectionObserver"; log(name);</script>'),
    null,
  );
});

test("detectUnsupported: XMLHttpRequest actual reference → reason", () => {
  assert.match(
    detectUnsupported('<script>const xhr = new XMLHttpRequest();</script>'),
    /XMLHttpRequest/,
  );
});

test("detectUnsupported: XMLHttpRequest in comment only → null", () => {
  assert.equal(
    detectUnsupported('<script>// skipping the XMLHttpRequest path\nlet x = 1;</script>'),
    null,
  );
});

test("detectUnsupported: PointerEvent constructor call → reason", () => {
  assert.match(
    detectUnsupported('<script>new PointerEvent("pointerdown");</script>'),
    /PointerEvent/,
  );
});

test("detectUnsupported: SharedWorker constructor → reason", () => {
  assert.match(
    detectUnsupported('<script>new SharedWorker("w.js");</script>'),
    /SharedWorker/,
  );
});

test("detectUnsupported: SharedWorker only in string → null", () => {
  assert.equal(
    detectUnsupported('<script>const s = "SharedWorker"; log(s);</script>'),
    null,
  );
});

test("detectUnsupported: importScripts actual call → reason", () => {
  assert.match(
    detectUnsupported('<script>importScripts("a.js");</script>'),
    /importScripts/,
  );
});

test("detectUnsupported: document.execCommand actual call → reason", () => {
  assert.match(
    detectUnsupported('<script>document.execCommand("bold");</script>'),
    /execCommand/,
  );
});

test("detectUnsupported: document.execCommand in comment → null", () => {
  assert.equal(
    detectUnsupported('<script>// document.execCommand is deprecated\nlet x = 1;</script>'),
    null,
  );
});

test("detectUnsupported: no match → null", () => {
  assert.equal(detectUnsupported("<p>hello</p>"), null);
});

test("detectUnsupportedWithScripts: external script with pattern only in comment → null", () => {
  const { dir, cleanup } = scratchUnderWpt();
  try {
    const helperPath = join(dir, "helper.js");
    writeFileSync(helperPath, "// uses fetch() in older tests\nfunction run() { log('ok'); }\n");
    const srcRel = "./" + helperPath.slice(dir.length + 1);
    const html = `<!doctype html><script src="${srcRel}"></script><script>run();</script>`;
    const fakeSource = join(dir, "fixture.html");
    writeFileSync(fakeSource, html);
    assert.equal(detectUnsupportedWithScripts(html, fakeSource), null);
  } finally {
    cleanup();
  }
});

test("detectUnsupportedWithScripts: external script with pattern only in string → null", () => {
  const { dir, cleanup } = scratchUnderWpt();
  try {
    const helperPath = join(dir, "helper.js");
    writeFileSync(helperPath, "function run() { const s = 'XMLHttpRequest'; log(s); }\n");
    const srcRel = "./" + helperPath.slice(dir.length + 1);
    const html = `<!doctype html><script src="${srcRel}"></script><script>run();</script>`;
    const fakeSource = join(dir, "fixture.html");
    writeFileSync(fakeSource, html);
    assert.equal(detectUnsupportedWithScripts(html, fakeSource), null);
  } finally {
    cleanup();
  }
});

test("detectUnsupportedWithScripts: external script with top-level pattern → reason", () => {
  const { dir, cleanup } = scratchUnderWpt();
  try {
    const helperPath = join(dir, "helper.js");
    writeFileSync(helperPath, "const xhr = new XMLHttpRequest();\n");
    const srcRel = "./" + helperPath.slice(dir.length + 1);
    const html = `<!doctype html><script src="${srcRel}"></script><script>run();</script>`;
    const fakeSource = join(dir, "fixture.html");
    writeFileSync(fakeSource, html);
    const reason = detectUnsupportedWithScripts(html, fakeSource);
    assert.match(reason ?? "", /XMLHttpRequest/);
    assert.match(reason ?? "", /top-level/);
  } finally {
    cleanup();
  }
});

test("detectUnsupportedWithScripts: external fn reachable from inline → reason", () => {
  const { dir, cleanup } = scratchUnderWpt();
  try {
    const helperPath = join(dir, "helper.js");
    writeFileSync(helperPath,
      "function dangerous() { new Worker('w.js'); }\n"
      + "function wrapper() { dangerous(); }\n"
      + "function notCalled() { fetch('/x'); }\n",
    );
    const srcRel = "./" + helperPath.slice(dir.length + 1);
    const html = `<!doctype html><script src="${srcRel}"></script><script>wrapper();</script>`;
    const fakeSource = join(dir, "fixture.html");
    writeFileSync(fakeSource, html);
    const reason = detectUnsupportedWithScripts(html, fakeSource);
    assert.match(reason ?? "", /Worker/);
    assert.match(reason ?? "", /wrapper|dangerous/);
  } finally {
    cleanup();
  }
});

test("detectUnsupportedWithScripts: external fn with pattern but NOT called from inline → null", () => {
  const { dir, cleanup } = scratchUnderWpt();
  try {
    const helperPath = join(dir, "helper.js");
    writeFileSync(helperPath,
      "function deadHelper() { new Worker('w.js'); }\n"
      + "function used() { log('ok'); }\n",
    );
    const srcRel = "./" + helperPath.slice(dir.length + 1);
    const html = `<!doctype html><script src="${srcRel}"></script><script>used();</script>`;
    const fakeSource = join(dir, "fixture.html");
    writeFileSync(fakeSource, html);
    assert.equal(detectUnsupportedWithScripts(html, fakeSource), null);
  } finally {
    cleanup();
  }
});

test("detectUnsupportedWithScripts: external fn with pattern reachable via on* handler → reason", () => {
  // The inline-call-site check must honour on* handler attributes, since
  // many WPT tests kick off via <body onload="runTest()"> without an
  // inline script body.
  const { dir, cleanup } = scratchUnderWpt();
  try {
    const helperPath = join(dir, "helper.js");
    writeFileSync(helperPath,
      "function runTest() { new Worker('w.js'); }\n",
    );
    const srcRel = "./" + helperPath.slice(dir.length + 1);
    const html = `<!doctype html><script src="${srcRel}"></script><body onload="runTest()"></body>`;
    const fakeSource = join(dir, "fixture.html");
    writeFileSync(fakeSource, html);
    const reason = detectUnsupportedWithScripts(html, fakeSource);
    assert.match(reason ?? "", /Worker/);
  } finally {
    cleanup();
  }
});

test("detectUnsupportedWithScripts: inline pattern short-circuits external check", () => {
  // Even when an external helper is clean, an executable inline hit wins.
  const html = '<!doctype html><script>fetch("/x")</script>';
  const reason = detectUnsupportedWithScripts(html, join(WPT_ROOT, "fake.html"));
  assert.match(reason ?? "", /fetch/);
});

test("detectUnsupportedWithScripts: ignores testharness(report).js", () => {
  const { dir, cleanup } = scratchUnderWpt();
  try {
    const resDir = join(dir, "resources");
    mkdirSync(resDir, { recursive: true });
    const harnessPath = join(resDir, "testharness.js");
    // testharness.js itself references `fetch` and other blocked surfaces
    // internally — the runner must skip it unconditionally.
    writeFileSync(harnessPath, "function noop() { fetch('/x'); new Worker('w.js'); }\n");
    const srcRel = "./" + harnessPath.slice(dir.length + 1);
    const html = `<!doctype html><script src="${srcRel}"></script><script>noop();</script>`;
    const fakeSource = join(dir, "fixture.html");
    writeFileSync(fakeSource, html);
    assert.equal(detectUnsupportedWithScripts(html, fakeSource), null);
  } finally {
    cleanup();
  }
});

test("detectUnsupportedWithScripts: ignores testdriver(.js|-vendor.js|-actions.js) bootstrap", () => {
  // These WPT bootstrap files install `window.test_driver = { … }` at top
  // level — a mention that does not imply the fixture uses WebDriver.
  for (const name of ["testdriver.js", "testdriver-vendor.js", "testdriver-actions.js"]) {
    const { dir, cleanup } = scratchUnderWpt();
    try {
      const resDir = join(dir, "resources");
      mkdirSync(resDir, { recursive: true });
      const tdPath = join(resDir, name);
      writeFileSync(tdPath,
        "(function() { var test_driver = {}; test_driver.send_keys = function() {}; window.test_driver = test_driver; })();\n",
      );
      const srcRel = "./" + tdPath.slice(dir.length + 1);
      const html = `<!doctype html><script src="${srcRel}"></script><script>log('hi');</script>`;
      const fakeSource = join(dir, "fixture.html");
      writeFileSync(fakeSource, html);
      assert.equal(
        detectUnsupportedWithScripts(html, fakeSource),
        null,
        `${name} must stay runnable`,
      );
    } finally {
      cleanup();
    }
  }
});

test("detectUnsupportedWithScripts: fixture that actually invokes test_driver stays blocked", () => {
  // The skip covers the testdriver bootstrap files only — an inline call
  // like `test_driver.send_keys(...)` from the fixture itself must still
  // trigger UNSUPPORTED.
  const { dir, cleanup } = scratchUnderWpt();
  try {
    const resDir = join(dir, "resources");
    mkdirSync(resDir, { recursive: true });
    writeFileSync(join(resDir, "testdriver.js"), "// ambient bootstrap only\n");
    const html = '<!doctype html>'
      + '<script src="./resources/testdriver.js"></script>'
      + '<script>test_driver.send_keys(el, "x");</script>';
    const fakeSource = join(dir, "fixture.html");
    writeFileSync(fakeSource, html);
    assert.match(
      detectUnsupportedWithScripts(html, fakeSource) ?? "",
      /test_driver/,
    );
  } finally {
    cleanup();
  }
});

test("detectUnsupportedWithScripts: skips absolute / protocol / query script URLs", () => {
  const html = '<!doctype html>'
    + '<script src="https://cdn.example.com/x.js"></script>'
    + '<script src="//cdn/y.js"></script>'
    + '<script src="/resources/testharness.js"></script>'
    + '<script src="./q.js?v=1"></script>'
    + '<script>let x = 1;</script>';
  assert.equal(
    detectUnsupportedWithScripts(html, join(WPT_ROOT, "fake.html")),
    null,
  );
});

test("detectUnsupportedWithScripts: rejects script path that escapes WPT_ROOT", () => {
  const html = '<!doctype html><script src="../../etc/passwd"></script><script>run();</script>';
  // The deep-relative resolution either lands outside WPT_ROOT (dropped) or
  // the file does not exist (dropped). Either way: no false positive.
  assert.equal(
    detectUnsupportedWithScripts(html, join(WPT_ROOT, "fake.html")),
    null,
  );
});

test("detectUnsupportedWithScripts: unreadable external script is silently dropped", () => {
  const { dir, cleanup } = scratchUnderWpt();
  try {
    const html = '<!doctype html><script src="./missing.js"></script><script>run();</script>';
    const fakeSource = join(dir, "fixture.html");
    writeFileSync(fakeSource, html);
    assert.equal(detectUnsupportedWithScripts(html, fakeSource), null);
  } finally {
    cleanup();
  }
});
