# Genuine legacy element factories and clone metadata

npm now constructs real HTMLDirectoryElement, HTMLFontElement, HTMLFrameElement, HTMLFrameSetElement, HTMLParamElement and HTMLUnknownElement instances. Each window owns its six constructor/prototype pairs. A private instance record selects the native type; no tag-matching Symbol.hasInstance alias is added. Direct construction stays illegal, customized directory construction uses the existing registry, adoption retains the origin prototype and imports use the target window's prototype. The existing Element/HTMLElement parent remains shared; this feature does not claim complete realm separation or full legacy Web IDL member coverage.

The [current HTML element-interface selection rules](https://html.spec.whatwg.org/multipage/dom.html#htmlunknownelement) distinguish known elements, reserved obsolete names and valid custom-element names. Unknown elements receive their real interface. A custom prototype on a source node is not copied into a clone. Clone dispatch, local name, namespace and existing private prefix now use engine state, ignoring page getters and replaced internal methods. Custom-element state checks use the same private name and captured string/regex operations.

HTML parser rows carry local name/prefix but omit reserved attribute namespace URIs. The runtime now restores the known xml, xmlns and xlink namespaces at all three parser materialization seams. This covers initial lazy nodes, fragment-buffer nodes and owned innerHTML trees. Plain HTML attributes remain in the null namespace. Clones copy the recovered namespace rows unchanged. This follows the [HTML foreign-attribute adjustment](https://html.spec.whatwg.org/multipage/parsing.html#adjust-foreign-attributes) and fresh pinned Chrome results, in both modes.

## Evidence

The independently source-reviewed offline probe compares the six actual interfaces across two genuine Chrome windows, constructor descriptors, illegal constructors, namespace selection, cloned/adopted/imported prototypes, customized directory construction, hostile metadata getters, XML-created interfaces, SVG/XMLNS/XLink and MathML/XML attributes. Its fresh Stable158 control is `test/fixtures/legacy-clone-node-chrome158-v1.json`. The complete observed object matches npm in both modes.

The exact original WPT e4262470 clone fixtures were replayed unchanged in both modes. `Node-cloneNode.html` now passes 135/135 rows, with exactly seven fail-to-pass changes. `Node-cloneNode-svg.html` passes 4/4, with one gain. No row was removed, renamed, rewritten or regressed. The runner checks source/helper hashes, exact names/counts, status deltas and mode receipts. This is four bounded workers, not a full401 run.

The 26 focused checks include real private brands, cross-window identity, cold/owned/parsed clone paths, imports/adoption, fake receivers/proxies with zero traps, poisoned public metadata and string/regex helpers, namespace round trips, native CSS capture and rejection of cross-kind/unknown prototypes. The separately merged four-table CSS trust repair remains its own dependency and test.

`validation-manifest.json` pins the source, fresh parser, reused CSS addon and packed worker/log bytes. Initial rejected focused CSS API usage is retained in the logs before corrected passing tests. No SDK or V8 derivative source changed. Normal gate evidence will be retained in the follow-up proof commit.


## Final reviewed overlay

The original `validation-manifest.json` remains an immutable checkpoint for source commit `097e8ca54`; it does not claim final-source identity. `final-overlay-manifest-v1.json` pins the final stack through `175a343f4`, every current source/control hash, and exact final logs/worker outputs.

The follow-up prefix fix uses captured `defineProperty` with a null-prototype descriptor to avoid an inherited `__prefix` setter while retaining the same ordinary own-data projection. A separate fresh pinned Chrome control also poisons `Object.prototype.get` and `.set` descriptor getters. All three HTML/SVG/foreign clone/import cases complete with zero guest calls; npm matches in both modes. The canonical module exports now use private WeakMap membership for `instanceof`, like the existing Text import contract. Window constructors retain ordinary per-window prototype identity; forged prototype objects and proxies cannot acquire the canonical brand.

Final focused tests: 30/30 pass. The unchanged four original WPT workers still pass 139/139 rows per mode, exactly eight gains and zero regressions. The final normal commit hook passed 2,376 tests: 2,373 pass, zero ordinary failures, one skip and two existing TODOs; 100% lines/functions and 97.52% printed branches. All prior normal hooks and the final fresh parser build are archived separately. No hook or threshold was bypassed, and no WPT or assertion was changed. The genuine Promise147 host was required; its receipt is retained here and removed from the checkout's untracked state.
