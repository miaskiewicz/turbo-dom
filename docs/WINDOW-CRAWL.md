# Deep Window descriptor crawl

`scripts/window-crawl.mjs` saves and compares the object graph reachable from a
clean Window. It follows data-property references, prototypes, getter/setter
functions, symbols, and optionally objects returned by inherited getters on real
instances. A WeakMap assigns each object one numeric ID; aliases and cycles use
references, so JSON serialization cannot recurse forever.

Each record retains own-key order, descriptor flags and primitive values. Function
records derive name and length from own data descriptors and retain
Function.toString source plus constructor status. Getter-backed or nonstandard
metadata stays in the property graph, including circular object values.
API functions and setters are not executed. The constructor check uses a controlled
proxy target that returns an object without reading the inspected newTarget's
prototype or running its body. The flag means V8 accepts the value as newTarget.
Native source strings describe function shape, not native implementation behavior;
confirmed gaps still need separate Chrome-based behavior regressions.

The diff resolves reference pairs instead of comparing realm-local IDs. It also
follows getter results when the other runtime exposes the same property as data.
Writable scalar values are saved but not treated as shape failures; immutable
constants are compared. Function metadata and its own name/length descriptors can
produce multiple paths for one defect. A wrong prototype can produce cascading
differences. Raw path totals are not independent bug counts. Identity topology is saved in
the snapshots; the diff compares paired shapes, not a full cross-realm identity
contract.

## Run the same probe in both runtimes

Use Node 22+ and the normal hash-verified V8 SDK environment for Cargo. The native
example supplies only small WritableStream/DOMMatrix stand-ins and an engine-backed
CSS namespace. Its HTML matches the collector's localhost fixture. It is a bare
DOM binding diagnostic, not the full turbo-surf browser runtime.

```sh
mkdir -p .evidence/window-crawl
node scripts/window-crawl.mjs probe --out .evidence/window-crawl/window-probe.js
node crates/turbo-dom-browser-env/scripts/chrome158-surface-chrome-control.mjs \
  --chrome /path/to/frozen/Google-Chrome \
  --probe .evidence/window-crawl/window-probe.js --out .evidence/window-crawl/window-chrome.json \
  --allow-realm-differences
cargo run -p turbo-dom-browser-env --example parity_probe -- \
  .evidence/window-crawl/window-probe.js > .evidence/window-crawl/window-native.json
node scripts/window-crawl.mjs diff \
  --chrome .evidence/window-crawl/window-chrome.json --native .evidence/window-crawl/window-native.json \
  --out .evidence/window-crawl/window-diff.json
node --test scripts/window-crawl.test.mjs
```

The Chrome collector captures about:blank, data: and localhost. When their shapes
differ it retains all three in realmResults and explicitly selects localhost in
result. Secure-context differences remain evidence, rather than disappearing in
a normalization step. Controls retain executable and probe hashes and real V8 /
browser versions.

## Scope and limits

The generated probe defaults to depth 8, 12,000 objects, 120,000 properties and
`--read-accessors all`. `none` records descriptors without invoking getters;
`root` reads Window getters; `all` also reads inherited getters on discovered
instances. Interface prototypes and function objects are not used as fake
instances. Run accessor reads in fresh controlled fixtures: getters can allocate
objects or have side effects. Getter exceptions retain their names.

Depth/object/property cuts and inspection failures are explicit. `complete` means
no admitted descriptor edge was cut or failed inspection under the selected
policy; it does not mean every getter succeeded, every API works, or every browser
capability exists. The diff separates unmeasured paths from missing properties.

To inspect one same-origin iframe's Window in an already prepared fixture:

```sh
node scripts/window-crawl.mjs probe --out .evidence/window-crawl/frame-probe.js \
  --root-expression 'document.querySelector("iframe").contentWindow' \
  --max-objects 24000 --max-properties 240000
```

The root expression is saved in selection. It is deliberate JavaScript evaluated
in the target realm. Cross-origin inspection errors remain explicit. Main/iframe
fixtures and their runtime capabilities must be matched before declaring a gap.

## Findings and ownership

The first deep run found gaps missed by the named 75-interface inventory. DOM
fixes #639/#641/#642/#643 cover nested unscopables, URLSearchParams iteration flags,
CDATA/SVG prototype chains, Path2D method shape, canvas method arity, CharacterData
HTML operations, real table APIs/live collections, and XML-owned fragment script
namespaces with qualified attributes. Their committed Chrome
controls and TDD regressions live in parity_backfill_*.

Other raw differences include intentionally embedder-owned APIs, diagnostic
stand-ins, unsupported capabilities and prototype cascades. They are not blanket
proof of production surf defects. Full-runtime/main-and-frame measurement is
[turbo-surf #633](https://github.com/miaskiewicz/turbo-surf/issues/633); genuine
canvas capture/offscreen backing and method contracts are
[#632](https://github.com/miaskiewicz/turbo-surf/issues/632), both in v0.9.0.

The first post-push repeat is recorded in
[the scan receipt](evidence/v0.8.10-window-postpush-scan.json). It led to #644's
HTML content reflections, direct title text and live map areas. Chrome's 27
listed-but-undescribed deprecated CSS keys remain inspection failures; they are
not normalized away or counted as proven missing native properties.

A second post-push repeat confirms those 24 missing members are gone, with zero
new diff paths. It exposed #645's eight DOM prototype-order paths and NodeFilter
constant order; these use the new `key_order_deep_chrome158` control rather than
rewriting the earlier nine-interface capture.

The [last saved post-push receipt](evidence/v0.8.10-window-final-scan.json), on
runtime `e9c43259`, confirms all
nine #645 order paths are resolved, with zero new paths. Remaining raw differences
still need owner-aware full-runtime measurement; the tool does not equate every
path with an independent defect or a production surf failure. The later
`62e5ae81` work reductions have not been recrawled; this receipt must not be
relabeled as a scan of that newer source.

Undetectable HTMLDDA objects (notably `document.all`) are tracked as objects even
though typeof reports undefined. Nodes retain an `undetectable` flag, distinct
from a real undefined primitive; the diff compares it. Old records without the
flag are treated as false. The native V8 undetectable-object regression covers
aliases, cycles, nested properties and a direct selected root. There are now 19
tool tests. Regenerate one probe and run it in both runtimes when comparing this
expanded graph; do not treat visibility changes against an old probe as runtime
regressions.

## Post-geometry release scan

The [20ae3118 receipt](evidence/v0.8.10-window-post-geometry.json) repeats the scan
at depth 12 with 30,000 object / 300,000 property budgets. No budget was exhausted.
The diagnostic has 4,390 raw differences and 248 unmeasured paths; these are not
independent bug counts. Constructor and instance behavior still require explicit
probes, such as [SVG geometry](SVG-GEOMETRY.md). Alias traversal can move a shared
defect to a different path after one interface is fixed.

## Constructed specimens

Pass `--specimens` to `probe` to inspect a bounded set of constructed events, ImageData, DOMMatrix and
WritableStream instances along with simple behavior results. Construction failures are
retained as errors. This is a starting set, not a full inventory; use
`--root-expression` for additional specimens. The two options cannot be combined.
Run the same generated probe in Chrome and the production host before treating
its diff as a product defect.
