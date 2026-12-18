# Scoped legacy HTMLConstructor contract

The five new legacy HTML interfaces now enforce active-interface, local-name and scoped-construction guards from the [current HTML constructor algorithm](https://html.spec.whatwg.org/commit-snapshots/36250a2a85b308a1bf165497ef180b3047814198/#html-element-constructors): reject the active interface as NewTarget, require the matching customized-built-in local name, and reject autonomous definitions for these interfaces before allocating an element. HTMLUnknownElement remains an illegal constructor. Direct construction and valid derived customized built-ins remain distinct.

The runtime stores a private constructor-definition map per registry and a private active-constructor definition during an upgrade. The previous active definition is restored in a finally block, including nested upgrades and exceptions. No global last-definition shortcut selects the wrong registry. The scoped constructor uses a construct trap so a JavaScript wrapper does not allocate a dummy instance or read a prototype before the chosen algorithm permits it. The new interface path calls a captured private element factory after validation; standard custom-element callbacks and upgrade stacks remain intact. Existing unrelated constructor callers retain their old path.

Fresh pinned Chrome158 controls show two differences from the retrieved current HTML algorithm, so this feature records two npm-only profile decisions:

| Decision | Current HTML / spec | Chrome158 |
| --- | --- | --- |
| `htmlconstructor-active-registry` | During upgrades, choose the registry in the active constructor map | Use the constructor realm registry; foreign-only and other-registry upgrades fail |
| `htmlconstructor-prototype-order` | Reject the wrong built-in interface before reading NewTarget.prototype; read once for a matched proxy | Read the prototype once before rejection and twice for a matched proxy; the final value is used |

Both decisions use the private active construction owner's policy, falling back to the constructor window's document for direct construction. The result is not inferred from window globals or a public ownerDocument getter. The first decision does not permit mismatched interfaces or direct use of a registered base constructor in either mode.

The exact independently source-reviewed offline two-window probe is `scripts/legacy-element-constructor-probe.js`; its new immutable recording is `test/fixtures/legacy-element-constructor-chrome158-v2.json`. It includes five matched, mismatched, autonomous and registered-base cases; foreign direct/create/parsed construction; a constructor shared by two registries; nested active-map restoration; and wrong-interface/matched proxy prototype getters. The direct oracles are derived from that recording. The native browser failure is retained, not relabeled as the current standard.

Current HTML was retrieved through its snapshot link and checked against the exact algorithm. This is a bounded npm repair and observed profile split, not a broader Web IDL audit, native Rust implementation, or full401 run.

The exact registry standard anchor is [HTML element constructors](https://html.spec.whatwg.org/multipage/dom.html#html-element-constructors). Direct identities `htmlconstructor-active-registry` and `htmlconstructor-prototype-order` use the pinned oracle `harness/dom-wpt/oracles/legacy-htmlconstructor-chrome-158.json` and the raw control above.


The immutable v1 recording and exact `historical-probe-v1.js`/`historical-collector-v1.mjs` are retained. V2 adds only a matched-proxy counter and confirms Chrome's early read plus a second post-validation read. Spec performs only the post-validation read. No counter includes an `instanceof` operation against the measured proxy.


Final source is `9382a6c83`, pinned separately in `final-constructor-manifest-v1.json`; earlier clone manifests remain historical and are not presented as current-source proof. The final normal hook passed 2,383 tests (2,380 pass, zero ordinary failures, one skip and two existing TODOs), with 100% lines/functions and 97.53% printed branches. The first hook's one documentation-link failure is preserved before its correction. Related 62-case and 43-case regressions pass; final direct-control/registry checks pass 38/38. All four original clone workers still pass 139/139 rows per mode, exactly eight gains and no regressions. Packed logs include both fresh controls, the normal fresh parser builds and exact worker outputs. No full401 run is claimed.
