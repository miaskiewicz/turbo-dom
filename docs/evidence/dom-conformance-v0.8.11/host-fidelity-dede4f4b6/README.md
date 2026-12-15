# Generated Window and virtual-clock host audit

This is a route/resource audit plus bounded shared-host controls. No full WPT battery ran.
The input is the frozen 401 selection in `full-mode-candidates-f5f396777/raw-files.json.gz`.
All 802 npm/Rust resource cells match their retained reports. There are 421 distinct resource paths.
`inventory.json.gz` gives every route, resource hash, retained outcome, and provisional boundary.
Resource matches do not establish host behavior or current runtime execution.

| Shared scope | Frozen routes |
| --- | ---: |
| npm generated VM worker | 27 |
| Rust synchronous generated worker | 30 |
| Rust virtual-task workers | 16 |

Thirteen npm routes lacked any split-VM proof. Their retained 43 passes and three fails were qualified observations.
The npm generated worker sets `window` to its VM global. `document.defaultView` remains a distinct runtime Window.
These routes now require `generatedHost` proof and remain provisional. Older reports without it are uncomparable.
Existing source-specific host guards remain required. This audit does not rewrite archived scores.

The new proof runs genuine failed WPT assertions after harness setup, including a foreign runtime TypeError.
It checks captured failures, removes only those internal result rows, and records the actual Window/realm boundary.
No Error constructor is replaced. Missing or weakened assertions refuse admission.
Admitted plans bind file, source, harness, helper scripts, and resources to an immutable execution snapshot.
Changed admitted plans reject. Copied synthetic plans cannot produce the new proof.
The CLI also requires pinned harness/reporter bytes and the exact executed resource closure.

Ten focused tests pass with no skips in each trusted mode, `chrome-158` and `spec`.
The captured npm mode control uses the real PI behavior and fd3 trace. Native stderr retains its mode control.
The original five-row HTMLCollection fixture runs in both npm and Rust hosts in each mode.
Controls retain genuine product failures, failed callback assertions, missing assertions, changed resource bytes,
unexecuted resources, refreshed harness hashes, root escapes, frozen bytes, and late plan edits.
Native scheduler controls catch lost cancellation and wrong delay order, retain a failing timer assertion,
and refuse incomplete work beyond the virtual task budget.
The raw controls and logs are retained with source and executable hashes in `manifest.json`.

The native probes are retained `f5f396777` binaries. Their example sources did not change through release base
`dede4f4b6`. Current adapter templates ran against those exact binaries. No fresh native build is claimed.
The branch includes the separately tested classic dependency `e6b18895b`.
The final harness suite and normal commit gate are retained separately; their logs state skips explicitly.

The resource audit can be repeated with:

```sh
node harness/dom-wpt/host-inventory-audit.mjs \
  docs/evidence/dom-conformance-v0.8.11/full-mode-candidates-f5f396777/raw-files.json.gz \
  /private/tmp/wpt-e4262470
```

The virtual-clock report validator still checks metadata rather than a per-run scheduler receipt.
All 16 such routes stay provisional. The controls prove the tested executor behavior, not every fixture.
Other authored/classic/document/frame/XML hosts need their separate audits.
This evidence does not certify all 401 host behaviors, browser-global parity, networking, rendering, or new runtime scores.
