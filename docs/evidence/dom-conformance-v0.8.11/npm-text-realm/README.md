# Window Text creation realms

The first Text wrapper fixed its owner document but broke constructor identity.
A Proxy over the shared runtime class left `text.constructor !== window.Text`.
The replacement uses real window-local Text and CDATASection constructors and
prototypes. Document, XMLDocument and DOMParser have local factory constructors.
The Window exposes real writable data properties, with lazy materialization.
The document constructor is ready before the document is exposed. No constructor
identity getter is used.

Node creation origin lives in a private Node slot, separate from ownerDocument.
Adoption keeps that origin. Text cloneNode and splitText keep source origin.
Import uses the target document's origin. String and markup factories use the
receiver's origin. Lazy parsed children inherit their parent's origin. New shadow
roots inherit their host's origin. A cold Attr handle inherits its owning
element's origin. Cached Attr handles keep their prior origin. Range contextual
fragments use the start node's current document and the Range's creation origin.

The shared probes in test/fixtures/text-realm-probe.js and
text-factory-realm-probe.js run in two real same-origin Chrome frames and two
runtime environments. They cover direct construction, conversion, subclasses,
cross-newTarget construction, document/parser/template factories, adoption,
clone/import/split, adopted string/markup factories, and adopted shadow roots.
Both retained collectors check the executable SHA-256, full Chrome version and
V8 version before evaluation. They use fresh browser profiles, abort network
requests, write with exclusive creation, and keep raw probe/collector hashes.
The pin is Chrome 158.0.8127.88, V8 15.8.62.31, executable SHA-256
61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97.
The first factory control and its source stay here as historical evidence.
The live test uses the later v2 control with both shadow cases retained.

Native CSS recognizes only private registered realm prototypes. Prototype edits
invalidate their receipt. Exact descriptor and parent restoration revalidates it.
Existing native method and storage checks still run. Tests cover refusal before
accessor calls and restoration. Runtime-exported classes use private native brands
for instanceof, so the existing CSS Text classification still works.

This is a bounded constructor and allocation fix. Node, CharacterData,
EventTarget, Element and other interface families still share host prototypes.
Method functions and host builtins also remain shared. This does not claim full
JavaScript realm isolation or broad storage hardening. The exposed parentNode,
__kids and attribute storage model is unchanged.

Reviewed source commit `a7bfba9078e3fdd5ec6c327257f47df3a43efaaf` is rebased
on integration base `0d56a4093d3d48a77399998723cc9b0f1491b05b`. The original
normal source hooks passed before rebase. The fresh rebased full coverage gate
passed 1,959 tests with zero failures, one skip and two existing TODOs. Lines and
functions were 100%; branches were 97.32%. The gzip log and exact hashes are
retained in coverage-a7bfba907.log.gz and validation-a7bfba907.json. The gate ran
outside the sandbox because a required native-fetch test listens on 127.0.0.1.
The npm cache was placed in /private/tmp. No test was skipped to work around that
restriction. No Rust build was run for this change.

Five original pinned WPT variants passed 23/23 on the clean reviewed commit:
adoption.window.html, Document-adoptNode.html, Document-importNode.html,
Node-mutation-adoptNode.html and Element-tagName-adopt.html. Their fixture/helper
hashes and named statuses match retained exact Chrome report rows. The selected
Chrome rows come from the earlier archives whose hashes are recorded in
chrome-wpt-extract.json. This WPT comparison is not a new browser run. The two
new direct realm controls above are fresh pinned Chrome captures.

bench.mjs records seven-round medians and exact source/addon hashes. The final
three alternating before/after pairs compare the exact integration base with
the reviewed source. Source hashes are checked against both commits; each pair
loaded the same native CSS addon bytes. bench-paired-rebased.json retains the
raw runs, timestamps and load averages. The existing clone sample also resolves
the text through body/children getters in both runs. No timing threshold is
asserted.

| Operation | Baseline us | Reviewed us | Extra us |
| --- | ---: | ---: | ---: |
| Warm environment create/reset | 7.875 | 28.579 | 20.704 |
| createTextNode | 0.147 | 0.299 | 0.152 |
| Scalar Text clone | 0.088 | 0.409 | 0.321 |
| Native CSS capture | 59.097 | 58.855 | -0.242 |

The roughly 20 us setup cost is real (3.63x the shared-class baseline). The eager
first design took about 58 us per setup; private origin slots, descriptor
templates and lazy genuine constructors reduced it to about 29 us. Text factory
and clone reads also cost more. Native capture was unchanged at this resolution.
No speed parity is claimed. The earlier pre-cold-Attr timing remains historical
in bench-paired-before-cold-attr-hook.json; it is not the final source result.

Loaded addon hashes identify local artifacts. Their source-to-binary identity is
not independently certified. This fix changes JavaScript only.
