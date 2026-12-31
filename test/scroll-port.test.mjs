// Minimal scroll port — Element.scrollTop / scrollLeft store the written
// value, clamp to [0, scrollHeight - clientHeight] derived from the
// container's inline overflow styling, and dispatch a coalesced scroll +
// scrollend on the next microtask. See src/runtime/dom.mjs and the WPT
// gate at harness/dom-wpt/dom-events-scrolling-scroll-event-fired-to-element.
import test from "node:test";
import assert from "node:assert/strict";
import { createEnvironment } from "../src/runtime/index.mjs";

function setup() {
  const { window } = createEnvironment('<!doctype html><html><body><div id="container"></div></body></html>');
  const container = window.document.getElementById("container");
  const target = window.document.createElement("div");
  target.style = "overflow:scroll; height: 100px; width: 100px";
  const overflowing = window.document.createElement("div");
  overflowing.style = "height: 200px; width: 200px";
  target.appendChild(overflowing);
  container.appendChild(target);
  return { window, target };
}

test("scrollTop / scrollLeft store the written value, clamp to [0, max], and fire scroll+scrollend", async () => {
  const { target } = setup();
  assert.equal(target.scrollTop, 0);
  const seen = { scroll: 0, scrollend: 0 };
  target.addEventListener("scroll", () => { seen.scroll++; });
  target.addEventListener("scrollend", () => { seen.scrollend++; });

  target.scrollTop = 10;
  // The write stores immediately; the event fires on the next microtask.
  assert.equal(target.scrollTop, 10);
  assert.equal(seen.scroll, 0, "scroll event does not fire synchronously");
  await Promise.resolve();
  assert.equal(seen.scroll, 1, "scroll event fired once after microtask");
  assert.equal(seen.scrollend, 1, "scrollend event paired with scroll");

  // Clamp to max = scrollHeight - clientHeight = 200 - 100 = 100.
  target.scrollTop = 1000;
  assert.equal(target.scrollTop, 100, "scrollTop clamps above-max to max");
  await Promise.resolve();
  assert.equal(seen.scroll, 2);
  assert.equal(seen.scrollend, 2);

  // Same-clamped-value write does NOT fire again.
  target.scrollTop = 1000;
  await Promise.resolve();
  assert.equal(seen.scroll, 2, "same-value write suppresses the scroll event");
  assert.equal(seen.scrollend, 2);

  // Negative input clamps to 0 — a value change from 100 to 0 fires.
  target.scrollTop = -42;
  assert.equal(target.scrollTop, 0);
  await Promise.resolve();
  assert.equal(seen.scroll, 3);
  assert.equal(seen.scrollend, 3);

  // ...and a second -42 write stays at 0 with no new event.
  target.scrollTop = -42;
  await Promise.resolve();
  assert.equal(seen.scroll, 3);
});

test("scrollLeft mirrors scrollTop on the inline (width) axis", async () => {
  const { target } = setup();
  const seen = { scroll: 0 };
  target.addEventListener("scroll", () => { seen.scroll++; });
  target.scrollLeft = 10;
  assert.equal(target.scrollLeft, 10);
  await Promise.resolve();
  assert.equal(seen.scroll, 1);
  target.scrollLeft = 1000;
  assert.equal(target.scrollLeft, 100);
  await Promise.resolve();
  assert.equal(seen.scroll, 2);
});

test("scrollTo / scrollBy / scroll route through the setters and coalesce", async () => {
  const { target } = setup();
  const seen = { scroll: 0 };
  target.addEventListener("scroll", () => { seen.scroll++; });
  target.scrollTo({ top: 10, left: 10 });
  // Both axes coalesce into one scroll event on the microtask tick.
  await Promise.resolve();
  assert.equal(target.scrollTop, 10);
  assert.equal(target.scrollLeft, 10);
  assert.equal(seen.scroll, 1, "two-axis scrollTo fires one coalesced scroll event");
  target.scrollBy(5, 5);
  await Promise.resolve();
  assert.equal(target.scrollTop, 15);
  assert.equal(target.scrollLeft, 15);
  assert.equal(seen.scroll, 2);
  target.scroll(0, 0);
  await Promise.resolve();
  assert.equal(target.scrollTop, 0);
  assert.equal(target.scrollLeft, 0);
  assert.equal(seen.scroll, 3);
});

test("unstyled element has scrollTop = 0 and no event fires (max = 0)", async () => {
  const { window } = createEnvironment('<!doctype html><html><body><div id=d></div></body></html>');
  const el = window.document.getElementById("d");
  let fired = 0;
  el.addEventListener("scroll", () => { fired++; });
  el.scrollTop = 42;
  assert.equal(el.scrollTop, 0, "max = 0 clamps 42 to 0");
  await Promise.resolve();
  assert.equal(fired, 0, "no value change -> no scroll event");
});

test("scrollTop / scrollLeft writes coalesce across multiple same-microtask-tick writes", async () => {
  const { target } = setup();
  let seen = 0;
  target.addEventListener("scroll", () => { seen++; });
  target.scrollTop = 10;
  target.scrollTop = 20;
  target.scrollTop = 30;
  await Promise.resolve();
  assert.equal(target.scrollTop, 30);
  assert.equal(seen, 1, "three sync writes fire one coalesced scroll event");
});
