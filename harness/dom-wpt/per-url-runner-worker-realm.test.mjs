// Unit test for per-url-runner.mjs `isWorkerRealmUrl` + the
// `runRustBrowserEnvLane` worker-realm early-return branch.
//
// `.worker.html` and `.any.worker.html` URLs are Dedicated Worker
// variants. parity_probe (rust/browser-env lane) is a Window realm —
// it has no DedicatedWorkerGlobalScope, no importScripts, no worker
// postMessage. Running a worker body wrapped in HTML through the
// Window probe would emit a misleading FAIL subtest row. The runner
// classifies these URLs as UNSUPPORTED so the drift gate stays honest
// and the node/worker-threads lane remains the one lane that actually
// runs the pinned body.

import { test } from "node:test";
import assert from "node:assert/strict";
import { isWorkerRealmUrl, runPerUrlSelection } from "./per-url-runner.mjs";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";

test("isWorkerRealmUrl matches .worker.html and .any.worker.html (both branches)", () => {
  // true branch: suffix matches
  assert.equal(isWorkerRealmUrl("/dom/events/event-global.worker.html"), true);
  assert.equal(isWorkerRealmUrl("/dom/observable/tentative/observable-from.any.worker.html"), true);
  // true branch: trailing query / fragment preserved
  assert.equal(isWorkerRealmUrl("/foo/bar.any.worker.html?variant=1"), true);
  assert.equal(isWorkerRealmUrl("/foo/bar.worker.html#top"), true);
  // false branch: non-worker HTML
  assert.equal(isWorkerRealmUrl("/dom/events/event-global.any.html"), false);
  assert.equal(isWorkerRealmUrl("/dom/events/event-global.window.html"), false);
  assert.equal(isWorkerRealmUrl("/dom/events/event-global.html"), false);
  // false branch: suffix must be exact (.worker.htmlx must not match)
  assert.equal(isWorkerRealmUrl("/foo/bar.worker.htmlx"), false);
  // false branch: non-string inputs
  assert.equal(isWorkerRealmUrl(null), false);
  assert.equal(isWorkerRealmUrl(undefined), false);
  assert.equal(isWorkerRealmUrl(42), false);
  assert.equal(isWorkerRealmUrl({}), false);
});

test("runRustBrowserEnvLane returns UNSUPPORTED for a .worker.html URL", async () => {
  // Minimal synthetic selection: the worker-realm branch fires BEFORE
  // the parity_probe lookup or source-SHA verification, so we don't
  // need a real pinned fixture here.
  const sel = {
    schema: "turbo-dom.wpt-worker-pilot.selection.v1",
    url: "/dom/events/event-global.worker.html",
    slug: "unit-worker-realm-probe",
    wptRevision: "e4262470e942d456c363f674c6b5eec749845aca",
  };
  const path = join(tmpdir(), `turbo-dom-wpt-unit-${process.pid}.selection.json`);
  writeFileSync(path, JSON.stringify(sel));
  for (const lane of ["rust/browser-env/Spec", "rust/browser-env/Chrome158"]) {
    const result = await runPerUrlSelection(path, { lane });
    assert.equal(result.status, "UNSUPPORTED", `lane=${lane}`);
    assert.match(result.reason, /Worker-realm URL/, `lane=${lane} reason`);
    assert.match(result.reason, /parity_probe/, `lane=${lane} reason mentions parity_probe for CI-safe no-op`);
    assert.deepEqual(result.subtests, []);
    assert.equal(result.timeout, false);
  }
});

test("runRustBrowserEnvLane does NOT short-circuit a non-worker URL", async () => {
  // Non-worker URLs flow past the worker-realm gate into the
  // parity_probe lookup. In this worktree the probe binary sits
  // outside the resolver's candidates, so the call surfaces the
  // "parity_probe missing" UNSUPPORTED — NOT the worker-realm one.
  // The distinguishing marker is the absence of "Worker-realm URL"
  // in the reason.
  const sel = {
    schema: "turbo-dom.wpt-worker-pilot.selection.v1",
    url: "/dom/events/event-global.any.html",
    slug: "unit-non-worker-probe",
    wptRevision: "e4262470e942d456c363f674c6b5eec749845aca",
  };
  const path = join(tmpdir(), `turbo-dom-wpt-unit-non-worker-${process.pid}.selection.json`);
  writeFileSync(path, JSON.stringify(sel));
  const result = await runPerUrlSelection(path, { lane: "rust/browser-env/Chrome158" });
  assert.equal(result.status, "UNSUPPORTED");
  assert.doesNotMatch(result.reason, /Worker-realm URL/);
});
