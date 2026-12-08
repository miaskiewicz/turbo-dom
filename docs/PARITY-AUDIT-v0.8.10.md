# v0.8.10 browser parity backfill audit

The backfill starts at `8b289ba3`. Its first patch is `7873428e`.
Two further adversarial review passes and a documentation sweep use frozen branded
Chrome **158.0.8127.108**, V8 **15.8.62.84**, against the real Rust/V8 binding
(V8 **15.8.62.31-rusty**). Probe controls record source and executable hashes.
These are bounded behavior and shape checks, not complete browser conformance.

## Review one: incremental HTML and ownership

Issues #626–#631 cover captured WritableStream use, script-element rejection,
custom-element construction before child tokens, template-content ownership,
adoption-agency node moves, and fixed insertion anchors. Tests include nested
and malformed templates, foster parenting, guest text edits/removal, iframe
adoption, mutation records, inert custom elements, connection reentry, native
storage collection, retired owners and execution termination.

## Review two: conversion, brands and retained state

Issues #632–#635 and #638 cover genuine typed-array brands (foreign realms and altered
prototypes), callable URLSearchParams records/pairs, entry conversion order,
iterable observer thresholds, float storage, BigInt rejection and empty threshold
lists. Closed, aborted, abandoned and rejected streams release parser records.
Opaque private IDs replace the registry's linear token scan. Closed sanitizer
unwrap/drop entries are pruned from parser roots; a 128-chunk regression keeps
root pins bounded while preserving all inserted nodes.

## Sweep of turbo-surf v0.8.9 documentation

Main `c87227dc` contains old Chrome-155 API tables. The actual newer 75-interface
Chrome-158 inventory is preserved at turbo-surf `87d5082e`,
`harness/detection/API-INVENTORY.json`: **42 missing own members / 65 paths**.
The following accounts for every listed path without treating ownership or
prototype order as proof of full behavior:

| Inventory paths | Outcome |
| --- | --- |
| 22 Element, 10 ShadowRoot, 9 canvas missing members | Opt-in profile #618 plus incremental-streaming backfill; committed member shape/behavior controls. Canvas rendering capabilities still depend on the embedder. |
| Document.oninstallresult | #636: getter/setter shape and cancellation/dispatch regression. |
| DocumentFragment.querySelector native source | #636: public native function source and original native behavior. |
| Four prototype member-set summaries | The missing members above are supplied by the opt-in profile. A fresh complete surf capture is still required after integration. |
| Eight prototype-order paths | #637: live Chrome controls for Document, Element, HTMLElement, HTMLCanvasElement, Navigator, both ReadableStream readers and ShadowRoot. Relative order is tested on all five supplied DOM interfaces; Navigator/readers are embedder-owned and use the expanded table when deferred key ordering finishes. |
| Ten captureStream / transferControlToOffscreen function paths | Surf-owned `rust/crates/turbo-surf-render/src/canvas_media_stubs.js`; not repaired by changing the DOM binding. Existing surf #28 retains the residual inventory. |

Chrome's Navigator member set varies between opaque/insecure documents and
localhost. `key_order_chrome158.json` preserves all three captures and explicitly
selects localhost. No realm difference is silently normalized away.

The current CSS identity known-gap rule is stale for its twenty tested inputs:
all twenty real engine grammar answers now equal Chrome 158. The saved
[probe](evidence/v0.8.10-css-identity-probe.js) and
[paired results](evidence/v0.8.10-css-identity.json) retain the measurement.
This does not certify full CSS grammar, layout, or a fresh surf-wide identity run.
Historical audio, transport, resource, scheduler, security and layout residuals
in surf's long checklist are not closed by this DOM audit.

## Reproduce

Supply the hash-verified V8 SDK environment used for normal browser-env builds.

```sh
CARGO_TARGET_DIR=/path/to/cache scripts/parity-coverage.sh 8b289ba3 /tmp
cargo test -p turbo-dom -p turbo-dom-browser-env --lib
cargo clippy -p turbo-dom -p turbo-dom-browser-env --lib --example parity_probe -- -D warnings
node crates/turbo-dom-browser-env/scripts/chrome158-surface-chrome-control.mjs \
  --chrome /path/to/frozen/Chrome \
  --probe "$PWD/crates/turbo-dom-browser-env/src/parity_backfill_probe.js" \
  --out /tmp/backfill-chrome158.json
cargo run -p turbo-dom-browser-env --example parity_probe -- \
  crates/turbo-dom-browser-env/src/parity_backfill_probe.js
```

The diagnostic example supplies a small WritableStream sink scheduler, DOMMatrix
stand-in and an engine-backed CSS namespace. DOM nodes, parsers, ownership and
lifecycle hooks remain native. It is not a Web Streams or raster conformance run.
The branch gate combines Istanbul and LLVM branch data for changed production
code since the stated base; it does not claim coverage of the entire preexisting
release branch. Inline core tests and test-only instrumentation are excluded.

Final changed-branch gate: **223/223 (100%)**, with
[source hashes and validation receipt](evidence/v0.8.10-backfill-branches.json).
The full library run passed 396 core and 1,108 browser-env tests (14 existing
ignores). Final parser-root and profile-order additions pass the focused gate.
Strict library/example Clippy, version sync and copied-source checks pass.
