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

The latest uncommitted full coverage run passed 1,905 tests, with zero failures,
one skip and two existing TODOs. Lines and functions were 100%; branches were
97.31%. The hook is run again for the source commit. The npm cache was placed in
/private/tmp because the sandbox cannot write the default cache. No Rust build
was run for this change.

bench.mjs records seven-round medians and source/addon hashes. The retained
alternating run predates only the cold Attr-origin hook. It used the exact dcf0ec12d
runtime as baseline. Warm environment create/reset went from 7.59 to 27.64 us;
Text factory from 0.101 to 0.244 us; scalar clone from 0.049 to 0.357 us; native CSS
capture from 51.47 to 51.53 us. The earlier eager design took about 58 us per setup.
The remaining cost is real. No timing threshold or speed parity is claimed.
Final source/rebase evidence is recorded separately when ready.
