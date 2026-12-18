# Same-tick touch contacts

The [Touch Events definition of changedTouches](https://www.w3.org/TR/touch-events/#dom-touchevent-changedtouches)
describes the contacts that changed in a touch event. For one simultaneous
action tick on one target, spec mode delivers a single list of those contacts.
Distinct targets receive their own lists.

The direct control `touch-contact-batch` sends two contacts in one Chrome 158
CDP input command, moves both together, then lifts or cancels both. In this
input path Chrome splits touchstart and touchend by contact. It groups touchmove
and touchcancel. The Chrome profile follows that split in both engines. The
measurement applies to CDP. It does not establish how a hardware driver will
batch input. The [pinned result](../../harness/dom-wpt/oracles/touch-batch-chrome-158.json)
records event type, changed identifiers and remaining identifiers.

In WPT `touch-events/mouseevents-after-touchend.tentative.html` at
`e4262470e942d456c363f674c6b5eec749845aca`, “Multi tap should not cause mouse
events” expects one touchend with two changed touches and zero remaining.
Chrome instead sends one change with one remaining, then one change with zero
remaining. Neither mode emits compatibility clicks for that multi-touch input.

## Reproduce

Set `CHROME` to the recorded Chrome for Testing binary and `WPT_ROOT` to a
local Git checkout containing the pinned revision. The collectors use
`playwright-core`. Run from the repository root.

```sh
node scripts/touch-batch-chrome.cjs
node scripts/touch-device-chrome.cjs
cargo build --locked -p turbo-dom-browser-env --features host-internals --example wpt_touch_probe
node harness/dom-wpt/touch-native.cjs target/debug/examples/wpt_touch_probe
```

The driver runs the upstream authored scripts with testharness and testdriver,
adapting touch action ticks for five static, unscrolled fixtures. Chrome supplies
element hit selectors and geometry. Both engines independently evaluate the
actions and produce their own events and assertions. The replay advances timers
on testdriver delays. This setup cannot measure layout, real-time gesture
thresholds or device latency. The comparison checks exact Chrome-profile
subtest outcomes and messages, and requires every spec-mode subtest to pass.
